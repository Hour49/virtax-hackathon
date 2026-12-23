//! One data request: gather the facts, decide, then let the store act.

use crate::pages::{ActivePage, PageEnd, Pages};
use crate::pass::{Key, authentic, sign};
use crate::{Error, Operation, Output};
use std::fmt;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::access::{Arrival, Arrived, Refusal, Wishes, check_arrival};
use yours_core::ids::{MachineId, RequestId, VersionId};
use yours_core::machine::{MachineRecord, Purpose};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::AppVersion;
use yours_core::time::Time;

/// Decides about every data request, and knows which page requests are running.
pub struct Access {
    key: Key,
    clock: Arc<dyn Clock>,
    ledger: Arc<dyn Ledger>,
    live: Arc<dyn LiveStore>,
    pages: Pages,
}

/// What the ledger says about the calling machine.
struct Caller {
    machine: Option<MachineRecord>,
    wishes: Wishes,
}

impl fmt::Debug for Access {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Access").finish_non_exhaustive()
    }
}

impl Access {
    /// The key is random and made at start. The pages are the router's own records.
    pub fn new(
        key: Key,
        clock: Arc<dyn Clock>,
        ledger: Arc<dyn Ledger>,
        live: Arc<dyn LiveStore>,
        pages: Vec<ActivePage>,
    ) -> Self {
        Self {
            key,
            clock,
            ledger,
            live,
            pages: Pages::new(pages),
        }
    }

    /// The router calls it when it forwards a page request. The answer is the pass for the machine.
    pub fn open(&self, page: ActivePage) -> Result<Secret<String>, Error> {
        let wire = sign(&self.key, &page.pass)?;
        self.pages.open(page, self.clock.now())?;
        Ok(wire)
    }

    /// The router calls it when the page request is over, however it ended. From then on nothing
    /// new starts with its pass. An operation that the store already has runs to its end and gives
    /// its real answer: a save cannot be called back, and "refused" could be a lie.
    pub fn end(&self, request: &RequestId, how: PageEnd) -> Result<(), Error> {
        self.pages.end(request);
        tracing::debug!(%request, ?how, "page ended");
        Ok(())
    }

    /// The machine is the one that the doorman named, never one from a header. Nothing is tried
    /// twice here.
    pub fn execute<'a>(
        &'a self,
        machine: &'a MachineId,
        pass: Option<&'a Secret<String>>,
        operation: &'a Operation,
    ) -> Answer<'a, Output, Error> {
        Box::pin(async move {
            let result = self.answer(machine, pass, operation).await;
            if let Err(error) = &result {
                tracing::warn!(%machine, ?operation, ?error, "no data for this request");
            }
            result
        })
    }

    async fn answer(
        &self,
        machine: &MachineId,
        pass: Option<&Secret<String>>,
        operation: &Operation,
    ) -> Result<Output, Error> {
        let caller = self.caller(machine).await?;
        let now = self.clock.now();
        // Nothing waits between this and the store: a page that ended while the ledger was read is
        // refused.
        let arrived = self.decide(&caller, pass, operation, now)?;
        self.act(&arrived, operation, now).await
    }

    async fn caller(&self, id: &MachineId) -> Result<Caller, Error> {
        let machine = self.ledger.machine(id).await?;
        let version = match machine.as_ref().map(|machine| &machine.purpose) {
            Some(Purpose::App(serves)) => serves.app_version(),
            Some(Purpose::Database | Purpose::Workspace { .. }) | None => AppVersion::Main,
        };
        let wishes = self.wishes(version).await?;
        Ok(Caller { machine, wishes })
    }

    /// The version's own wish and those it is built on, from the ledger alone.
    async fn wishes(&self, version: AppVersion) -> Result<Wishes, Error> {
        let mut seen: Vec<VersionId> = Vec::new();
        let mut families = Vec::new();
        let mut next = version;
        while let AppVersion::Wish(id) = next {
            // A version that is built on itself would keep us here forever.
            if seen.contains(&id) {
                return Err(Error::LedgerUnavailable);
            }
            let found = self.ledger.version(&id).await?;
            let version = found.ok_or(Error::LedgerUnavailable)?;
            families.push(version.family);
            next = version.parent;
            seen.push(id);
        }
        let mut families = families.into_iter();
        Ok(Wishes {
            own: families.next(),
            inherited: families.collect(),
        })
    }

    /// Lines 1 to 4 of the decision, and whether the page may save.
    fn decide(
        &self,
        caller: &Caller,
        wire: Option<&Secret<String>>,
        operation: &Operation,
        now: Time,
    ) -> Result<Arrived, Error> {
        let machine = caller.machine.as_ref();
        let pass = wire.and_then(|wire| authentic(&self.key, wire));
        let page = pass.as_ref().and_then(|pass| self.pages.get(&pass.request));
        // A pass that differs from the router's record of its page counts as no pass.
        let pass = pass.filter(|pass| {
            page.as_ref().is_none_or(|page| {
                page.pass == *pass && machine.is_none_or(|machine| machine.world == page.world)
            })
        });
        let arrived = check_arrival(
            Arrival {
                machine,
                pass: pass.as_ref(),
                page_is_open: page.is_some(),
                wishes: &caller.wishes,
            },
            now,
        )?;
        let saves = matches!(operation, Operation::Save { .. });
        if saves && !page.is_some_and(|page| page.may_write) {
            return Err(Refusal::OperationNotAllowed.into());
        }
        Ok(arrived)
    }

    /// The store checks lines 5 to 7 itself.
    async fn act(
        &self,
        arrived: &Arrived,
        operation: &Operation,
        now: Time,
    ) -> Result<Output, Error> {
        match operation {
            Operation::Read(read) => {
                let value = self.live.read(arrived, read, now).await;
                value.map(Output::Read).map_err(Error::from_read)
            }
            Operation::Save { step, write } => {
                let saved = self.live.save(arrived, *step, write, now).await;
                saved.map(Output::Saved).map_err(Error::from_save)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use yours_core::formats::class_app_v1::{NewMessage, Read, Write};
    use yours_core::ports::live::{AccessChange, Saved};
    use yours_core::serves::World;
    use yours_core::text::Text;
    use yours_testkit::build::{Visitor, asked, person, step, version, wish};
    use yours_testkit::ledger::FakeLedger;
    use yours_testkit::live::{FakeLive, LiveCall, LiveFault};
    use yours_testkit::run;
    use yours_testkit::school::School;
    use yours_testkit::system::FakeClock;

    struct Setup {
        access: Access,
        clock: Arc<FakeClock>,
        ledger: Arc<FakeLedger>,
        live: Arc<FakeLive>,
        page: ActivePage,
        machine: MachineRecord,
        wire: Secret<String>,
    }

    /// `pupil-1` sends a form on the main app.
    fn setup() -> Setup {
        let visitor = Visitor::new("pupil-1");
        let machine = visitor.machine();
        let clock = Arc::new(FakeClock::new(visitor.now));
        let ledger = Arc::new(FakeLedger::default());
        run(ledger.save_machine(&machine)).unwrap();
        let live = Arc::new(FakeLive::new(School::invented(), visitor.release.clone()));
        let key = Secret::new([5; 32]);
        let access = Access::new(key, clock.clone(), ledger.clone(), live.clone(), vec![]);
        let page = ActivePage {
            pass: visitor.pass(),
            world: World::Live,
            may_write: true,
        };
        let wire = access.open(page.clone()).unwrap();
        Setup {
            access,
            clock,
            ledger,
            live,
            page,
            machine,
            wire,
        }
    }

    impl Setup {
        fn send(&self, operation: &Operation) -> Result<Output, Error> {
            run(self
                .access
                .execute(&self.machine.id, Some(&self.wire), operation))
        }

        fn end(&self) {
            let request = &self.page.pass.request;
            self.access.end(request, PageEnd::Cancelled).unwrap();
        }
    }

    fn message() -> Operation {
        Operation::Save {
            step: step(1),
            write: Write::CreateMessage(NewMessage {
                to: person("teacher-1"),
                about_pupil: person("pupil-1"),
                text: Text::new("a private message").unwrap(),
            }),
        }
    }

    #[test]
    fn a_save_without_an_answer_stays_uncertain_and_is_not_repeated() {
        for fault in [LiveFault::Lost, LiveFault::LostButDone] {
            let setup = setup();
            setup.live.faults.next(LiveCall::Save, fault);
            // Is reached only by a second try.
            setup.live.faults.next(LiveCall::Save, LiveFault::Fails);
            assert_eq!(setup.send(&message()), Err(Error::SaveUncertain));
            assert_eq!(setup.live.faults.left(), 1);
        }
    }

    #[test]
    fn a_save_that_failed_and_a_read_without_an_answer_are_not_uncertain() {
        let setup = setup();
        setup.live.faults.next(LiveCall::Save, LiveFault::Fails);
        assert_eq!(setup.send(&message()), Err(Error::StoreUnavailable));
        setup.live.faults.next(LiveCall::Read, LiveFault::Lost);
        let read = setup.send(&Operation::Read(Read::Me));
        assert_eq!(read, Err(Error::StoreUnavailable));
    }

    #[test]
    fn a_machine_learns_nothing_from_an_uncertain_save() {
        let refused = Error::Refused(Refusal::PassInvalid).guest();
        assert_eq!(Error::SaveUncertain.guest(), refused);
        assert_eq!(Error::NotSigned.guest(), refused);
    }

    #[test]
    fn a_page_that_ends_while_the_ledger_is_read_starts_nothing() {
        let setup = setup();
        let caller = run(setup.access.caller(&setup.machine.id)).unwrap();
        setup.end();
        let now = setup.clock.now();
        let decided = setup
            .access
            .decide(&caller, Some(&setup.wire), &message(), now);
        assert_eq!(decided, Err(Error::Refused(Refusal::PageEnded)));
    }

    #[test]
    fn a_save_that_the_store_has_gets_its_real_answer_although_the_page_ends() {
        let setup = setup();
        let caller = run(setup.access.caller(&setup.machine.id)).unwrap();
        let now = setup.clock.now();
        let decided = setup
            .access
            .decide(&caller, Some(&setup.wire), &message(), now);
        let arrived = decided.unwrap();
        setup.end();
        let saved = run(setup.access.act(&arrived, &message(), now));
        assert!(matches!(saved, Ok(Output::Saved(Saved::Now(_)))));
        let next = setup.send(&message());
        assert_eq!(next, Err(Error::Refused(Refusal::PageEnded)));
    }

    #[test]
    fn a_page_whose_end_was_never_reported_is_removed_after_its_pass() {
        let setup = setup();
        setup.clock.pass(60);
        let mut pass = Visitor::new("pupil-1").at(setup.clock.now()).pass();
        pass.request = RequestId::new("request-2").unwrap();
        let next = ActivePage {
            pass,
            ..setup.page.clone()
        };
        setup.access.open(next).unwrap();
        assert!(setup.access.pages.get(&setup.page.pass.request).is_none());
    }

    #[test]
    fn a_version_built_on_itself_is_refused() {
        let setup = setup();
        let mut first = asked("first");
        first.parent = wish("second");
        let mut second = asked("second");
        second.parent = wish("first");
        run(setup.ledger.save_version(&first)).unwrap();
        run(setup.ledger.save_version(&second)).unwrap();
        let wishes = run(setup.access.wishes(AppVersion::Wish(version("first"))));
        assert_eq!(wishes, Err(Error::LedgerUnavailable));
    }

    #[test]
    fn the_epoch_of_a_trial_does_not_fit_the_main_app() {
        let mut setup = setup();
        let person = &setup.page.pass.person;
        let trial = AccessChange::StartTrial {
            version: version("a-trial"),
            until: setup.clock.now().plus(20),
        };
        let now = setup.clock.now();
        let row = run(setup.live.change_access(&World::Live, person, &trial, now)).unwrap();
        assert!(setup.send(&Operation::Read(Read::Me)).is_ok());
        setup.page.pass.epoch = row.last_epoch();
        setup.page.pass.request = RequestId::new("request-2").unwrap();
        setup.wire = setup.access.open(setup.page.clone()).unwrap();
        let read = setup.send(&Operation::Read(Read::Me));
        assert_eq!(read, Err(Error::Refused(Refusal::NotCurrent)));
    }

    #[test]
    fn debug_shows_no_data() {
        let sent = format!("{:?}", message());
        let read = format!("{:?}", Output::Read(json!("a private message")));
        let now = format!(
            "{:?}",
            Output::Saved(Saved::Now(json!("a private message")))
        );
        for text in [sent, read, now] {
            assert!(
                text.contains("[hidden]") && !text.contains("private"),
                "{text}"
            );
        }
    }
}
