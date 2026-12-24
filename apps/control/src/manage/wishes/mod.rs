//! The pages on which a person makes a wish, tries it, decides, and goes back.
//!
//! `stands` turns what the stores say into what a page shows, `words` turns that into markup, and `places`
//! says what the test of a wish can't tell. The three ask nobody and wait for nothing. `Wishes` answers the
//! addresses, and `work` goes on with the wishes: no page request ever does.

pub mod no_ai;
pub mod places;
pub mod stands;
pub mod words;
pub mod work;

use crate::frame::Frame;
use http::{Request, Response, StatusCode};
use std::sync::Arc;
use work::Wishing;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, Session};
use yours_core::ports::system::{Clock, Ids};
use yours_wishes::accept::Trials;
use yours_wishes::build::Builder;

/// All that these pages work with.
pub struct Parts {
    pub frame: Arc<Frame>,
    pub live: Arc<dyn LiveStore>,
    pub ledger: Arc<dyn Ledger>,
    pub clock: Arc<dyn Clock>,
    pub ids: Arc<dyn Ids>,
    /// Only `take` and `look`. Everything else of it works on a wish.
    pub builder: Arc<Builder>,
    pub trials: Arc<Trials>,
    /// It hears about each new wish, and knows which ones wait.
    pub wishing: Arc<Wishing>,
    /// Without an AI nobody can make a wish. All the rest works.
    pub has_ai: bool,
}

/// `/`, `/wish`, `/trial/yes`, `/trial/no` and `/use` on `manage.<host>`. Any other address there is a 404.
pub struct Wishes {
    parts: Parts,
}

type Answer = Response<Vec<u8>>;

impl Wishes {
    pub fn new(parts: Parts) -> Self {
        Self { parts }
    }

    /// `session` is what `Frame::session` said. Its `Err` is the answer to give, except to somebody who sent a
    /// wish from our own page: they get their words back.
    pub async fn answer(
        &self,
        _request: &Request<Vec<u8>>,
        session: Result<Session, Box<Answer>>,
    ) -> Answer {
        if let Err(answer) = session {
            return *answer;
        }
        // Not written yet.
        let _ = &self.parts;
        let mut answer = Answer::new(vec![]);
        *answer.status_mut() = StatusCode::NOT_IMPLEMENTED;
        answer
    }
}
