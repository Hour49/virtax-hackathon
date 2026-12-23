//! The pass (`contracts/pass`): who is asking, on what version, from which machine, until when.
//! Signing it and checking the signature is the job of `crates/access`.

use super::FormatOne;
use crate::ids::{ActionId, Epoch, MachineId, PersonId, ReleaseId, RequestId};
use crate::serves::AppVersion;
use crate::text::Invalid;
use crate::time::Time;
use serde::{Deserialize, Serialize};

/// The longest life of a pass, in seconds.
pub const MAX_LIFE: u64 = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Fields", into = "Fields")]
pub struct Pass {
    pub person: PersonId,
    pub app_version: AppVersion,
    pub epoch: Epoch,
    pub release: ReleaseId,
    /// The only machine that may use it.
    pub machine: MachineId,
    pub action: ActionId,
    /// The page request it was made for. When that ends, so does the pass.
    pub request: RequestId,
    life: Life,
}

/// From when until when. It cannot be longer than `MAX_LIFE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Life {
    issued_at: Time,
    expires: Time,
}

/// Everything in a pass but its times.
#[derive(Debug, Clone)]
pub struct PassFor {
    pub person: PersonId,
    pub app_version: AppVersion,
    pub epoch: Epoch,
    pub release: ReleaseId,
    pub machine: MachineId,
    pub action: ActionId,
    pub request: RequestId,
}

impl Pass {
    /// A pass that is valid for `MAX_LIFE` seconds from `now`.
    pub fn new(about: PassFor, now: Time) -> Self {
        Self {
            person: about.person,
            app_version: about.app_version,
            epoch: about.epoch,
            release: about.release,
            machine: about.machine,
            action: about.action,
            request: about.request,
            life: Life {
                issued_at: now,
                expires: now.plus(MAX_LIFE),
            },
        }
    }

    /// A pass from the future is not valid either: then a clock is wrong.
    pub fn is_valid_at(&self, now: Time) -> bool {
        self.life.issued_at <= now && now < self.life.expires
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fields {
    version: FormatOne,
    person: PersonId,
    app_version: AppVersion,
    epoch: Epoch,
    release: ReleaseId,
    machine: MachineId,
    action: ActionId,
    request: RequestId,
    issued_at: Time,
    expires: Time,
}

impl TryFrom<Fields> for Pass {
    type Error = Invalid;
    fn try_from(fields: Fields) -> Result<Self, Invalid> {
        let life = fields.expires.since(fields.issued_at);
        if life == 0 || life > MAX_LIFE {
            return Err(Invalid { what: "pass life" });
        }
        Ok(Self {
            person: fields.person,
            app_version: fields.app_version,
            epoch: fields.epoch,
            release: fields.release,
            machine: fields.machine,
            action: fields.action,
            request: fields.request,
            life: Life {
                issued_at: fields.issued_at,
                expires: fields.expires,
            },
        })
    }
}

impl From<Pass> for Fields {
    fn from(pass: Pass) -> Self {
        Self {
            version: FormatOne,
            person: pass.person,
            app_version: pass.app_version,
            epoch: pass.epoch,
            release: pass.release,
            machine: pass.machine,
            action: pass.action,
            request: pass.request,
            issued_at: pass.life.issued_at,
            expires: pass.life.expires,
        }
    }
}
