//! E5: plays click files with each choice for idle forks and prints what each would have cost (spec 09, "E5").
//! Without a clock and without virtax, so the same files always give the same text.

use bench::policy::clicks::Clicks;
use bench::policy::{World, compare};
use std::process::ExitCode;
use std::time::Duration;
use yours_fleet::policy::Costs;

/// 30 places of 256 MiB in our VM, less four for a database of 1 GiB and one for the main app (infra/README.md).
const PLACES: usize = 25;

/// `Tidying::EVERY` in `apps/control`.
const PASS_EVERY: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("e5 FILE...: click files, as in apps/bench/src/policy/clicks");
        return ExitCode::FAILURE;
    }
    match files
        .iter()
        .map(|file| report(file))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(reports) => {
            print!("{}{}", head(), reports.concat());
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn head() -> String {
    let costs = Costs::default();
    let times = costs.times(0);
    let most_sleeps = (0..).find(|sleeps| !costs.is_worth_a_sleep(*sleeps));
    format!(
        "# E5: what each choice for idle forks would have cost\n\n\
         **A calculation and not a measurement.** One fork: {} MiB awake, {} MiB on disk and {} more for each sleep, until \
         it is removed. {} bytes on disk cost as much as one of memory, {} ms longer for a wake, {} ms for a new fork. \
         With these the rule lets a new fork sleep after {} s and removes it after {} s. Each sleep makes the second \
         time shorter, and after {} sleeps a fork is removed instead. Looked at every {} s.\n",
        costs.memory_bytes >> 20,
        costs.disk_bytes >> 20,
        costs.sleep_bytes >> 20,
        costs.disk_per_memory,
        costs.wake.as_millis(),
        costs.start.as_millis(),
        times.sleep_after.as_secs(),
        times.remove_after.as_secs(),
        most_sleeps.map_or("any number of".to_owned(), |sleeps| sleeps.to_string()),
        PASS_EVERY.as_secs(),
    )
}

/// What a waited second is worth is our choice, so each file is also played with a quarter and four times of it.
fn report(file: &str) -> Result<String, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let clicks = Clicks::read(&text).map_err(|error| format!("{file}: {error}"))?;
    let normal = Costs::default();
    let mut report = String::new();
    for (price, waiting_bytes) in [
        ("our price", normal.waiting_bytes),
        ("a quarter of our price", normal.waiting_bytes / 4),
        (
            "four times our price",
            normal.waiting_bytes.saturating_mul(4),
        ),
    ] {
        let world = World {
            costs: Costs {
                waiting_bytes,
                ..normal
            },
            places: PLACES,
            pass_every: PASS_EVERY,
        };
        let comparison = compare(&clicks, &world).map_err(|error| format!("{file}: {error}"))?;
        report += &format!("\n## {file}, {price} for waiting\n\n{comparison}");
    }
    Ok(report)
}
