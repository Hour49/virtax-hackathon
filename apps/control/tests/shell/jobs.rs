//! `Jobs`, on `Background`, as the program runs it.

use crate::stage::soon;
use control::shell::settings::Restarts;
use control::shell::work::{Background, JobKind, Jobs, WorkError, WorkState};
use serde_json::json;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::ids::JobId;
use yours_core::ports::live::{Job, LiveStore, ReleaseState};
use yours_core::serves::World;
use yours_testkit::build::release;
use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
use yours_testkit::run;
use yours_testkit::school::School;

const RESTARTS: Restarts = Restarts {
    most: 3,
    within: Duration::from_secs(60),
};

/// Writes down which jobs it was given. It needs a second for each.
#[derive(Default)]
struct Mail {
    given: Mutex<Vec<String>>,
    done: Mutex<Vec<String>>,
    /// This job fails.
    fails: Option<&'static str>,
    /// This job never ends.
    hangs: Option<&'static str>,
}

impl JobKind for Mail {
    fn kind(&self) -> &'static str {
        "mail"
    }

    fn limit(&self) -> Duration {
        Duration::from_secs(30)
    }

    fn run<'a>(&'a self, job: &'a Job) -> Answer<'a, (), WorkError> {
        Box::pin(async {
            let id = job.id.to_string();
            self.given.lock().unwrap().push(id.clone());
            sleep(Duration::from_secs(1)).await;
            if self.hangs == Some(id.as_str()) {
                std::future::pending::<()>().await;
            }
            if self.fails == Some(id.as_str()) {
                return Err(WorkError {
                    why: "planned".into(),
                });
            }
            self.done.lock().unwrap().push(id);
            Ok(())
        })
    }
}

fn database(jobs: &[(&str, &str)]) -> Arc<FakeLive> {
    let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
    for (id, kind) in jobs {
        let job = Job {
            id: JobId::new(*id).unwrap(),
            kind: (*kind).into(),
            input: json!({}),
        };
        run(live.add_job(&job)).unwrap();
    }
    live
}

fn start(live: &Arc<FakeLive>, mail: &Arc<Mail>) -> Background {
    let jobs = Jobs::new(live.clone(), live.clone(), vec![mail.clone()]);
    Background::start(vec![Arc::new(jobs)], RESTARTS)
}

fn waiting(live: &FakeLive) -> Vec<String> {
    let jobs = run(live.waiting_jobs()).unwrap();
    jobs.iter().map(|job| job.id.to_string()).collect()
}

#[tokio::test(start_paused = true)]
async fn jobs_are_done_once_and_oldest_first() {
    let live = database(&[("job-b", "mail"), ("job-a", "mail")]);
    let mail = Arc::new(Mail::default());
    let _background = start(&live, &mail);
    sleep(Duration::from_secs(60)).await;
    assert_eq!(*mail.given.lock().unwrap(), ["job-b", "job-a"]);
    assert!(waiting(&live).is_empty());

    let late = Job {
        id: JobId::new("job-c").unwrap(),
        kind: "mail".into(),
        input: json!({}),
    };
    run(live.add_job(&late)).unwrap();
    sleep(Duration::from_secs(60)).await;
    assert_eq!(*mail.done.lock().unwrap(), ["job-b", "job-a", "job-c"]);
}

/// The program dies in the middle of the first job. The next one starts on the same database.
#[tokio::test(start_paused = true)]
async fn a_restart_goes_on_with_the_jobs_that_wait() {
    let live = database(&[("job-a", "mail"), ("job-b", "mail")]);
    let before = Arc::new(Mail::default());
    let background = start(&live, &before);
    sleep(Duration::from_millis(500)).await;
    assert_eq!(*before.given.lock().unwrap(), ["job-a"]);
    soon(background.stop(Duration::ZERO)).await;
    sleep(Duration::from_secs(60)).await;
    assert!(before.done.lock().unwrap().is_empty());
    assert_eq!(waiting(&live), ["job-a", "job-b"]);

    let after = Arc::new(Mail::default());
    let _background = start(&live, &after);
    sleep(Duration::from_secs(60)).await;
    assert_eq!(*after.done.lock().unwrap(), ["job-a", "job-b"]);
    assert!(waiting(&live).is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_the_running_job_and_starts_no_other() {
    let live = database(&[("job-a", "mail"), ("job-b", "mail")]);
    let mail = Arc::new(Mail::default());
    let background = start(&live, &mail);
    sleep(Duration::from_millis(500)).await;
    let cut_off = soon(background.stop(Duration::from_secs(20))).await;
    assert!(cut_off.is_empty());
    assert_eq!(*mail.given.lock().unwrap(), ["job-a"]);
    assert_eq!(*mail.done.lock().unwrap(), ["job-a"]);
    assert_eq!(waiting(&live), ["job-b"]);
}

#[tokio::test(start_paused = true)]
async fn a_job_that_cannot_be_done_waits_and_holds_up_nobody() {
    let live = database(&[("job-a", "mail"), ("job-b", "nobody"), ("job-c", "mail")]);
    let mail = Arc::new(Mail {
        fails: Some("job-a"),
        ..Mail::default()
    });
    let background = start(&live, &mail);
    sleep(Duration::from_secs(120)).await;
    assert_eq!(*mail.done.lock().unwrap(), ["job-c"]);
    assert_eq!(waiting(&live), ["job-a", "job-b"]);
    assert_eq!(background.states(), [("jobs", WorkState::Running)]);
}

/// It is dropped at the limit of its kind and waits for the next look, like one that failed.
#[tokio::test(start_paused = true)]
async fn a_job_that_never_ends_holds_up_the_others_only_until_its_limit() {
    let live = database(&[("job-a", "mail"), ("job-b", "mail")]);
    let mail = Arc::new(Mail {
        hangs: Some("job-a"),
        ..Mail::default()
    });
    let _background = start(&live, &mail);
    sleep(Duration::from_secs(29)).await;
    assert_eq!(*mail.given.lock().unwrap(), ["job-a"]);
    sleep(Duration::from_secs(3)).await;
    assert_eq!(*mail.done.lock().unwrap(), ["job-b"]);
    assert_eq!(waiting(&live), ["job-a"]);
}

#[tokio::test(start_paused = true)]
async fn no_job_starts_while_the_gate_is_closed() {
    let live = database(&[("job-a", "mail")]);
    run(live.close_gate(&World::Live)).unwrap();
    let mail = Arc::new(Mail::default());
    let _background = start(&live, &mail);
    sleep(Duration::from_secs(60)).await;
    assert!(mail.given.lock().unwrap().is_empty());
    run(live.open_gate(&World::Live)).unwrap();
    sleep(Duration::from_secs(60)).await;
    assert_eq!(*mail.done.lock().unwrap(), ["job-a"]);
}

/// The gate cannot be read: we don't know, so nothing starts. The next look goes well.
#[tokio::test(start_paused = true)]
async fn a_database_that_fails_once_loses_no_job() {
    for (call, fault) in [
        (LiveCall::Job, LiveFault::Fails),
        (LiveCall::Gate, LiveFault::Fails),
    ] {
        let live = database(&[("job-a", "mail")]);
        live.faults.next(call, fault);
        let mail = Arc::new(Mail::default());
        let background = start(&live, &mail);
        sleep(Duration::from_millis(500)).await;
        assert!(mail.given.lock().unwrap().is_empty(), "{call:?}");
        sleep(Duration::from_secs(60)).await;
        assert_eq!(live.faults.left(), 0);
        assert_eq!(*mail.done.lock().unwrap(), ["job-a"]);
        assert_eq!(background.states(), [("jobs", WorkState::Running)]);
    }
}
