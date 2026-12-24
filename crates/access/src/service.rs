//! One data request: gather the facts, decide, then let the store act.

use crate::pages::{ActivePage, PageEnd, Pages, SaveUncertain};
use crate::pass::{Key, authentic, sign};
use crate::watch::{Note, Watch, Watched};
use crate::{Error, Operation, Output};
use std::fmt;
use std::pin::Pin;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::access::{Arrival, Arrived, Refusal, Wishes, check_arrival};
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, MachineId, RequestId, VersionId};
use yours_core::machine::MachineRecord;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::LiveStore;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::time::Time;

/// How many data requests of one page may run at once (starting value). The connections to the
/// database are shared by everyone, so one hostile page must not hold them all.
pub const MOST_RUNNING: usize = 4;

/// Decides about every data request, and knows which page requests are running.
pub struct Access {
    key: Key,
    clock: Arc<dyn Clock>,
    ledger: Arc<dyn Ledger>,
    live: Arc<dyn LiveStore>,
    pages: Pages,
    most_running: usize,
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
            most_running: MOST_RUNNING,
        }
    }

    /// Another limit than `MOST_RUNNING`.
    pub fn with_most_running(mut self, most: usize) -> Self {
        self.most_running = most;
        self
    }

    /// The router calls it when it forwards a page request. The answer is the pass for the machine.
    pub fn open(&self, page: ActivePage) -> Result<Secret<String>, Error> {
        let wire = sign(&self.key, &page.pass)?;
        self.pages.open(page, None, self.clock.now())?;
        Ok(wire)
    }

    /// Like `open`, and writes down what comes with this pass, at most `most` operations. For a visit to
    /// a test world.
    pub fn open_watched(&self, page: ActivePage, most: usize) -> Result<Secret<String>, Error> {
        let wire = sign(&self.key, &page.pass)?;
        let watch = Watch::new(most);
        self.pages.open(page, Some(watch), self.clock.now())?;
        Ok(wire)
    }

    /// Like `end`, and gives the recording away. `None`: the page has ended already, or nobody watched
    /// it. That is not the same as a page without operations.
    pub fn end_watched(&self, request: &RequestId) -> Option<Watched> {
        self.pages.end_watched(request)
    }

    /// The router calls it when the page request is over, however it ended. From then on nothing
    /// new starts with its pass. A data request that already runs goes on and gives its real answer,
    /// because a save cannot be called back. Such a save is uncertain here: nobody hears its answer.
    pub fn end(&self, request: &RequestId, how: PageEnd) -> Result<(), SaveUncertain> {
        let ended = self.pages.end(request);
        tracing::debug!(%request, ?how, uncertain = ended.is_err(), "page ended");
        ended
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

    /// Like `execute`, but a read is given up when `time_is_up` ends. A save never is: cut off, nobody would
    /// know whether it was done.
    ///
    /// `time_is_up` is asked only when the read has to wait. So the time has to begin with its first look, not
    /// before: many callers answer at once, and have no runtime that could wait.
    ///
    /// NOT BUILT YET (spec 02, "A read has 1.5 seconds"): the time is ignored.
    pub fn execute_within<'a>(
        &'a self,
        machine: &'a MachineId,
        pass: Option<&'a Secret<String>>,
        operation: &'a Operation,
        time_is_up: Pin<Box<dyn Future<Output = ()> + Send + 'a>>,
    ) -> Answer<'a, Output, Error> {
        drop(time_is_up);
        self.execute(machine, pass, operation)
    }

    /// Was a read of this page given up because its time was over? We saw that ourselves, whatever its app
    /// says. Ask before `end`, which forgets the page.
    ///
    /// NOT BUILT YET (spec 02, "A read has 1.5 seconds").
    pub fn data_took_too_long(&self, _request: &RequestId) -> bool {
        false
    }

    async fn answer(
        &self,
        machine: &MachineId,
        wire: Option<&Secret<String>>,
        operation: &Operation,
    ) -> Result<Output, Error> {
        let pass = wire.and_then(|wire| authentic(&self.key, wire));
        let own = pass.as_ref().filter(|pass| pass.machine == *machine);
        // Before the first `await`, so the list has the order in which they arrived.
        let note = own.map(|pass| Note::new(&self.pages, pass, operation));
        let note = note.transpose()?.flatten();
        let result = self.decide(machine, pass.as_ref(), own, operation).await;
        if let Some(note) = note {
            note.over(&result);
        }
        result
    }

    /// `own` is the pass, if it is for this machine.
    async fn decide(
        &self,
        machine: &MachineId,
        pass: Option<&Pass>,
        own: Option<&Pass>,
        operation: &Operation,
    ) -> Result<Output, Error> {
        // Before the first `await`: whoever waits for the ledger has a place already.
        let place = self.pages.place(own, self.most_running)?;
        let wishes = match own.filter(|_| place.has_page()) {
            Some(pass) => self.wishes(pass.app_version.clone()).await,
            None => Ok(Wishes::default()),
        };
        // The machine comes last, because its state can change while we read the rest. Nothing waits
        // between this and the store.
        let machine = self.ledger.machine(machine).await?;
        let now = self.clock.now();
        let form = match operation {
            Operation::Read(_) | Operation::ReadV2(_) => None,
            Operation::Save { form, .. } | Operation::SaveV2 { form, .. } => Some(form),
        };
        let saves = form.is_some();
        let names = pass.map(|pass| &pass.request);
        let (arrived, time) = place.start(names, saves, |page| {
            // A refusal says more than the ledger's failure, so it goes first.
            let none = Wishes::default();
            let known = wishes.as_ref().unwrap_or(&none);
            let checked = check(machine.as_ref(), pass, page, known, form, now)?;
            wishes.as_ref().map_err(|error| *error)?;
            Ok(checked)
        })?;
        let result = self.act(&arrived, operation, time).await;
        if saves && result != Err(Error::SaveUncertain) {
            place.save_is_certain();
        }
        result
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
            Operation::Save { step, write, .. } => {
                let saved = self.live.save(arrived, *step, write, now).await;
                saved.map(Output::Saved).map_err(Error::from_save)
            }
            Operation::ReadV2(read) => {
                let value = self.live.read_v2(arrived, read, now).await;
                value.map(Output::Read).map_err(Error::from_read)
            }
            Operation::SaveV2 { step, write, .. } => {
                let saved = self.live.save_v2(arrived, *step, write, now).await;
                saved.map(Output::Saved).map_err(Error::from_save)
            }
        }
    }
}

/// Lines 1 to 4 of the decision, and whether the page may save with this form, which only a save
/// has. The time is the one for the store.
fn check(
    machine: Option<&MachineRecord>,
    pass: Option<&Pass>,
    page: Option<&ActivePage>,
    wishes: &Wishes,
    form: Option<&FormId>,
    now: Time,
) -> Result<(Arrived, Time), Error> {
    // A pass that differs from the router's record of its page counts as no pass.
    let pass = pass.filter(|pass| {
        page.is_none_or(|page| {
            page.pass == **pass && machine.is_none_or(|machine| machine.world == page.world)
        })
    });
    let arrival = Arrival {
        machine,
        pass,
        page_is_open: page.is_some(),
        wishes,
    };
    let arrived = check_arrival(arrival, now)?;
    if form.is_some() {
        if !page.is_some_and(|page| page.may_write) {
            return Err(Refusal::OperationNotAllowed.into());
        }
        if form != page.and_then(|page| page.form.as_ref()) {
            return Err(Error::OtherForm);
        }
    }
    let time = match arrived.world() {
        World::Live => now,
        World::Test(_) => page.and_then(|page| page.fixed_time).unwrap_or(now),
    };
    Ok((arrived, time))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use yours_core::formats::class_app_v1::{NewMessage, Read, Write};
    use yours_core::ports::live::{AccessChange, Saved};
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
            form: Some(a_form()),
            fixed_time: None,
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
    }

    fn a_form() -> FormId {
        FormId::new("b".repeat(32)).unwrap()
    }

    fn message() -> Operation {
        Operation::Save {
            step: step(1),
            form: a_form(),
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
        assert_eq!(Error::TooManyRequests.guest(), refused);
        assert_eq!(Error::OtherForm.guest(), refused);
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
        assert!(!setup.access.pages.has(&setup.page.pass.request));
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
