//! What everybody gets while the program starts. The first start makes machines and takes minutes.

use super::Answer;
use super::answers::{Page, page};
use super::html::name;
use crate::router::AGAIN;
use crate::shell::site::{Answered, Site};
use http::request::Parts;
use http::{HeaderValue, Request, StatusCode};
use std::cmp::Ordering;
use std::sync::Arc;
use tokio::sync::watch;
use yours_core::ids::FormId;
use yours_core::ports::system::Ids;

/// What a start with virtax does, in this order. The last two come only as long as the live release has no base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartStep {
    Virtax,
    Database,
    /// What an earlier run left in the middle, such as an update.
    Unfinished,
    School,
    App,
}

impl StartStep {
    const ALL: [Self; 5] = [
        Self::Virtax,
        Self::Database,
        Self::Unfinished,
        Self::School,
        Self::App,
    ];

    /// Before it begins, while it runs, and when it is over. No time and no percentage: nobody knows them.
    const fn words(self, is_package: bool) -> [&'static str; 3] {
        match self {
            Self::School if is_package => [
                "Only the first time: make the test data",
                "Making the test data",
                "The test data are ready",
            ],
            Self::App if is_package => [
                "Only the first time: prepare the app",
                "Preparing the app: virtax writes its first disk",
                "The app is ready",
            ],
            Self::Virtax => [
                "Connect to virtax",
                "Connecting to virtax",
                "Connected to virtax",
            ],
            Self::Database => [
                "Open the database",
                "Opening the database",
                "The database is open",
            ],
            Self::Unfinished => [
                "Look for work that was cut off",
                "Looking for work that was cut off",
                "Looked for work that was cut off",
            ],
            Self::School => [
                "Only the first time: make a test school",
                "Making a test school",
                "The test school is ready",
            ],
            Self::App => [
                "Only the first time: prepare the school app",
                "Preparing the school app: virtax writes its first disk",
                "The school app is ready",
            ],
        }
    }
}

/// The steps that have begun. `wiring` says it, and the page shows it.
#[derive(Debug, Default)]
pub struct StartSteps {
    begun: watch::Sender<Vec<StartStep>>,
    is_package: bool,
}

impl StartSteps {
    /// Of an app package, or of the class app.
    pub fn of(is_package: bool) -> Self {
        Self {
            is_package,
            ..Self::default()
        }
    }

    /// The step before is over then. A step that has begun already changes nothing.
    pub fn begins(&self, step: StartStep) {
        self.begun.send_if_modified(|begun| {
            let is_new = !begun.contains(&step);
            if is_new {
                begun.push(step);
            }
            is_new
        });
    }

    pub fn begun(&self) -> Vec<StartStep> {
        self.begun.borrow().clone()
    }
}

/// A page that asks again by itself. It stands in for all our sites.
pub struct Starting {
    pub ids: Arc<dyn Ids>,
    pub steps: Arc<StartSteps>,
}

/// The list of all steps. Empty before the first one, and always without virtax.
fn list(steps: &StartSteps) -> String {
    let begun = steps.begun();
    let Some(now) = StartStep::ALL.iter().rposition(|step| begun.contains(step)) else {
        return String::new();
    };
    let lines = StartStep::ALL.iter().enumerate().map(|(at, step)| {
        let [later, running, over] = step.words(steps.is_package);
        let (kind, sign, says) = match at.cmp(&now) {
            Ordering::Less => ("", "✓", over),
            Ordering::Equal => (" class=\"now\" aria-current=\"step\"", "●", running),
            Ordering::Greater => (" class=\"later\"", "○", later),
        };
        format!("<li{kind}><span aria-hidden=\"true\">{sign}</span>{says}</li>")
    });
    let lines: String = lines.collect();
    format!("<ol class=\"steps\" role=\"list\">{lines}</ol>")
}

impl Starting {
    fn page(&self) -> Answer {
        let nonce = FormId::random(self.ids.as_ref()).to_string();
        let mut answer = page(
            &nonce,
            &Page {
                status: StatusCode::SERVICE_UNAVAILABLE,
                title: "The app is starting",
                body: format!(
                    "<main>{}<h1>The app is starting</h1>\
                     <p>The first time, this can take a few minutes. This page looks again by itself.</p>{}</main>",
                    name(),
                    list(&self.steps)
                ),
                frames: None,
                script: None,
            },
        );
        for name in ["refresh", "retry-after"] {
            let headers = answer.headers_mut();
            headers.insert(name, HeaderValue::from_static(AGAIN));
        }
        answer
    }
}

impl Site for Starting {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { self.page() })
    }

    /// Nothing that somebody sends now can be saved, so nobody reads it.
    fn before_the_body(&self, _: &Parts) -> Option<Answer> {
        Some(self.page())
    }
}
