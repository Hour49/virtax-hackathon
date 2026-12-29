#![allow(clippy::unwrap_used, clippy::indexing_slicing, dead_code)]

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::Arc;
use yours_access::{Access, ActivePage, Error, Operation, Output};
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewMessage, Read, Write};
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, MachineId};
use yours_core::machine::MachineRecord;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_testkit::build::*;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::run;
use yours_testkit::school::School;
use yours_testkit::system::FakeClock;

pub const EXAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../contracts/pass/examples");

pub fn example(name: &str) -> Value {
    serde_json::from_slice(&std::fs::read(format!("{EXAMPLES}/{name}.json")).unwrap()).unwrap()
}

/// Synthetic test material, unrelated to any deployed key.
pub fn key() -> Secret<[u8; 32]> {
    Secret::new(*b"access-tests-only-synthetic-key!")
}

/// Independent fixture encoder: production signing and parsing are never fixture setup.
pub fn signed_bytes(bytes: &[u8], key: &Secret<[u8; 32]>) -> Secret<String> {
    tagged(&format!("v1.{}", URL_SAFE_NO_PAD.encode(bytes)), key)
}

pub fn tagged(message: &str, key: &Secret<[u8; 32]>) -> Secret<String> {
    let mut tag = Hmac::<Sha256>::new_from_slice(key.expose()).unwrap();
    tag.update(message.as_bytes());
    Secret::new(format!(
        "{message}.{}",
        URL_SAFE_NO_PAD.encode(tag.finalize().into_bytes())
    ))
}

pub fn signed(value: &Value) -> Secret<String> {
    signed_bytes(&serde_json::to_vec(value).unwrap(), &key())
}

pub fn claims(pass: &Pass) -> Value {
    serde_json::to_value(pass).unwrap()
}

pub fn invalid() -> Error {
    Error::Refused(Refusal::PassInvalid)
}

pub struct Rig {
    pub clock: Arc<FakeClock>,
    pub ledger: Arc<FakeLedger>,
    pub live: Arc<FakeLive>,
    pub pass: Pass,
    pub machine: MachineRecord,
    pub caller: MachineId,
    pub pages: Vec<ActivePage>,
    pub wire: Option<Secret<String>>,
    pub op: Operation,
}

impl Rig {
    pub fn current() -> Self {
        let value = example("valid-current");
        let pass: Pass = serde_json::from_value(value.clone()).unwrap();
        let clock = Arc::new(FakeClock::new(at(value["issued_at"].as_u64().unwrap())));
        let live = Arc::new(FakeLive::new(School::invented(), pass.release.clone()));
        run(live.change_access(
            &World::Live,
            &pass.person,
            &AccessChange::MoveTo(pass.app_version.clone()),
            clock.now(),
        ))
        .unwrap();
        let machine = Visitor::new("pupil-1")
            .on("version-steps", "version-steps", pass.epoch)
            .machine();
        let ledger = Arc::new(FakeLedger::default());
        run(ledger.save_machine(&machine)).unwrap();
        run(ledger.save_version(&built("version-steps"))).unwrap();
        Self {
            pages: vec![ActivePage {
                pass: pass.clone(),
                world: World::Live,
                may_write: true,
                fixed_time: None,
                form: Some(form()),
            }],
            caller: machine.id.clone(),
            wire: Some(signed(&value)),
            pass,
            machine,
            clock,
            ledger,
            live,
            op: Operation::Read(Read::Extra(extra("version-steps", "tick"))),
        }
    }

    pub fn main() -> Self {
        let mut rig = Self::current();
        rig.pass = serde_json::from_value(example("valid-main")).unwrap();
        rig.machine.purpose = yours_core::machine::Purpose::App(main_app("release-1"));
        rig.op = Operation::Read(Read::Me);
        rig.sync();
        rig
    }

    pub fn trial() -> Self {
        let mut rig = Self::current();
        let change = AccessChange::StartTrial {
            version: version("version-trial"),
            until: rig.clock.now().plus(20),
            copies: None,
        };
        run(rig
            .live
            .change_access(&World::Live, &rig.pass.person, &change, rig.clock.now()))
        .unwrap();
        rig.pass = serde_json::from_value(example("valid-trial")).unwrap();
        rig.machine = Visitor::new("pupil-1")
            .on("version-trial", "version-trial", epoch(3))
            .machine();
        rig.machine.id = rig.pass.machine.clone();
        rig.caller = rig.machine.id.clone();
        run(rig.ledger.save_version(&built("version-trial"))).unwrap();
        rig.op = Operation::Read(Read::Extra(extra("version-trial", "tick")));
        rig.sync();
        rig
    }

    /// Changes trusted facts together when a test isolates a later decision line.
    pub fn sync(&mut self) {
        run(self.ledger.save_machine(&self.machine)).unwrap();
        self.pages = vec![ActivePage {
            pass: self.pass.clone(),
            world: self.machine.world.clone(),
            may_write: true,
            fixed_time: None,
            form: Some(form()),
        }];
        self.wire = Some(signed(&claims(&self.pass)));
    }

    pub fn service(&self) -> Access {
        Access::new(
            key(),
            self.clock.clone(),
            self.ledger.clone(),
            self.live.clone(),
            self.pages.clone(),
        )
    }

    pub fn call(&self, access: &Access) -> Result<Output, Error> {
        run(access.execute(&self.caller, self.wire.as_ref(), &self.op))
    }

    pub fn result(&self) -> Result<Output, Error> {
        self.call(&self.service())
    }

    pub fn missing_record() -> Result<Output, Error> {
        Ok(Output::Read(json!({"found": false})))
    }

    pub fn deny(&self, why: Refusal) {
        assert_eq!(self.result(), Err(Error::Refused(why)));
    }
}

/// The form that every page of these tests was sent with.
pub fn form() -> FormId {
    FormId::new("b".repeat(32)).unwrap()
}

pub fn message(to: &str) -> Operation {
    Operation::Save {
        step: step(1),
        form: form(),
        write: Write::CreateMessage(NewMessage {
            to: person(to),
            about_pupil: person("pupil-1"),
            text: Text::new("test message").unwrap(),
        }),
    }
}

pub fn expect_allowed(rig: &Rig) {
    assert_eq!(rig.result(), Rig::missing_record());
}

pub fn shared(rig: &mut Rig) {
    let AppVersion::Wish(version) = &rig.pass.app_version else {
        return;
    };
    rig.machine.purpose = yours_core::machine::Purpose::App(yours_core::serves::Serves::Shared {
        version: version.clone(),
    });
    rig.sync();
}
