//! Random runs that can be played again. Each has a number, and as long as the code stays the same, the same number is
//! the same run. `way_back_beside.rs` of `control` uses this too.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::ops::RangeInclusive;
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

const THREADS: usize = 3;
/// Not a limit in time: the slowest of 3,000 evenings took 13 seconds. It is for one that goes round in a circle. Without
/// it, the test would hang, and nobody would know at which number.
const NO_END: Duration = Duration::from_secs(120);

/// The same number gives the same row of numbers (splitmix64).
pub struct Luck(AtomicU64);

impl Luck {
    pub fn new(number: usize) -> Self {
        Self(AtomicU64::new(u64::try_from(number).unwrap()))
    }

    pub fn below(&self, end: usize) -> usize {
        const STEP: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut mixed = self.0.fetch_add(STEP, Ordering::Relaxed).wrapping_add(STEP);
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        usize::try_from(mixed % u64::try_from(end).unwrap()).unwrap()
    }

    pub fn one_of<T: Copy>(&self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

thread_local! {
    /// `Some`: this thread is in `caught`, and its panic comes here.
    static WHY: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// `Err`: where it panicked, and why. The panics of all other tests are shown as always.
pub fn caught<T>(run: impl FnOnce() -> T) -> Result<T, String> {
    static LISTENS: Once = Once::new();
    LISTENS.call_once(|| {
        let before = take_hook();
        set_hook(Box::new(move |panic| {
            let is_ours = WHY.with_borrow_mut(|why| {
                let why = why.as_mut()?;
                *why = panic.to_string().chars().take(900).collect();
                Some(())
            });
            if is_ours.is_none() {
                before(panic);
            }
        }));
    });
    WHY.set(Some(String::new()));
    let ran = catch_unwind(AssertUnwindSafe(run));
    let why = WHY.take().unwrap_or_default();
    ran.map_err(|_| why)
}

/// `TROUBLES=217` plays one again, and `TROUBLES=1-5000` plays more than the usual ones.
fn wanted(usual: RangeInclusive<usize>) -> RangeInclusive<usize> {
    let Some(text) = std::env::var_os("TROUBLES") else {
        return usual;
    };
    let read = |text: &str| {
        let (first, last) = text.split_once('-').unwrap_or((text, text));
        Some(first.parse().ok()?..=last.parse().ok()?)
    };
    let numbers = text.to_str().and_then(read);
    let numbers = numbers.filter(|numbers| !numbers.is_empty());
    numbers.unwrap_or_else(|| panic!("TROUBLES={}: 217 or 1-5000 was wanted", text.display()))
}

/// Plays the usual numbers, or those in `TROUBLES`, and gives back what each one says. `test` is what `cargo test` calls it.
///
/// # Panics
/// If one goes wrong. Then it says which ones, why, and how to play them again.
pub fn play<T: Send>(
    usual: RangeInclusive<usize>,
    test: &str,
    one: impl Fn(usize) -> Result<T, String> + Sync,
) -> BTreeMap<usize, T> {
    let again =
        |number: &usize| format!("TROUBLES={number} cargo test --locked {test} -- --nocapture");
    let left = &Mutex::new(wanted(usual));
    let begun = &Mutex::new(BTreeMap::new());
    let ended = &Mutex::new(BTreeMap::new());
    let (is_playing, all_are_over) = channel::<()>();
    let one = &one;
    std::thread::scope(|threads| {
        for _ in 0..THREADS {
            let is_playing = is_playing.clone();
            threads.spawn(move || {
                let _is_playing = is_playing;
                loop {
                    let next = left.lock().unwrap().next();
                    let Some(number) = next else { return };
                    begun.lock().unwrap().insert(number, Instant::now());
                    let end = one(number);
                    begun.lock().unwrap().remove(&number);
                    ended.lock().unwrap().insert(number, end);
                }
            });
        }
        drop(is_playing);
        while all_are_over.recv_timeout(Duration::from_secs(1)) == Err(RecvTimeoutError::Timeout) {
            let begun = begun.lock().unwrap();
            if let Some((number, _)) = begun.iter().find(|(_, begun)| begun.elapsed() > NO_END) {
                // `eprintln!` shows it only when the test is over.
                let _ = writeln!(std::io::stderr(), "no end: {}", again(number));
                std::process::exit(1);
            }
        }
    });
    let ended = std::mem::take(&mut *ended.lock().unwrap());
    let all = ended.len();
    let (mut good, mut bad) = (BTreeMap::new(), BTreeMap::new());
    for (number, end) in ended {
        match end {
            Ok(said) => drop(good.insert(number, said)),
            Err(why) => drop(bad.insert(number, why)),
        }
    }
    tell(&bad, again);
    assert!(bad.is_empty(), "{} of {all} went wrong", bad.len());
    good
}

/// Those that failed at the same place stand together, with the whole story of the first few.
fn tell(bad: &BTreeMap<usize, String>, again: impl Fn(&usize) -> String) {
    let mut places = BTreeMap::<&str, Vec<usize>>::new();
    for (number, why) in bad {
        let place = why.lines().next().unwrap_or_default();
        places.entry(place).or_default().push(*number);
    }
    for (place, numbers) in places {
        eprintln!("\n=== {} times: {place}", numbers.len());
        eprintln!("numbers: {numbers:?}");
        for number in numbers.iter().take(3) {
            eprintln!("\n{}\n{}", again(number), bad[number]);
        }
    }
}
