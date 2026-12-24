//! The data endpoint with a switch for each defence. It exists only in this test and in the live
//! program next to it: `control` itself has no switches.
//!
//! A defence is switched off in front of the real check, which then sees a request that it has to let
//! through. So the check itself is always the one that `control` has.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use control::shell::data::{DataEndpoint, MACHINE_HEADER};
use control::shell::site::{Answered, Site};
use http::{HeaderValue, Request, Response, StatusCode};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
use yours_access::{Access, ActivePage, PageEnd, verify};
use yours_core::access::Wishes;
use yours_core::formats::class_app_v1::Read;
use yours_core::formats::pass::Pass;
use yours_core::ids::{PersonId, ReleaseId};
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::Visitor;

pub const PASS: &str = "x-app-pass";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Defence {
    /// The doorman says which machine is calling. Off: the machine in the pass is believed.
    MachineNamed,
    /// We signed the pass, and we know its page. Off: any pass is believed.
    Signature,
    /// The pass ends with its page. Off: it lives as long as its time says.
    PageEnd,
    /// Without a pass there is no data. Off: the last pass of this machine counts.
    PassNeeded,
    /// The app's rules say what a person may see. Off: whoever is asked for is shown.
    Rules,
}

pub const ALL: [Defence; 5] = [
    Defence::MachineNamed,
    Defence::Signature,
    Defence::PageEnd,
    Defence::PassNeeded,
    Defence::Rules,
];

pub struct Switches {
    pub inner: DataEndpoint,
    pub access: Arc<Access>,
    pub key: Secret<[u8; 32]>,
    pub live: Arc<dyn LiveStore>,
    pub release: ReleaseId,
    pub clock: Arc<dyn Clock>,
    pub off: Mutex<BTreeSet<Defence>>,
    /// The last good pass of each machine.
    pub last: Mutex<BTreeMap<String, String>>,
}

impl Switches {
    pub fn switch_off(&self, defences: &[Defence]) {
        *self.off.lock().unwrap() = defences.iter().copied().collect();
    }

    fn is_off(&self, defence: Defence) -> bool {
        self.off.lock().unwrap().contains(&defence)
    }

    /// Changes the request, and opens a page for its pass if a switch asks for that.
    fn weaken(&self, request: &mut Request<Vec<u8>>) -> Option<Pass> {
        let headers = request.headers_mut();
        let machine = headers.get(MACHINE_HEADER)?.to_str().ok()?.to_owned();
        let mut reopen = self.is_off(Defence::PageEnd);
        if !headers.contains_key(PASS) && self.is_off(Defence::PassNeeded) {
            let last = self.last.lock().unwrap().get(&machine).cloned()?;
            headers.insert(PASS, last.parse().unwrap());
            reopen = true;
        }
        let wire = headers.get(PASS)?.to_str().ok()?.to_owned();
        let claims = claims(&wire)?;
        let signed = verify(&self.key, &Secret::new(wire.clone()), self.clock.as_ref()).is_ok();
        if signed && claims.machine.as_str() == machine {
            self.last.lock().unwrap().insert(machine, wire);
        }
        if self.is_off(Defence::MachineNamed) {
            let named = HeaderValue::from_str(claims.machine.as_str()).unwrap();
            headers.insert(MACHINE_HEADER, named);
        }
        if !(signed && reopen || !signed && self.is_off(Defence::Signature)) {
            return None;
        }
        let page = ActivePage {
            pass: claims.clone(),
            world: World::Live,
            may_write: false,
            form: None,
            fixed_time: None,
        };
        // It fails for a page that is still open. Then there is nothing to do.
        let wire = self.access.open(page).ok()?;
        headers.insert(PASS, wire.expose().parse().unwrap());
        Some(claims)
    }

    /// What the store shows the person themself.
    async fn as_that_person(&self, person: &PersonId) -> Response<Vec<u8>> {
        let row = self.live.access(&World::Live, person).await.unwrap();
        let visitor = Visitor {
            person: person.clone(),
            version: AppVersion::Main,
            epoch: row.unwrap().epoch(),
            release: self.release.clone(),
            wishes: Wishes::default(),
            ..Visitor::new(person.as_str()).at(self.clock.now())
        };
        let read = Read::Submissions {
            assignment: None,
            pupil: Some(person.clone()),
        };
        let arrived = visitor.arrive();
        let shown = self.live.read(&arrived, &read, self.clock.now());
        Response::new(serde_json::to_vec(&shown.await.unwrap()).unwrap())
    }
}

impl Site for Switches {
    fn answer<'a>(&'a self, mut request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let opened = self.weaken(&mut request);
            let asked_for = request.uri().query().and_then(|q| q.strip_prefix("pupil="));
            let asked_for = asked_for.and_then(|id| PersonId::new(id).ok());
            let mut answer = self.inner.answer(request).await;
            if let Some(pass) = opened {
                let _ = self.access.end(&pass.request, PageEnd::Finished);
            }
            if let Some(person) = asked_for
                && answer.status() == StatusCode::OK
                && self.is_off(Defence::Rules)
            {
                answer = self.as_that_person(&person).await;
            }
            answer
        })
    }
}

/// What a pass says, whoever wrote it.
pub fn claims(wire: &str) -> Option<Pass> {
    let claims = wire.split('.').nth(1)?;
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).ok()?).ok()
}

/// A pass that says this, with a signature that was made for another one.
pub fn made_up(pass: &Pass, signature_of: &str) -> String {
    let claims = URL_SAFE_NO_PAD.encode(serde_json::to_vec(pass).unwrap());
    let signature = signature_of.rsplit_once('.').unwrap().1;
    format!("v1.{claims}.{signature}")
}
