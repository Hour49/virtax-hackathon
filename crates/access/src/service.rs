//! One data request: gather the facts, decide, then let the store act.

use crate::pages::{ActivePage, PageEnd, Pages, SaveUncertain};
use crate::pass::{Key, authentic, sign};
use crate::saves::Saves;
use crate::watch::{Note, Watch, Watched, name_in_app, name_of};
use crate::{Error, Operation, Output};
use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::Poll;
use std::time::Instant;
use tracing::Instrument;
use yours_core::Answer;
use yours_core::access::{Arrival, Arrived, Refusal, Wishes, check_arrival};
use yours_core::formats::pass::Pass;
use yours_core::ids::{FormId, MachineId, RequestId, VersionId};
use yours_core::machine::MachineRecord;
use yours_core::ports::app_store::AppStore;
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
    /// The same store, if it has an app package.
    app: Option<Arc<dyn AppStore>>,
    pages: Pages,
    saves: Saves,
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
            app: None,
            pages: Pages::new(pages),
            saves: Saves::default(),
            most_running: MOST_RUNNING,
        }
    }

    /// The data are those of an app package. Without it, each request for them is refused.
    pub fn with_app(mut self, app: Arc<dyn AppStore>) -> Self {
        self.app = Some(app);
        self
    }

    /// The time by which it decides.
    pub fn now(&self) -> Time {
        self.clock.now()
    }

    /// Another limit than `MOST_RUNNING`.
    pub fn with_most_running(mut self, most: usize) -> Self {
        self.most_running = most;
        self
    }

    /// Another limit than 5,000 saves in a day, for one person in one version.
    pub fn with_most_saves(mut self, most: usize) -> Self {
        self.saves = Saves::at_most(most);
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
            let store_asked = OnceLock::new();
            let result = self.answer(machine, pass, operation, &store_asked);
            say_if_refused(machine, operation, result.await)
        })
    }

    /// Like `execute`, but a read is given up when `time_is_up` ends. A save never is: cut off, nobody would
    /// know whether it was done.
    ///
    /// `time_is_up` is asked only when the read has to wait. So the time has to begin with its first look, not
    /// before: many callers answer at once, and have no runtime that could wait.
    pub fn execute_within<'a>(
        &'a self,
        machine: &'a MachineId,
        pass: Option<&'a Secret<String>>,
        operation: &'a Operation,
        mut time_is_up: Pin<Box<dyn Future<Output = ()> + Send + 'a>>,
    ) -> Answer<'a, Output, Error> {
        let name = match operation {
            Operation::Read(read) | Operation::ReadV2(read) => name_of(read),
            Operation::ReadApp { read, .. } => name_in_app(read),
            Operation::Save { .. } | Operation::SaveV2 { .. } | Operation::SaveApp { .. } => {
                return Box::pin(self.save(machine, pass, operation, time_is_up));
            }
        };
        Box::pin(async move {
            // The store may say in here what exactly it waits for.
            let span = tracing::warn_span!("read", waits_for = tracing::field::Empty);
            let (began, store_asked) = (Instant::now(), OnceLock::new());
            let answer = self.answer(machine, pass, operation, &store_asked);
            let mut answer = Box::pin(answer.instrument(span.clone()));
            let in_time = std::future::poll_fn(|context| match answer.as_mut().poll(context) {
                Poll::Ready(result) => Poll::Ready(Some(result)),
                Poll::Pending => time_is_up.as_mut().poll(context).map(|()| None),
            });
            let in_time = in_time.await;
            // Whoever still waits hears now that nobody wants the answer any more.
            drop(answer);
            let _in_the_span = span.enter();
            let Some(result) = in_time else {
                if let Some(own) = self.own_pass(machine, pass) {
                    self.pages.read_given_up(&own);
                }
                say_what_took_so_long(machine, name, began, store_asked.get());
                return Err(Error::TookTooLong);
            };
            say_if_refused(machine, operation, result)
        })
    }

    /// It goes on when its time is over. But the doorman hangs up soon after that, and what the app shows then
    /// is not the version's fault. So a watched page has a late save until its answer is there.
    async fn save(
        &self,
        machine: &MachineId,
        pass: Option<&Secret<String>>,
        operation: &Operation,
        mut time_is_up: Pin<Box<dyn Future<Output = ()> + Send + '_>>,
    ) -> Result<Output, Error> {
        let own = self.own_pass(machine, pass);
        let own = own.as_ref();
        let mut is_late = false;
        let mut save = self.execute(machine, pass, operation);
        let result = std::future::poll_fn(|context| {
            let answer = save.as_mut().poll(context);
            if answer.is_pending() && !is_late && time_is_up.as_mut().poll(context).is_ready() {
                is_late = true;
                if let Some(own) = own {
                    self.pages.watching(own, Watch::a_save_is_late);
                }
            }
            answer
        });
        let result = result.await;
        if let Some(own) = own.filter(|_| is_late) {
            self.pages.watching(own, Watch::a_late_save_has_its_answer);
        }
        result
    }

    /// The pass, if it is ours, unchanged, and for this machine.
    fn own_pass(&self, machine: &MachineId, wire: Option<&Secret<String>>) -> Option<Pass> {
        let pass = authentic(&self.key, wire?)?;
        (pass.machine == *machine).then_some(pass)
    }

    /// Was a read of this page given up because its time was over? We saw that ourselves, whatever its app
    /// says. Ask before `end`, which forgets the page.
    pub fn data_took_too_long(&self, request: &RequestId) -> bool {
        self.pages.took_too_long(request)
    }

    /// Did we refuse a save of this page, because there were too many? Ask before `end`, which forgets the page.
    pub fn too_many_saves(&self, request: &RequestId) -> bool {
        self.pages.too_many_saves(request)
    }

    /// Did the store refuse a save of this page, because a trial doesn't save that? Ask before `end`, too.
    pub fn trial_did_not_save(&self, request: &RequestId) -> bool {
        self.pages.trial_did_not_save(request)
    }

    async fn answer(
        &self,
        machine: &MachineId,
        wire: Option<&Secret<String>>,
        operation: &Operation,
        store_asked: &OnceLock<Instant>,
    ) -> Result<Output, Error> {
        let pass = wire.and_then(|wire| authentic(&self.key, wire));
        let own = pass.as_ref().filter(|pass| pass.machine == *machine);
        // Before the first `await`, so the list has the order in which they arrived.
        let note = own.map(|pass| Note::new(&self.pages, pass, operation));
        let note = note.transpose()?.flatten();
        let decided = self.decide(machine, pass.as_ref(), own, operation, store_asked);
        let result = decided.await;
        if let Some(note) = note {
            note.over(&result);
        }
        result
    }

    /// `own` is the pass, if it is for this machine. `store_asked` gets the moment when the ledger has
    /// answered and the store is asked.
    async fn decide(
        &self,
        machine: &MachineId,
        pass: Option<&Pass>,
        own: Option<&Pass>,
        operation: &Operation,
        store_asked: &OnceLock<Instant>,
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
            Operation::Read(_) | Operation::ReadV2(_) | Operation::ReadApp { .. } => None,
            Operation::Save { form, step, .. }
            | Operation::SaveV2 { form, step, .. }
            | Operation::SaveApp { form, step, .. } => Some((form, *step)),
        };
        let saves = form.is_some();
        let names = pass.map(|pass| &pass.request);
        let started = place.start(names, saves, |page| {
            // A refusal says more than the ledger's failure, so it goes first.
            let none = Wishes::default();
            let known = wishes.as_ref().unwrap_or(&none);
            let checked = check(
                machine.as_ref(),
                pass,
                page,
                known,
                form.map(|(form, _)| form),
                now,
            )?;
            wishes.as_ref().map_err(|error| *error)?;
            if let Some((pass, (_, step))) = own.zip(form) {
                self.saves.one_more(checked.0.world(), pass, step, now)?;
            }
            Ok(checked)
        });
        if let (Err(Error::TooManySaves), Some(own)) = (&started, own) {
            self.pages.save_refused(own);
        }
        let (arrived, time) = started?;
        store_asked.get_or_init(Instant::now);
        let result = self.act(&arrived, operation, time).await;
        // Only the store knows whether somebody tries this version. No version can say it.
        if let (Err(Error::Refused(Refusal::TrialMayNotSave)), Some(own)) = (&result, own) {
            self.pages.not_in_a_trial(own);
        }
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

    fn app(&self) -> Result<&dyn AppStore, Error> {
        let app = self.app.as_deref();
        app.ok_or(Error::Refused(Refusal::OperationNotAllowed))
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
            Operation::ReadApp { contract, read } => {
                let value = self.app()?.read_app(arrived, contract, read, now).await;
                value.map(Output::Read).map_err(Error::from_read)
            }
            Operation::SaveApp {
                contract,
                step,
                write,
                ..
            } => {
                let saved = self.app()?.save_app(arrived, *step, contract, write, now);
                let saved = saved.await;
                saved.map(Output::Saved).map_err(Error::from_save)
            }
        }
    }
}

fn say_if_refused(
    machine: &MachineId,
    operation: &Operation,
    result: Result<Output, Error>,
) -> Result<Output, Error> {
    if let Err(error) = &result {
        // A machine can be refused as often as it likes. Whoever gives it the answer limits the lines in the log.
        tracing::debug!(%machine, ?operation, ?error, "no data for this request");
    }
    result
}

/// One line for a read that was given up. The store knows more than `database`, and says it in the span.
fn say_what_took_so_long(
    machine: &MachineId,
    operation: &str,
    began: Instant,
    store_asked: Option<&Instant>,
) {
    let now = Instant::now();
    let waits_for = match store_asked {
        None => "ledger",
        Some(_) => "database",
    };
    let store_asked = store_asked.copied().unwrap_or(now);
    let ledger_ms = store_asked.duration_since(began).as_millis();
    let database_ms = now.duration_since(store_asked).as_millis();
    tracing::warn!(%machine, operation, waits_for, ledger_ms, database_ms, "data took too long");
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
            copies: None,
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
