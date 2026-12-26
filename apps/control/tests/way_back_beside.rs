//! A switch beside everything else that the program does meanwhile: the regular tidying, people who open pages and save,
//! and a wish that is tested. The switch, the way back, the fleet and its recovery are the real ones, on one ledger, one
//! virtax and one live database. Only those are fakes. Each number is one evening. `TROUBLES=217` plays one again, and
//! `TROUBLES=1-5000` plays more than the usual ones:
//!
//! `TROUBLES=217 cargo test --locked -p control --test way_back_beside -- --nocapture`
//!
//! **Green says that all is in order at the end of these evenings, and no more.** Nobody looks at:
//! - points that stay;
//! - the disk of the old live database while a way back is not over (`way_back_tidied.rs` does);
//! - how long nobody can open a page, as long as it is less than an hour. The longest times are printed;
//! - the real start of `control`. It is only copied here (`lives`), and `start_without_room.rs` has the real one;
//! - versions: nobody has a wish.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

#[path = "../../../crates/updates/tests/run/by_number.rs"]
mod by_number;

use by_number::{Luck, caught, play};
use control::updates::{FIRST_PAUSE, LONGEST_PAUSE, LONGEST_WHILE_PEOPLE_WAIT};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::RangeInclusive;
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::formats::release::{AppSource, ImageRef, Migration};
use yours_core::ids::{DiskId, Epoch, Hash, MachineId, NetworkId, PointId};
use yours_core::machine::{MachineRecord, MachineState, Purpose};
use yours_core::operation::{NoHook, Runner};
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::{Fleet, MadeFor, Retire, WorldCopy};
use yours_core::ports::ledger::{Ledger, OperationLog};
use yours_core::ports::live::{DataError, Gate, LiveStore, ReleaseState, Saved};
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Room, Seen, Size, Tag, Which,
};
use yours_core::ports::router::PageGate;
use yours_core::serves::{Serves, World};
use yours_core::text::Text;
use yours_core::version::{UpdateRecord, UpdateState};
use yours_fleet::machines::{MachineFleet, Outside, Settings};
use yours_fleet::recover::Recovery;
use yours_testkit::build::{
    Visitor, main_app, operation, person, release, school_time, step, update, version,
};
use yours_testkit::connections::FakeConnections;
use yours_testkit::gate::FakeGate;
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::ledger::{FakeLedger, LedgerCall, LedgerFault};
use yours_testkit::live::{DatabasePoint, FakeLive, LiveCall, LiveFault};
use yours_testkit::platform::{FakePlatform, PlatformCall, PlatformFault, Server};
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::FakeOpenYeses;
use yours_updates::copy::{LiveMachine, MachineParts, PauseLimit};
use yours_updates::pause::OnePause;
use yours_updates::plan::{Versions, new_update};
use yours_updates::switch::{self, Ended, Order, Switcher};

/// More would only take longer: 1 to 3,000 were in order when this was written. Number 701 was red before a way back
/// could take the room of a wish's test.
const USUAL: RangeInclusive<usize> = 1..=700;
/// The program starts so often at most, and only the first few of them can end by themselves.
const STARTS: usize = 14;
const ENDS: usize = 4;
const A_SECOND: Duration = Duration::from_secs(1);

/// What is there twice is hit twice as often.
const PLATFORM_CALLS: [PlatformCall; 20] = [
    PlatformCall::Fork,
    PlatformCall::Fork,
    PlatformCall::Arrived,
    PlatformCall::RemoveMachine,
    PlatformCall::RemoveMachine,
    PlatformCall::CreateNetwork,
    PlatformCall::RemoveNetwork,
    PlatformCall::CopyBootDisk,
    PlatformCall::RemoveDisk,
    PlatformCall::ListMachines,
    PlatformCall::ListDisks,
    PlatformCall::ListNetworks,
    PlatformCall::Capture,
    PlatformCall::PointReady,
    PlatformCall::Pause,
    PlatformCall::Resume,
    PlatformCall::RemovePoint,
    PlatformCall::ListPoints,
    PlatformCall::Phase,
    PlatformCall::Room,
];

fn up_to(luck: &Luck, milliseconds: usize) -> Duration {
    Duration::from_millis(u64::try_from(luck.below(milliseconds + 1)).unwrap())
}

/// virtax with the rows of the live database in its machines. Each call takes a moment, so that others come in between.
struct Virtax {
    inner: Arc<FakePlatform>,
    live: Arc<FakeLive>,
    /// What the live database had when each point was ready.
    rows: Mutex<BTreeMap<PointId, DatabasePoint>>,
    luck: Arc<Luck>,
}

impl Virtax {
    async fn a_moment(&self) {
        let longest = self.luck.one_of(&[0, 0, 5, 60, 900]);
        sleep(up_to(&self.luck, longest)).await;
    }
}

macro_rules! takes_a_moment {
    ($port:ident { $($name:ident($($arg:ident: $type:ty),*) -> $ok:ty;)* } $($more:tt)*) => {
        impl $port for Virtax {
            $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, PlatformError> {
                Box::pin(async move {
                    self.a_moment().await;
                    let answer = $port::$name(&*self.inner, $($arg),*).await;
                    self.a_moment().await;
                    answer
                })
            })*
            $($more)*
        }
    };
}

takes_a_moment!(Machines {
    create(image: &'a ImageRef, size: Size, network: &'a NetworkId, tag: &'a Tag) -> MachineId;
    phase(machine: &'a MachineId) -> Phase;
    arrived(machine: &'a MachineId) -> ();
    sleep(machine: &'a MachineId) -> ();
    wake(machine: &'a MachineId) -> ();
    pause(machine: &'a MachineId) -> ();
    resume(machine: &'a MachineId) -> ();
    remove(machine: &'a MachineId) -> ();
    list(which: &'a Which) -> Vec<Seen<MachineId>>;
}
    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(async move {
            self.a_moment().await;
            let started = self.inner.start_from(point, boot, network, tag).await;
            if let Ok(machine) = &started {
                let rows = self.rows.lock().unwrap().get(point).cloned();
                if let Some(rows) = rows {
                    self.live.leave_in(machine.clone(), rows);
                }
            }
            self.a_moment().await;
            started
        })
    }
);
takes_a_moment!(Points {
    capture(machine: &'a MachineId, tag: &'a Tag) -> PointId;
    copy_boot_disk(point: &'a PointId, tag: &'a Tag) -> DiskId;
    remove(point: &'a PointId) -> ();
    list(which: &'a Which) -> Vec<Seen<PointId>>;
}
    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            self.a_moment().await;
            self.inner.ready(point).await?;
            // Saves are held, so nothing has changed since the point was taken.
            if let Ok(rows) = self.live.point(&World::Live) {
                self.rows.lock().unwrap().entry(point.clone()).or_insert(rows);
            }
            Ok(())
        })
    }
);
takes_a_moment!(Networks {
    create(tag: &'a Tag) -> NetworkId;
    remove(network: &'a NetworkId) -> ();
    list(which: &'a Which) -> Vec<Seen<NetworkId>>;
});
takes_a_moment!(Disks {
    create(bytes: u64, tag: &'a Tag) -> DiskId;
    remove(disk: &'a DiskId) -> ();
    list(which: &'a Which) -> Vec<Seen<DiskId>>;
});
takes_a_moment!(Capacity {
    room() -> Room;
});

/// As in the `live` profile.
struct EightSeconds;

impl PauseLimit for EightSeconds {
    fn over(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(sleep(Duration::from_secs(8)))
    }
}

/// What stays when the program ends.
struct Town {
    luck: Arc<Luck>,
    platform: Arc<FakePlatform>,
    virtax: Arc<Virtax>,
    ledger: Arc<FakeLedger>,
    live: Arc<FakeLive>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    /// What the test of a wish starts.
    wish: WorldCopy,
    answered: Mutex<Vec<String>>,
    refused: Mutex<Vec<String>>,
    /// Counts the saves and the switches.
    number: AtomicUsize,
    /// Since the evening began, while a program ran.
    seconds: AtomicUsize,
    troubles_left: AtomicUsize,
    /// For so many seconds nobody can open a page now, and each time before.
    held: Mutex<(u64, Vec<u64>)>,
    /// What happened, for whoever reads about a mistake.
    notes: Mutex<Vec<String>>,
}

/// One run of the program.
struct Program {
    fleet: MachineFleet,
    recovery: Recovery,
    database: Arc<LiveMachine>,
    connections: Arc<FakeConnections>,
    switcher: Switcher,
    gate: FakeGate,
}

fn tag(id: &str) -> Tag {
    let operation = operation(id);
    Tag { operation, step: 0 }
}

fn image(name: &str, letter: &str) -> ImageRef {
    ImageRef::new(format!("{name}@sha256:{}", letter.repeat(64))).unwrap()
}

fn migrations() -> Vec<Migration> {
    let sha256 = Hash::of(b"an invented change");
    let change =
        serde_json::json!({ "id": "invented", "path": "migrations/001.sql", "sha256": sha256 });
    vec![serde_json::from_value(change).unwrap()]
}

async fn start(platform: &FakePlatform, image: &ImageRef, size: Size, id: &str) -> MachineRecord {
    let tag = tag(id);
    let network = Networks::create(platform, &tag).await.unwrap();
    let id = Machines::create(platform, image, size, &network, &tag);
    let id = id.await.unwrap();
    platform.arrived(&id).await.unwrap();
    MachineRecord {
        disk: platform.disk(&id).unwrap(),
        id,
        world: World::Live,
        purpose: Purpose::Database,
        state: MachineState::Running,
        operation: tag.operation,
        network,
        last_used: school_time(),
        sleeps: 0,
    }
}

/// Its machine is gone, so it takes no room.
async fn clean_point(platform: &FakePlatform, image: &ImageRef, size: Size, id: &str) -> PointId {
    let made_from = start(platform, image, size, id).await;
    let point = platform.capture(&made_from.id, &tag(id)).await.unwrap();
    platform.ready(&point).await.unwrap();
    let removed = Machines::remove(platform, &made_from.id).await;
    removed.unwrap();
    let removed = Disks::remove(platform, &made_from.disk).await;
    removed.unwrap();
    let removed = Networks::remove(platform, &made_from.network).await;
    removed.unwrap();
    point
}

impl Town {
    /// Release 1 is live and used, and an update to release 2 is ready to switch. Nobody has a wish.
    async fn new(number: usize) -> Self {
        let luck = Arc::new(Luck::new(number));
        // The system and the live one with both apps take 1536. A test world takes 768, and in the last two it fits only
        // where the live database was.
        let mib = luck.one_of(&[8192, 2816, 2304, 2048, 1920]);
        let platform = Arc::new(FakePlatform::default());
        let live = Arc::new(FakeLive::new(School::invented(), release("release-1")));
        let ledger = Arc::new(FakeLedger::default());
        let virtax = Arc::new(Virtax {
            inner: platform.clone(),
            live: live.clone(),
            rows: Mutex::default(),
            luck: luck.clone(),
        });
        let settings = Settings::default();
        let postgres = image("postgres", "c");
        platform.add_image(&postgres, Arc::new(PlainApp), Inside::default());
        let school = clean_point(&platform, &postgres, settings.database, "the-school").await;
        let mut town = Self {
            wish: WorldCopy {
                made_for: MadeFor::Check(version("steps")),
                app: school.clone(),
                serves: Serves::Shared {
                    version: version("steps"),
                },
                database: school.clone(),
                beside: None,
            },
            clock: Arc::new(FakeClock::new(school_time())),
            ids: Arc::default(),
            answered: Mutex::default(),
            refused: Mutex::default(),
            number: AtomicUsize::new(0),
            seconds: AtomicUsize::new(0),
            troubles_left: AtomicUsize::new(luck.below(5)),
            held: Mutex::default(),
            notes: Mutex::new(vec![format!("{mib} MiB")]),
            luck,
            platform,
            virtax,
            ledger,
            live,
        };
        let old = start(&town.platform, &postgres, settings.database, "the-first").await;
        town.ledger.save_machine(&old).await.unwrap();
        town.is_ready_to_switch(&postgres).await;
        town.platform.set_server(Server {
            total_bytes: u64::try_from(mib).unwrap() << 20,
            ..Server::default()
        });
        town
    }

    /// Both releases have a base, the main app of the first one runs, and the update waits for its switch.
    async fn is_ready_to_switch(&mut self, postgres: &ImageRef) {
        let (town, settings) = (self, Settings::default());
        let program = town.starts();
        for (id, letter) in [("release-1", "a"), ("release-2", "b")] {
            // Each release has a school of its own.
            let its = format!("the-school-of-{id}");
            let school = clean_point(&town.platform, postgres, settings.database, &its).await;
            let reference = image("class-app", letter);
            town.platform
                .add_image(&reference, Arc::new(PlainApp), Inside::default());
            let app = AppSource::Image { reference };
            let base = program.fleet.build_base(&release(id), &app, &school).await;
            let base = base.unwrap();
            if id == "release-1" {
                town.wish.app = base;
            }
        }
        let first = program
            .fleet
            .lease(&World::Live, &main_app("release-1"))
            .await;
        first.unwrap().finish();
        let ready = UpdateRecord {
            state: UpdateState::Ready,
            ..new_update(
                update("update-1"),
                release("release-1"),
                release("release-2"),
            )
        };
        town.ledger.save_update(&ready).await.unwrap();
    }

    fn notes(&self, what: String) {
        self.notes.lock().unwrap().push(what);
    }

    /// Its gate for pages is closed.
    fn starts(&self) -> Program {
        let virtax = self.virtax.clone();
        let connections = FakeConnections::new(self.platform.clone(), self.live.clone());
        let connections = Arc::new(connections);
        let database = Arc::new(LiveMachine::new(MachineParts {
            ledger: self.ledger.clone(),
            machines: virtax.clone(),
            points: virtax.clone(),
            networks: virtax.clone(),
            disks: virtax.clone(),
            connections: connections.clone(),
            clock: self.clock.clone(),
        }));
        let outside = Outside {
            machines: virtax.clone(),
            points: virtax.clone(),
            networks: virtax.clone(),
            disks: virtax.clone(),
            capacity: virtax.clone(),
            dialer: self.platform.clone(),
            workspace: self.platform.clone(),
            ledger: self.ledger.clone(),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            hook: Arc::new(NoHook),
        };
        let fleet = MachineFleet::new(outside, Settings::default());
        let gate = FakeGate::default();
        yours_testkit::run(gate.close());
        let yeses = FakeOpenYeses::new(self.live.clone(), self.ledger.clone());
        let switcher = Switcher::new(switch::Parts {
            runner: Arc::new(Runner::new(self.ledger.clone(), Arc::new(NoHook))),
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: self.live.clone(),
            pages: Arc::new(gate.clone()),
            points: virtax,
            database: database.clone(),
            fleet: Arc::new(fleet.clone()),
            yeses: Arc::new(yeses),
            limit: Arc::new(EightSeconds),
            one_pause: OnePause::default(),
        });
        Program {
            recovery: Recovery::new(fleet.clone(), database.clone()),
            fleet,
            database,
            connections,
            switcher,
            gate,
        }
    }

    /// As `connect_live` in the `live` profile.
    async fn connects(&self, program: &Program) -> bool {
        let Ok(machine) = program.database.machine().await else {
            return false;
        };
        let connections = &program.connections;
        program.database.go_on().await.is_ok()
            && connections.connect(&World::Live, &machine).await.is_ok()
    }

    /// As `Updates::keeps_people_waiting`. If the ledger gives no answer, it counts as a yes.
    async fn people_wait(&self) -> bool {
        let open = self.ledger.open_operations().await;
        open.map_or(true, |open| open.iter().any(|one| one.kind == switch::KIND))
    }

    /// Until the switch is over for good. After each trouble comes a pause, as in `control` (`Pauses`): it grows, but while
    /// people wait it begins anew and stays short.
    async fn switches(&self, program: &Program) {
        let (mut next, mut people_waited) = (FIRST_PAUSE, false);
        loop {
            let recovered = program.switcher.recover().await;
            if let Ok(
                None | Some(Ended::NewRelease | Ended::OldRelease { .. } | Ended::PutOff { .. }),
            ) = &recovered
            {
                let record = self.ledger.update(&update("update-1")).await;
                match record.map(|record| record.unwrap().state) {
                    Ok(UpdateState::Done | UpdateState::Stopped) => return,
                    Ok(UpdateState::Ready) => {
                        sleep(up_to(&self.luck, 20_000)).await;
                        let number = self.number.fetch_add(1, Ordering::SeqCst);
                        let order = Order {
                            update: update("update-1"),
                            operation: operation(&format!("switch-{number}")),
                            versions: Versions::new([].into()).unwrap(),
                            migrations: migrations(),
                        };
                        let ended = program.switcher.switch(&order).await;
                        self.notes(format!("{ended:?}").chars().take(150).collect());
                        if let Ok(Ended::NewRelease | Ended::OldRelease { .. }) = ended {
                            return;
                        }
                    }
                    Ok(_) | Err(_) => {}
                }
            } else {
                let what: String = format!("{recovered:?}").chars().take(150).collect();
                self.notes(format!("the repair: {what}"));
            }
            let people_wait = self.people_wait().await;
            if people_wait && !people_waited {
                next = FIRST_PAUSE;
            }
            people_waited = people_wait;
            let longest = if people_wait {
                LONGEST_WHILE_PEOPLE_WAIT
            } else {
                LONGEST_PAUSE
            };
            let pause = next.min(longest);
            next = (pause * 2).min(longest);
            sleep(pause).await;
        }
    }

    async fn tidies(&self, program: &Program) {
        loop {
            sleep(up_to(&self.luck, 60_000)).await;
            program.recovery.pass().await;
        }
    }

    async fn tests_a_wish(&self, program: &Program) {
        loop {
            sleep(up_to(&self.luck, 60_000)).await;
            if program.fleet.copy_world(&self.wish).await.is_ok() {
                self.notes("a wish is tested".to_owned());
                sleep(up_to(&self.luck, 120_000)).await;
            }
            let worlds = Retire::Worlds(self.wish.made_for.clone());
            while program.fleet.retire(&worlds).await.is_err() {
                sleep(5 * A_SECOND).await;
            }
        }
    }

    async fn opens_pages(&self, program: &Program) {
        loop {
            let page = program.gate.page().await;
            if let Ok(live) = self.live.live(&World::Live).await {
                let app = main_app(live.release.as_str());
                let lease = program.fleet.lease(&World::Live, &app).await;
                sleep(A_SECOND / 5).await;
                if let Ok(lease) = lease {
                    lease.finish();
                }
            }
            drop(page);
            sleep(up_to(&self.luck, 8_000)).await;
        }
    }

    async fn saves(&self, program: &Program) {
        loop {
            sleep(up_to(&self.luck, 2_000)).await;
            let save = program.gate.save().await;
            let number = self.number.fetch_add(1, Ordering::SeqCst);
            let text = format!("save {number}");
            if let Ok(rows) = self.live.point(&World::Live) {
                // Nobody may send too much in one hour, so each save has a day of its own.
                let day = school_time().plus(100_000 * u64::try_from(number).unwrap());
                let mut who = Visitor::new("teacher-1").sends(&text).at(day);
                who.release = rows.release().clone();
                if *rows.release() == release("release-2") {
                    who.epoch = Epoch::FIRST.next().unwrap();
                }
                let write = Write::CreateMessage(NewMessage {
                    to: person("pupil-1"),
                    about_pupil: person("pupil-1"),
                    text: Text::new(text.clone()).unwrap(),
                });
                sleep(up_to(&self.luck, 300)).await;
                let arrived = who.arrive();
                let saved = self.live.save(&arrived, step(1), &write, who.now);
                match saved.await {
                    Ok(Saved::Now(_)) => self.answered.lock().unwrap().push(text),
                    Err(DataError::GateClosed | DataError::Refused(_)) => {
                        self.refused.lock().unwrap().push(text);
                    }
                    // Nobody knows.
                    Ok(Saved::Before(_)) | Err(_) => {}
                }
            }
            drop(save);
        }
    }

    fn has_a_trouble(&self) {
        let luck = &self.luck;
        let what = match luck.below(10) {
            0..=2 => {
                let call = luck.one_of(&[
                    LiveCall::Migrate,
                    LiveCall::Switch,
                    LiveCall::CloseGate,
                    LiveCall::OpenGate,
                    LiveCall::Live,
                    LiveCall::Everyone,
                ]);
                let fault = luck.one_of(&[
                    LiveFault::Fails,
                    LiveFault::Lost,
                    LiveFault::LostButDone,
                    LiveFault::Late,
                ]);
                self.live.faults.next(call, fault);
                format!("{call:?} {fault:?}")
            }
            3 => {
                let call = luck.one_of(&[
                    LedgerCall::Read,
                    LedgerCall::Save,
                    LedgerCall::ReadOperation,
                    LedgerCall::SaveOperation,
                ]);
                let fault = luck.one_of(&[LedgerFault::Fails, LedgerFault::FailsButDone]);
                self.ledger.faults.next(call, fault);
                format!("{call:?} {fault:?}")
            }
            _ => {
                let call = luck.one_of(&PLATFORM_CALLS);
                let fault = luck.one_of(&[
                    PlatformFault::Refused,
                    PlatformFault::NotNow,
                    PlatformFault::Lost,
                    PlatformFault::LostButDone,
                    PlatformFault::LostButDone,
                ]);
                self.platform.faults.next(call, fault);
                format!("{call:?} {fault:?}")
            }
        };
        self.notes(format!("trouble: {what}"));
    }

    async fn has_troubles(&self) {
        while self.troubles_left.load(Ordering::SeqCst) > 0 {
            sleep(up_to(&self.luck, 12_000)).await;
            self.troubles_left.fetch_sub(1, Ordering::SeqCst);
            self.has_a_trouble();
        }
        std::future::pending().await
    }

    /// The clock moves with the time here.
    async fn time_passes(&self, program: &Program) {
        loop {
            sleep(A_SECOND).await;
            self.clock.pass(1);
            let seconds = self.seconds.fetch_add(1, Ordering::SeqCst);
            assert!(seconds < 14_400, "the update is not over after four hours");
            let mut held = self.held.lock().unwrap();
            let (now, all) = &mut *held;
            if program.gate.is_closed() {
                *now += 1;
                assert!(*now < 3_600, "nobody gets in for an hour");
            } else if *now > 0 {
                all.push(std::mem::take(now));
            }
        }
    }

    /// From its start to its end. `true`: the switch is over, and all is in order.
    async fn lives(&self, ends_after: Option<Duration>) -> bool {
        let program = self.starts();
        let ends = async {
            match ends_after {
                Some(time) => sleep(time).await,
                None => std::future::pending().await,
            }
        };
        let works = async {
            // `start` waits for one recovery. Without the live database, the fleet tidies, and all of it comes once more.
            // If that is not enough, it gives up, and is started again.
            let connected = self.connects(&program).await;
            let _ = program.switcher.recover().await;
            if !connected && !self.connects(&program).await {
                let _ = program.fleet.tidy().await;
                let _ = program.switcher.recover().await;
                if !self.connects(&program).await {
                    sleep(5 * A_SECOND).await;
                    return false;
                }
            }
            // `biased`: otherwise tokio takes them in a random order, and one number is another evening each time.
            tokio::select! {
                biased;
                () = self.switches(&program) => {}
                () = self.tidies(&program) => {}
                () = self.tests_a_wish(&program) => {}
                () = self.opens_pages(&program) => {}
                () = self.saves(&program) => {}
                () = self.has_troubles() => {}
            }
            self.is_in_order(&program).await;
            true
        };
        tokio::select! {
            biased;
            is_over = works => is_over,
            () = ends => {
                self.notes("the program ends".to_owned());
                false
            }
            () = self.time_passes(&program) => false,
        }
    }

    async fn is_in_order(&self, program: &Program) {
        self.live.faults.forget();
        self.ledger.faults.forget();
        self.platform.faults.forget();
        let worlds = Retire::Worlds(self.wish.made_for.clone());
        for _ in 0..3 {
            sleep(60 * A_SECOND).await;
            let _ = program.fleet.retire(&worlds).await;
            program.recovery.pass().await;
        }
        let pass = program.recovery.pass().await;
        assert_eq!(pass.not_done, [], "a pass without trouble");
        assert!(!program.gate.is_closed(), "pages wait");
        assert_eq!(self.live.gate(&World::Live).await, Ok(Gate::Open));
        let now = program.database.machine().await.unwrap();
        assert_eq!(self.platform.phase(&now).await, Ok(Phase::Running));
        assert_eq!(self.platform.stands_still(&now), Ok(false));
        assert_eq!(program.connections.to(&World::Live), Some(now));
        self.nothing_is_left().await;
        let rows = self.live.point(&World::Live).unwrap();
        let times = |text: &str| {
            let all = rows.school().messages.iter();
            all.filter(|one| one.text.as_str() == text).count()
        };
        for text in self.answered.lock().unwrap().iter() {
            assert_eq!(times(text), 1, "{text} was answered");
        }
        for text in self.refused.lock().unwrap().iter() {
            assert_eq!(times(text), 0, "{text} was refused");
        }
    }

    /// Each machine, disk and network of ours has a row that names it, and the other way round.
    async fn nothing_is_left(&self) {
        let rows = self.ledger.machines().await.unwrap().into_iter();
        let rows: Vec<_> = rows.filter(|row| row.state != MachineState::Gone).collect();
        let databases = rows
            .iter()
            .filter(|row| row.world == World::Live && row.purpose == Purpose::Database);
        assert_eq!(databases.count(), 1, "one live database: {rows:?}");
        let known: BTreeSet<String> = rows
            .iter()
            .flat_map(|row| {
                [
                    row.id.to_string(),
                    row.disk.to_string(),
                    row.network.to_string(),
                ]
            })
            .collect();
        let (platform, all) = (&*self.platform, &Which::AllOurs);
        let machines = Machines::list(platform, all).await.unwrap().into_iter();
        let disks = Disks::list(platform, all).await.unwrap().into_iter();
        let networks = Networks::list(platform, all).await.unwrap().into_iter();
        let there: BTreeSet<String> = machines
            .map(|one| one.id.to_string())
            .chain(disks.map(|one| one.id.to_string()))
            .chain(networks.map(|one| one.id.to_string()))
            .collect();
        let left: Vec<_> = there.difference(&known).collect();
        assert!(left.is_empty(), "nobody removes {left:?}");
        let lost: Vec<_> = known.difference(&there).collect();
        assert!(lost.is_empty(), "a row names what is gone: {lost:?}");
    }
}

/// Each program has a runtime of its own, so nothing of it goes on after its end.
fn runtime() -> tokio::runtime::Runtime {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    builder.enable_time().start_paused(true).build().unwrap()
}

/// The longest time that nobody got in, and what happened. `Err`: why it is not in order, and what happened.
fn evening(number: usize) -> Result<(u64, String), String> {
    let town = caught(|| runtime().block_on(Town::new(number)))?;
    let played = caught(|| {
        for start in 0..STARTS {
            let ends = (start < ENDS && town.luck.below(2) == 0)
                .then(|| up_to(&town.luck, if start == 0 { 60_000 } else { 20_000 }));
            if runtime().block_on(town.lives(ends)) {
                return;
            }
        }
        panic!("the update never ends");
    });
    let notes = town
        .notes
        .into_inner()
        .unwrap_or_else(|error| error.into_inner());
    let notes = notes.join(" | ");
    match played {
        Ok(()) => {
            let (now, before) = town.held.into_inner().unwrap();
            Ok((before.into_iter().max().unwrap_or(0).max(now), notes))
        }
        Err(why) => Err(format!("{why}\n{notes}")),
    }
}

#[test]
fn a_switch_beside_everything_else_leaves_all_in_order() {
    let all = play(USUAL, "-p control --test way_back_beside", evening);
    let over = |limit: u64| all.values().filter(|(longest, _)| *longest > limit).count();
    eprintln!(
        "{} evenings. Nobody got in for over 30 s in {}, over 60 s in {}, over 120 s in {}, over 300 s in {}",
        all.len(),
        over(30),
        over(60),
        over(120),
        over(300)
    );
    let mut longest: Vec<_> = all
        .iter()
        .map(|(number, (time, notes))| (time, number, notes))
        .collect();
    longest.sort();
    for (time, number, notes) in longest.iter().rev().take(6) {
        eprintln!("closed for {time} s, number {number}: {notes}");
    }
}
