//! Stands in front of the AI. Each question is written down here with its time. It can wait for its turn, and it
//! can be sent away, for as long as a test wants.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::{Instant, sleep};
use yours_core::Answer;
use yours_core::ports::model::{Model, ModelError, Question, Reply};
use yours_testkit::model::FakeModel;
use yours_testkit::orders::Turns;

/// What happens to every question about a wish.
#[derive(Debug, Clone)]
pub enum Bad {
    Says(ModelError),
    Panics,
    /// `Busy`, and it takes so many seconds until it says so.
    Slow(u64),
}

/// A question, also one that got no answer.
#[derive(Debug, Clone)]
pub struct Came {
    /// The words of the wish that it is about.
    wish: String,
    /// In whole seconds, since the town is there.
    pub at: u64,
    pub question: Question,
}

pub struct Porter {
    model: Arc<FakeModel>,
    /// Whoever waits has the words of their wish as a name.
    pub turns: Turns,
    /// The same for "Is it okay?" alone. That question is in nobody's way until a test holds it here, and `came` doesn't have it.
    pub okay: Turns,
    since: Instant,
    came: Mutex<Vec<Came>>,
    bad: Mutex<BTreeMap<String, Bad>>,
}

impl Porter {
    pub fn new(model: Arc<FakeModel>) -> Self {
        Self {
            model,
            turns: Turns::default(),
            okay: Turns::default(),
            since: Instant::now(),
            came: Mutex::default(),
            bad: Mutex::default(),
        }
    }

    /// The questions about this wish so far.
    pub fn came(&self, wish: &str) -> Vec<Came> {
        let mut came = self.came.lock().unwrap().clone();
        came.retain(|one| one.wish == wish);
        came
    }

    /// When they came.
    pub fn times(&self, wish: &str) -> Vec<u64> {
        self.came(wish).iter().map(|one| one.at).collect()
    }

    /// From now on, every question about this wish goes wrong like this.
    pub fn sends_away(&self, wish: &str, how: Bad) {
        self.bad.lock().unwrap().insert(wish.to_owned(), how);
    }

    /// Everything goes well again.
    pub fn is_kind(&self) {
        self.bad.lock().unwrap().clear();
    }
}

/// The words of the wish that a question is about.
fn wish_of(question: &Question) -> String {
    let (_, rest) = question.input.split_once(" THE WISH ===\n").unwrap();
    let words = rest.split_once("\n=== ").map_or(rest, |(words, _)| words);
    words.trim_end().to_owned()
}

impl Model for Porter {
    fn ask<'a>(&'a self, question: &'a Question) -> Answer<'a, Reply, ModelError> {
        Box::pin(async move {
            // The one after the wish is built. It is never sent away, and no test here counts it.
            if question.prompt == "wish-cards" {
                return self.model.ask(question).await;
            }
            let wish = wish_of(question);
            if question.prompt == "wish-okay" {
                self.okay.turn(wish.as_str()).await;
                return self.model.ask(question).await;
            }
            self.came.lock().unwrap().push(Came {
                wish: wish.clone(),
                at: self.since.elapsed().as_secs(),
                question: question.clone(),
            });
            self.turns.turn(wish.as_str()).await;
            let bad = self.bad.lock().unwrap().get(&wish).cloned();
            match bad {
                Some(Bad::Says(error)) => Err(error),
                Some(Bad::Panics) => panic!("planned, about: {wish}"),
                Some(Bad::Slow(seconds)) => {
                    sleep(Duration::from_secs(seconds)).await;
                    Err(ModelError::Busy)
                }
                None => self.model.ask(question).await,
            }
        })
    }
}
