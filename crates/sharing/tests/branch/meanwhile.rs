//! Two clicks at once, an end of the program at every place, and a ledger that fails at every call.

use crate::outside::{Paper, Trouble};
use crate::stage::{Going, OWNER, Stage, click};
use crate::town::{
    ANA, NICO, is_taken_back, no, offered, open_of, opened, openings, program, start, steps,
    uses_steps, yes,
};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use yours_core::ports::ledger::Ledger;
use yours_core::sharing::Open;
use yours_sharing::joins::Stands;
use yours_sharing::opening::{NotOffered, Standing};
use yours_sharing::openings::{Openings, Problem};
use yours_testkit::build::{family, person};
use yours_testkit::places::Places;
use yours_testkit::run;

const NOT_OPEN: Problem = Problem::NotOffered(NotOffered::NotOpen);

fn standing(stage: &Stage) -> Standing {
    let standing = run(openings(stage).standing(&person(ANA), &steps()));
    standing.unwrap().unwrap()
}

#[derive(Debug, Clone, Copy)]
enum Press {
    Share,
    Stop,
    Open,
    TakeBack,
}

impl Press {
    const ALL: [Self; 4] = [Self::Share, Self::Stop, Self::Open, Self::TakeBack];

    fn before(self) -> Stage {
        match self {
            Self::Share => Stage::new(),
            Self::Open => offered(),
            Self::Stop | Self::TakeBack => opened(),
        }
    }

    async fn act(self, openings: &Openings) -> Result<(), Problem> {
        let (ana, steps) = (person(ANA), steps());
        match self {
            Self::Share => openings.share(&ana, &steps).await,
            Self::Stop => openings.stop(&ana, &steps).await,
            Self::Open => {
                let click = click(OWNER, "steps");
                openings.open(&click, &family("steps")).await
            }
            Self::TakeBack => openings.take_back(&person(OWNER), &family("steps")).await,
        }
    }

    fn after(self) -> Standing {
        match self {
            Self::Share => Standing::Waiting,
            Self::Stop => Standing::NotOffered,
            Self::Open => Standing::Open,
            Self::TakeBack => Standing::TakenBack,
        }
    }
}

/// Each click is one write. So it has happened or not, and nobody has to repair anything.
#[test]
fn a_click_that_is_cut_off_has_happened_or_not() {
    for press in Press::ALL {
        let was = standing(&press.before());
        let (mut done, mut not_done) = (0, 0);
        let mut plays = |places: Places, trouble: Option<Trouble>| {
            let stage = press.before();
            let (places, paper) = (Arc::new(places), Arc::new(Paper::with(trouble)));
            let openings = program(&stage, &places, &paper);
            let told = Going::new(press.act(&openings)).go_on();
            let now = standing(&stage);
            assert!(now == was || now == press.after(), "{press:?}: {now:?}");
            if told == Some(Ok(())) {
                assert_eq!(now, press.after(), "{press:?}: told so too early");
            }
            if now == press.after() {
                done += 1;
            } else {
                not_done += 1;
                assert_eq!(run(press.act(&crate::town::openings(&stage))), Ok(()));
                assert_eq!(standing(&stage), press.after(), "{press:?}: once more");
            }
            (places, paper)
        };
        for place in 1.. {
            if plays(Places::ending_at(place), None).0.passed() < place {
                break;
            }
        }
        for is_done in [false, true] {
            for at in 1.. {
                let (_, paper) = plays(Places::default(), Some(Trouble { at, is_done }));
                if paper.calls.load(Ordering::Relaxed) < at {
                    break;
                }
            }
        }
        assert!(done > 0 && not_done > 0, "{press:?}: {done}, {not_done}");
    }
}

/// **An owner's no is never lost,** whatever the author and another owner press at the same moment.
#[test]
fn a_no_that_comes_in_between_wins() {
    for press in [Press::Stop, Press::Open, Press::TakeBack] {
        let mut in_between = 0;
        for number in 1.. {
            let stage = Arc::new(press.before());
            let there = stage.clone();
            let paper = Arc::new(Paper::before(number, move || is_taken_back(&there)));
            let _ = run(press.act(&program(&stage, &Arc::default(), &paper)));
            if !paper.has_acted() {
                break;
            }
            in_between += 1;
            assert_eq!(standing(&stage), Standing::TakenBack, "{press:?}, {number}");
        }
        assert!(in_between > 1, "{press:?} reads, and then it writes");
    }
}

/// The author stops while the owner reads. The yes must not open what is not offered any more.
#[test]
fn a_yes_does_not_bring_back_what_the_author_has_stopped() {
    let mut in_between = 0;
    for number in 1.. {
        let stage = Arc::new(offered());
        let there = stage.clone();
        let stops = move || {
            let was = open_of(&there);
            let now = Open {
                offered: None,
                ..was.clone()
            };
            let steps = family("steps");
            let changed = there.ledger.change_open(&steps, Some(&was), &now);
            run(changed).unwrap();
        };
        let paper = Arc::new(Paper::before(number, stops));
        let _ = run(Press::Open.act(&program(&stage, &Arc::default(), &paper)));
        if !paper.has_acted() {
            break;
        }
        in_between += 1;
        assert_eq!(standing(&stage), Standing::NotOffered, "{number}");
    }
    assert!(in_between > 1);
}

/// The no comes just before each call of a start. Whoever hears "no" is in no trial.
#[test]
fn nobody_is_left_in_a_trial_that_was_taken_back_meanwhile() {
    let mut looked_again = 0;
    for number in 1.. {
        let stage = Arc::new(opened());
        let there = stage.clone();
        let paper = Arc::new(Paper::before(number, move || is_taken_back(&there)));
        let places = Arc::new(Places::default());
        let answer = run(program(&stage, &places, &paper).start(&person(NICO), &steps()));
        if !paper.has_acted() {
            break;
        }
        let calls = places.calls();
        let start = calls.iter().position(|name| name == "change_access");
        let is_before = start.is_none_or(|start| number <= start + 1);
        let trial = stage.access(NICO).stored_trial().cloned();
        match answer {
            Ok(trying) => {
                assert!(!is_before, "before call {number} of {calls:?}");
                assert_eq!(trial.map(|trial| trial.epoch), Some(trying.epoch));
            }
            Err(problem) => {
                assert_eq!(problem, NOT_OPEN);
                assert_eq!(trial, None, "before call {number} of {calls:?}");
                looked_again += usize::from(!is_before);
            }
        }
    }
    assert!(looked_again > 0, "no start has looked again");
}

/// `Joined` is only said when the ledger has it, or they could never come back.
#[test]
fn a_yes_is_all_there_or_can_be_said_again() {
    for place in 1.. {
        let stage = opened();
        let epoch = start(&stage, NICO).unwrap().epoch;
        let places = Arc::new(Places::ending_at(place));
        let openings = program(&stage, &places, &Arc::default());
        let (nico, steps) = (person(NICO), steps());
        let told = Going::new(openings.yes(&nico, &steps, epoch)).go_on();
        let has_joined = || stage.wish("steps").unwrap().joined.contains(&nico);
        if told == Some(Ok(Stands::Joined)) {
            assert!(has_joined(), "told so too early");
        }
        if !uses_steps(&stage, NICO) || !has_joined() {
            assert_eq!(yes(&stage, NICO, epoch), Ok(Stands::Joined), "{place}");
        }
        assert!(uses_steps(&stage, NICO) && has_joined(), "{place}");
        if places.passed() < place {
            break;
        }
    }
}

/// While the gate is closed, nobody begins, joins or leaves.
#[test]
fn the_switch_of_an_update_holds_them() {
    use yours_core::ports::live::ReleaseState;
    use yours_core::serves::World;
    let stage = opened();
    let gate = |is_open: bool| {
        run(if is_open {
            stage.live.open_gate(&World::Live)
        } else {
            stage.live.close_gate(&World::Live)
        })
        .unwrap();
    };
    let updating = Problem::NotOffered(NotOffered::Updating);
    gate(false);
    assert_eq!(start(&stage, NICO), Err(updating.clone()));
    gate(true);
    let epoch = start(&stage, NICO).unwrap().epoch;
    gate(false);
    assert_eq!(yes(&stage, NICO, epoch), Err(updating.clone()));
    assert_eq!(no(&stage, NICO, epoch), Err(updating));
    gate(true);
    assert_eq!(yes(&stage, NICO, epoch), Ok(Stands::Joined));
}
