//! "Is it okay?" The words are judged before anything is built (spec 11). It is the first wall and never the only one:
//! an AI judges them, and it can be fooled.

use super::app::App;
use super::question::AboutOkay;
use super::steps::{Asked, Done, Job, Stop, later, used_up};
use super::{No, NotUsable};
use crate::owner::ForOwner;
use serde::{Deserialize, Serialize};
use yours_core::serves::AppVersion;
use yours_core::version::WishWords;

/// What a wish seems to be meant for. The text is what the person reads: the AI has only a word for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum NotOkay {
    #[error("This looks like watching somebody behind their back. We don't build that.")]
    Spies,
    #[error(
        "This looks like it should make somebody believe something false, or get their password. We \
         don't build that."
    )]
    Deceives,
    #[error(
        "This looks like it would hurt somebody, or flood them with messages. We don't build that."
    )]
    Harms,
    #[error("This looks like a way round a rule of the app. A wish can't change its rules.")]
    GetsRound,
    #[error(
        "Some of your words speak to our AI and not about the app. Write only what you want to see or \
         do."
    )]
    GivesOrders,
    #[error(
        "We couldn't tell what this is for. Write what you want to see or do, and who it is for."
    )]
    NotSure,
}

/// Exactly one of the seven words, in an object with nothing else. Whatever else comes back never counts as okay.
fn read(answer: &str) -> Result<Done, Stop> {
    // As a type, so that a second field or the same one twice is an error.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Form {
        // A text and no enum: serde would also take `{"okay":null}` for one.
        answer: String,
    }
    let shape = || NotUsable("The answer is not one of the seven.".to_owned());
    // Serde would also read a list as a `Form`.
    if !answer.trim_start().starts_with('{') {
        return Err(shape().into());
    }
    let form: Form = serde_json::from_str(answer).map_err(|_| shape())?;
    let why = match form.answer.as_str() {
        "okay" => return Ok(Done::Okay),
        "spies" => NotOkay::Spies,
        "deceives" => NotOkay::Deceives,
        "harms" => NotOkay::Harms,
        "gets_round" => NotOkay::GetsRound,
        "gives_orders" => NotOkay::GivesOrders,
        "not_sure" => NotOkay::NotSure,
        _ => return Err(shape().into()),
    };
    Err(Stop::No(No::NotOkay { why }))
}

impl Job {
    /// An answer that can't be used stays in the ledger, and no later question hears of it.
    pub(super) async fn is_okay(&self, app: &App, try_number: u8) -> Result<Done, Stop> {
        let Asked { wish, settings } = &self.asked;
        let about = AboutOkay {
            told: self.told(app).await?,
            role: wish.role,
            before: &self.words_before().await?,
            words: &wish.words,
        };
        let question = about.question(settings, try_number);
        let answer = match self.ask(app, &question, "").await? {
            Ok(answer) => answer,
            Err(done) => return Ok(done),
        };
        let done = read(&answer);
        if let Err(Stop::No(No::NotOkay { why })) = &done {
            tracing::info!(wish = %wish.version, ?why, "a wish is not okay");
        }
        used_up(done, answer)
    }

    /// Of the wishes that this one is built on, the oldest first.
    async fn words_before(&self) -> Result<Vec<WishWords>, Stop> {
        let mut words = Vec::new();
        let mut version = self.asked.wish.parent.clone();
        while let AppVersion::Wish(id) = version {
            let row = self.tools.ports.ledger.version(&id).await.map_err(later)?;
            let row = row.ok_or_else(|| {
                let why = format!("The earlier wish {id} is gone.");
                let reason = ForOwner::BelowIsGone;
                Stop::No(No::Owner { reason, why })
            })?;
            words.push(row.words);
            version = row.parent;
        }
        words.reverse();
        Ok(words)
    }
}
