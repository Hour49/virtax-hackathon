//! What the update does behind its states, one line each with the time: every try, every check and every
//! look around. The ledger keeps only the last failure of a version, and without the text of the page. Here
//! are all of them, whole: the school is invented, so the text may be shown.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::ids::FamilyId;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::versions::{CheckError, CheckRun, Checks, StepRun};

/// The time in it is in ms since the start of the program.
#[derive(Clone)]
pub struct Steps {
    file: Arc<Mutex<File>>,
    start: Instant,
}

impl Steps {
    pub fn new(file: &Path) -> Self {
        let file = OpenOptions::new().create(true).append(true).open(file);
        Self {
            file: Arc::new(Mutex::new(file.unwrap())),
            start: Instant::now(),
        }
    }

    /// `begun` is when it began. The line is written at its end.
    pub fn write(&self, begun: Instant, what: &str) {
        let at = begun.duration_since(self.start).as_millis();
        let took = begun.elapsed().as_millis();
        let line = format!("{at} {took} {}\n", what.replace('\n', " "));
        let mut file = self.file.lock().unwrap();
        file.write_all(line.as_bytes()).unwrap();
    }
}

/// The real check runner. It passes every answer on as it is.
pub struct Written {
    pub checks: Arc<dyn Checks>,
    pub steps: Steps,
}

fn says(answer: &Result<CheckRun, CheckError>) -> String {
    let run = match answer {
        Ok(run) => run,
        Err(error) => return format!("no result: {error}"),
    };
    let failed = run.steps.iter().filter_map(|step| match step {
        StepRun::Failed(failure) => Some(serde_json::to_string(failure).unwrap()),
        StepRun::Passed | StepRun::NotReached => None,
    });
    let failed: Vec<_> = failed.collect();
    if failed.is_empty() {
        format!("{} steps passed", run.steps.len())
    } else {
        format!("FAILED {}", failed.join(" "))
    }
}

impl Checks for Written {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            let begun = Instant::now();
            let answer = self.checks.run(check, wish, world).await;
            let whose = wish.map_or("the owner", |family| family.as_str());
            let app = &world.app;
            let says = says(&answer);
            self.steps
                .write(begun, &format!("check of {whose} at {app}: {says}"));
            answer
        })
    }
}
