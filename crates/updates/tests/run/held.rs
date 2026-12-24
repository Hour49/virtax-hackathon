//! The run, with a turnstile before every step of a version. The test sees what is there at the same time, and
//! chooses what goes on.

use crate::stage::{NEW, Now, Program, Stage};
use crate::turnstile::{Turnstile, with_help};
use futures_util::future::{join, poll_fn};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use yours_core::Answer;
use yours_core::formats::check::Check;
use yours_core::ids::{FamilyId, PersonId, UpdateId};
use yours_core::machine::Purpose;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::updates::{
    BuildAgain, BuiltAgain, Compared, FourWay, Itself, NewRelease, NoBuild, OldWithNew, OnePerson,
    RecordsOfPeople, TryOrder, Twice, Worlds,
};
use yours_core::ports::versions::{CheckError, CheckRun, Checks};
use yours_core::serves::{AppVersion, Serves};
use yours_core::version::{OldVersionSafety, Verdict, VersionRecord};
use yours_testkit::build::release as release_id;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::places::Places;
use yours_testkit::run;
use yours_updates::copy::Copier;
use yours_updates::run::{NotDone, OwnerSays};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Build,
    Check,
    Compare,
    Records,
    OldVersion,
    /// Test worlds, or the build of a version, are about to be removed. Only with `Trouble::removals_wait`.
    Remove,
}

/// One step that waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The name of the wish, or "main" for the plain new app.
    pub of: String,
    pub what: What,
}

impl Step {
    pub fn is(&self, of: &str, what: What) -> bool {
        self.of == of && self.what == what
    }
}

pub type Steps = Arc<Turnstile<Step>>;

pub struct Held<T: ?Sized> {
    pub inner: Arc<T>,
    pub ledger: Arc<FakeLedger>,
    pub steps: Option<Steps>,
    /// The test of an old version is a fake here. With this, it has a world while it waits.
    pub copier: Option<Arc<Copier>>,
}

impl<T: ?Sized> Held<T> {
    async fn pass(&self, of: &str, what: What) {
        if let Some(steps) = &self.steps {
            let of = of.to_owned();
            steps.pass(Step { of, what }).await;
        }
    }

    /// The wish that runs in this world.
    fn runs_in(&self, world: &TestWorld) -> String {
        // Not through the port: a failure that is planned for the program is not ours.
        let rows = self.ledger.open_again();
        let row = run(rows.machine(&world.app)).unwrap().unwrap();
        let Purpose::App(serves) = row.purpose else {
            panic!("it runs no app");
        };
        match serves.app_version() {
            AppVersion::Main => "main".to_owned(),
            AppVersion::Wish(id) => {
                let row = run(rows.version(&id)).unwrap().unwrap();
                row.family.to_string()
            }
        }
    }
}

impl BuildAgain for Held<dyn BuildAgain> {
    fn one_try<'a>(&'a self, order: &'a TryOrder) -> Answer<'a, BuiltAgain, NoBuild> {
        Box::pin(async move {
            self.pass(order.old.family.as_str(), What::Build).await;
            self.inner.one_try(order).await
        })
    }
}

impl Checks for Held<dyn Checks> {
    fn run<'a>(
        &'a self,
        check: &'a Check,
        wish: Option<&'a FamilyId>,
        world: &'a TestWorld,
    ) -> Answer<'a, CheckRun, CheckError> {
        Box::pin(async move {
            self.pass(&self.runs_in(world), What::Check).await;
            self.inner.run(check, wish, world).await
        })
    }
}

impl FourWay for Held<dyn FourWay> {
    fn compare<'a>(&'a self, worlds: &'a Worlds<'a>) -> Answer<'a, Compared, CheckError> {
        Box::pin(async move {
            let of = self.runs_in(worlds.new_with_wish);
            self.pass(&of, What::Compare).await;
            self.inner.compare(worlds).await
        })
    }

    fn people<'a>(&'a self, release: &'a NewRelease) -> Answer<'a, BTreeSet<PersonId>, CheckError> {
        self.inner.people(release)
    }

    fn with_itself<'a>(&'a self, twice: &'a Twice<'a>) -> Answer<'a, Itself, CheckError> {
        Box::pin(async move {
            self.pass("main", What::Compare).await;
            self.inner.with_itself(twice).await
        })
    }
}

impl RecordsOfPeople for Held<dyn RecordsOfPeople> {
    fn are_found<'a>(&'a self, one: &'a OnePerson<'a>) -> Answer<'a, Verdict, CheckError> {
        Box::pin(async move {
            self.pass(one.family.as_str(), What::Records).await;
            self.inner.are_found(one).await
        })
    }
}

impl OldWithNew for Held<dyn OldWithNew> {
    fn test<'a>(
        &'a self,
        update: &'a UpdateId,
        old: &'a VersionRecord,
        release: &'a NewRelease,
    ) -> Answer<'a, Option<OldVersionSafety>, CheckError> {
        Box::pin(async move {
            let mut world = None;
            if let Some(copier) = &self.copier {
                let release = release_id(NEW);
                let base = self.ledger.base(&release).await.unwrap().unwrap();
                let serves = Serves::Everyone { release };
                let made = copier.world(update, &base.point, &serves).await;
                world = Some((copier, made.unwrap()));
            }
            self.pass(old.family.as_str(), What::OldVersion).await;
            if let Some((copier, world)) = world {
                copier.drop_world(&world.id).await.unwrap();
            }
            self.inner.test(update, old, release).await
        })
    }
}

/// A program whose steps wait.
pub struct HeldProgram {
    pub program: Program,
    steps: Steps,
}

impl HeldProgram {
    pub fn starts(stage: &Stage, places: Places) -> Self {
        let steps = Steps::default();
        let program = stage.start_with(places, Some(&steps));
        Self { program, steps }
    }

    /// It has recovered, and an update has begun if there was none.
    pub fn of(stage: &Stage) -> Self {
        let held = Self::starts(stage, Places::default());
        assert_eq!(run(held.program.updates.recover()), Ok(()));
        if run(stage.ledger.updates()).unwrap().is_empty() {
            stage.begins(&held.program);
        }
        held
    }

    /// `go_on`, and `beside` as soon as the call waits for the first time. After that, the oldest step goes on.
    pub fn one_call_beside<T>(&self, beside: impl Future<Output = T>) -> Option<(Now, T)> {
        with_help(join(self.program.updates.go_on(), beside), || {
            let is_waiting = !self.steps.waiting().is_empty();
            if is_waiting {
                self.steps.call(0);
            }
            is_waiting
        })
    }

    /// Until such a step waits. For something that runs beside a call.
    pub async fn until(&self, is_it: impl Fn(&Step) -> bool) {
        poll_fn(|_| match self.steps.waiting().iter().any(&is_it) {
            true => Poll::Ready(()),
            false => Poll::Pending,
        })
        .await;
    }

    /// One call of `go_on`. `next` is asked each time that nothing goes on without it: which one of these steps
    /// goes on? If it names none, the program ends there, and the answer is `None`.
    pub fn one_call(&self, mut next: impl FnMut(&[Step]) -> Option<usize>) -> Option<Now> {
        with_help(self.program.updates.go_on(), || {
            let waiting = self.steps.waiting();
            // The plain new app says whose fault something is, so nothing may disturb it.
            let is_main = waiting.iter().any(|step| step.of == "main");
            assert!(!is_main || waiting.len() == 1, "beside main: {waiting:?}");
            let which = (!waiting.is_empty()).then(|| next(&waiting)).flatten();
            if let Some(which) = which {
                self.steps.call(which);
            }
            which.is_some()
        })
    }

    /// One call of `go_on`. The first time that `when` is true, the owner gives this answer, and the call goes on
    /// meanwhile. `next` hears whether the answer is done. `None`: the program ended.
    pub fn one_call_with_an_answer(
        &self,
        says: &OwnerSays,
        when: impl Fn(&[Step]) -> bool,
        mut next: impl FnMut(&[Step], bool) -> Option<usize>,
    ) -> (Option<Now>, Option<Result<(), NotDone>>) {
        let (is_asked, said) = (Cell::new(false), RefCell::new(None));
        let updates = &self.program.updates;
        let both = async {
            let (mut go, mut say) = (pin!(updates.go_on()), pin!(updates.owner_says(says)));
            let mut now = None;
            poll_fn(|context| {
                if now.is_none()
                    && let Poll::Ready(ended) = go.as_mut().poll(context)
                {
                    now = Some(ended);
                }
                let waits = is_asked.get() && said.borrow().is_none();
                if waits && let Poll::Ready(done) = say.as_mut().poll(context) {
                    assert_eq!(done, Ok(()), "the answer is refused");
                    *said.borrow_mut() = Some(done);
                    // What it changed can end something.
                    context.waker().wake_by_ref();
                }
                let is_over = !is_asked.get() || said.borrow().is_some();
                now.take_if(|_| is_over).map_or(Poll::Pending, Poll::Ready)
            })
            .await
        };
        let ended = with_help(both, || {
            let waiting = self.steps.waiting();
            if !is_asked.get() && when(&waiting) {
                is_asked.set(true);
                return true;
            }
            let is_said = said.borrow().is_some();
            let which = (!waiting.is_empty()).then(|| next(&waiting, is_said));
            if let Some(Some(which)) = which {
                self.steps.call(which);
            }
            which.flatten().is_some()
        });
        (ended, said.into_inner())
    }

    /// Goes on until it waits for somebody or until no update is left.
    pub fn goes_on(&self, mut next: impl FnMut(&[Step]) -> Option<usize>) -> Option<Now> {
        for _ in 0..500 {
            match self.one_call(&mut next)? {
                Now::GoOn | Now::Over { .. } => {}
                now @ (Now::NoUpdate | Now::WaitsForOwner(_) | Now::NotNow { .. }) => {
                    return Some(now);
                }
            }
        }
        panic!("it never comes to an end");
    }

    /// Goes on until no update is left, also after "not now". The answer is how often it was that.
    pub fn to_the_end(&self, mut next: impl FnMut(&[Step]) -> usize) -> usize {
        for pauses in 0..100 {
            match self.goes_on(|waiting| Some(next(waiting))) {
                Some(Now::NoUpdate) => return pauses,
                Some(Now::NotNow { .. }) => {}
                other => panic!("{other:?}"),
            }
        }
        panic!("it never comes to an end");
    }
}
