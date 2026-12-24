//! Repeated saves: person, action and step together name one save.

use super::pool::{Tx, damaged, get, number};
use crate::v2::Asked;
use serde_json::{Value, json};
use yours_core::formats::pass::MAX_LIFE;
use yours_core::formats::save::Save;
use yours_core::ids::Hash;
use yours_core::ports::live::{DataError, StoreError};
use yours_core::time::Time;

/// How long an answer stays, in seconds (`contracts/save`). A form is over after 24 hours, and a page that was
/// sent in its last second can still save as long as its pass lives.
const STAYS: u64 = 24 * 60 * 60 + MAX_LIFE;

/// The name of a save and the hash of its content.
pub struct Name<'a> {
    pub save: &'a Save,
    step: i32,
    fingerprint: Hash,
}

pub enum Claimed {
    /// Nobody has saved this, and nobody else can until the transaction ends.
    New,
    /// It was saved before, with this answer.
    Before(Value),
}

/// The SHA-256 that `contracts/save` describes, in the contract in which it was asked for.
fn fingerprint(save: &Save, asked: Asked<'_>) -> Result<Hash, StoreError> {
    let failed = |error| StoreError::Failed {
        why: format!("write out the save: {error}"),
    };
    let save = serde_json::to_value(save).map_err(failed)?;
    let other = asked.differs_from_v1().map_err(failed)?;
    let part = |name: &str| {
        let other = other.iter().find(|(part, _)| *part == name);
        let part = other.map(|(_, value)| value).or_else(|| save.get(name));
        part.cloned().unwrap_or_default()
    };
    let mut content = json!({
        "body": part("body"),
        "contract": part("contract"),
        "operation": part("operation"),
        "parameters": part("parameters"),
    });
    // Without this, a crate anywhere in the build could change the order, and with it every hash.
    content.sort_all_objects();
    Ok(Hash::of(content.to_string().as_bytes()))
}

impl<'a> Name<'a> {
    pub fn of(save: &'a Save, asked: Asked<'_>) -> Result<Self, StoreError> {
        Ok(Self {
            save,
            step: u16::from(save.step).into(),
            fingerprint: fingerprint(save, asked)?,
        })
    }

    /// Waits for a save with the same name that is still running.
    pub async fn claim(&self, tx: &Tx) -> Result<Claimed, DataError> {
        let (person, action) = (self.save.person.as_str(), self.save.action.0.as_str());
        let claimed = tx
            .run(
                "claim the save",
                "INSERT INTO applied_requests (person, action, step, fingerprint)
                 VALUES ($1, $2, $3, $4) ON CONFLICT (person, action, step) DO NOTHING",
                &[&person, &action, &self.step, &self.fingerprint.as_str()],
            )
            .await?;
        if claimed == 1 {
            return Ok(Claimed::New);
        }
        let row = tx
            .row(
                "saved answer",
                "SELECT fingerprint, answer FROM applied_requests
                 WHERE person = $1 AND action = $2 AND step = $3",
                &[&person, &action, &self.step],
            )
            .await?;
        let row = row.ok_or_else(|| damaged("a finished save has no record"))?;
        if get::<&str>(&row, "fingerprint")? != self.fingerprint.as_str() {
            return Err(DataError::OtherContent);
        }
        let answer: Option<Value> = get(&row, "answer")?;
        let answer = answer.ok_or_else(|| damaged("a finished save has no answer"))?;
        Ok(Claimed::Before(answer))
    }

    pub async fn store(
        &self,
        tx: &Tx,
        status: i32,
        answer: &Value,
        now: Time,
    ) -> Result<(), StoreError> {
        tx.run(
            "store the answer",
            "UPDATE applied_requests SET status = $4, answer = $5, saved_at = $6
             WHERE person = $1 AND action = $2 AND step = $3",
            &[
                &self.save.person.as_str(),
                &self.save.action.0.as_str(),
                &self.step,
                &status,
                answer,
                &number(now.seconds())?,
            ],
        )
        .await?;
        Ok(())
    }

    /// Takes a few old answers of the same person away. Each save leaves one answer and takes up to 20, so they
    /// don't pile up, and no save or switch waits for a long deletion. One that somebody else is deleting is left out.
    pub async fn forget_old(&self, tx: &Tx, now: Time) -> Result<(), StoreError> {
        let since = number(now.seconds().saturating_sub(STAYS))?;
        tx.run(
            "forget old answers",
            "DELETE FROM applied_requests WHERE (person, action, step) IN (
                 SELECT person, action, step FROM applied_requests
                 WHERE person = $1 AND saved_at < $2 LIMIT 20 FOR UPDATE SKIP LOCKED)",
            &[&self.save.person.as_str(), &since],
        )
        .await?;
        Ok(())
    }
}
