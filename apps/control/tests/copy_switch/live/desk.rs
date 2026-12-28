//! People use the app while an update works on the live system. The script says what comes next, one
//! line at a time, and gets one line as the answer.

use crate::stage::{Changes, INVENTED, Limit, NobodySaidYes, Slow, Stage, base};
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Real, Settings};
use control::shell::site::Public;
use control::wiring::system::{SystemClock, SystemIds};
use control::wiring::{Mounted, mount, visitors};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, BufReader, stdin};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use yours_access::{Access, ActivePage};
use yours_core::formats::class_app_v1::Read;
use yours_core::formats::pass::{Pass, PassFor};
use yours_core::formats::release::{AssetPath, Migration, MigrationId};
use yours_core::ids::{ActionId, Hash, MachineId, OperationId, ReleaseId, RequestId, UpdateId};
use yours_core::operation::When;
use yours_core::ports::connections::Connections;
use yours_core::ports::fleet::TestWorld;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{LiveStore, ReleaseState};
use yours_core::ports::platform::Machines;
use yours_core::ports::router::PageGate;
use yours_core::ports::system::{Clock, Ids};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, Serves, World};
use yours_core::version::UpdateState;
use yours_testkit::build::{Visitor, person};
use yours_updates::copy::Copier;
use yours_updates::plan::{Versions, new_update};
use yours_updates::switch::{self, Order, Switcher};

/// The tables of release 1. Making them a second time fails.
const SCHEMA: &str = include_str!("../../../../../crates/adapters/postgres/src/v1/schema.sql");

struct Desk {
    stage: Stage,
    copier: Copier,
    access: Arc<Access>,
    gate: Arc<dyn PageGate>,
    worlds: BTreeMap<String, TestWorld>,
    reading: Option<JoinHandle<String>>,
}

fn key() -> [u8; 32] {
    let mut key = [0; 32];
    key[..16].copy_from_slice(&SystemIds.random());
    key[16..].copy_from_slice(&SystemIds.random());
    key
}

pub async fn serve(settings: &Settings, real: &Real, saves: &str) {
    let stage = Stage::open(real).await;
    *stage.stops.saves.lock().unwrap() = Some(saves.to_owned());
    let public = TcpListener::bind(settings.public_address).await.unwrap();
    let data = TcpListener::bind(settings.data_address).await.unwrap();
    let router = visitors(settings, settings.public_address.port());
    let Mounted {
        access,
        sites,
        gate,
        work,
        ..
    } = mount(
        stage
            .live
            .ports(Arc::new(yours_testkit::updates::FakeReleases::default())),
        router,
        vec![],
        key(),
    )
    .await
    .unwrap();
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(DataEndpoint::new(
                real.doorman_key.clone(),
                access.clone(),
                None,
            )),
        },
        work,
        settings.limits,
    );
    gate.open();
    let mut desk = Desk {
        copier: stage.copier(stage.virtax.clone(), gate.clone()),
        stage,
        access,
        gate,
        worlds: BTreeMap::new(),
        reading: None,
    };
    println!("ready");
    let mut lines = BufReader::new(stdin()).lines();
    while let Some(line) = lines.next_line().await.unwrap() {
        let words: Vec<_> = line.split(' ').collect();
        let start = Instant::now();
        let said = desk.does(&words).await;
        println!("{} ms {}", start.elapsed().as_millis(), said);
    }
    shell.stop().await;
}

impl Desk {
    async fn does(&mut self, words: &[&str]) -> String {
        match *words {
            ["take", update, operation] => self.takes(&self.copier, update, operation).await,
            ["take-slowly", update, operation] => {
                let slow = Arc::new(Slow(self.stage.virtax.clone()));
                let slow = self.stage.copier(slow, self.gate.clone());
                self.takes(&slow, update, operation).await
            }
            ["world", update] => self.starts_a_world(update).await,
            ["gate", world] => self.opens_and_closes(world).await,
            ["pass", place, machine, file] => self.writes_a_pass(place, machine, file).await,
            ["read", world] => self.reads(world).await,
            ["lose", world] => self.loses(world).await,
            ["connect", machine] => self.connects(machine).await,
            ["clear", update] => format!("{:?}", self.copier.clear(&id(update)).await),
            ["switch", update, operation, to, change, stop] => {
                self.switches(update, operation, to, change, stop).await
            }
            _ => panic!("not {words:?}"),
        }
    }

    async fn takes(&self, copier: &Copier, update: &str, operation: &str) -> String {
        let operation = OperationId::new(operation).unwrap();
        let taken = copier.take(&id(update), &operation).await;
        format!("{taken:?}")
    }

    async fn starts_a_world(&mut self, update: &str) -> String {
        let serves = Serves::Everyone {
            release: self.stage.release().await,
        };
        let app = base(&self.stage).await;
        let world = self.copier.world(&id(update), &app, &serves).await.unwrap();
        let said = format!("{} {} {}", world.id, world.app, world.database);
        self.worlds.insert(world.id.to_string(), world);
        said
    }

    fn world(&self, world: &str) -> World {
        World::Test(self.worlds[world].id.clone())
    }

    /// A lock that an old connection of the live database still held would stop this.
    async fn opens_and_closes(&self, world: &str) -> String {
        let (store, world) = (&self.stage.live.store, self.world(world));
        let opened = store.open_gate(&world).await;
        let closed = store.close_gate(&world).await;
        let again = store.open_gate(&world).await;
        format!("{opened:?} {closed:?} {again:?}")
    }

    /// For a page of pupil-1 that is open for a minute.
    async fn writes_a_pass(&self, place: &str, machine: &str, file: &str) -> String {
        let world = match place {
            "live" => World::Live,
            test => self.world(test),
        };
        let (store, now) = (&self.stage.live.store, SystemClock.now());
        let pupil = person("pupil-1");
        let row = store.access(&world, &pupil).await.unwrap().unwrap();
        let about = PassFor {
            person: pupil,
            app_version: AppVersion::Main,
            epoch: row.epoch(),
            release: store.live(&world).await.unwrap().release,
            machine: MachineId::new(machine).unwrap(),
            action: ActionId(Hash::of(&SystemIds.random())),
            request: RequestId::new(OperationId::random(&SystemIds).as_str()).unwrap(),
        };
        let page = ActivePage {
            pass: Pass::new(about, now),
            world,
            may_write: false,
            form: None,
            fixed_time: None,
        };
        let pass: Secret<String> = self.access.open(page).unwrap();
        std::fs::write(file, pass.expose()).unwrap();
        "written".to_owned()
    }

    /// The answer, or that there is none yet: then somebody holds the table, and it goes on waiting.
    async fn reads(&mut self, world: &str) -> String {
        let (store, world) = (self.stage.live.store.clone(), self.world(world));
        let mut reading = tokio::spawn(async move {
            let now = SystemClock.now();
            let row = store.access(&world, &person("pupil-1")).await;
            let visitor = Visitor {
                epoch: row.unwrap().unwrap().epoch(),
                release: ReleaseId::new("release-1").unwrap(),
                ..Visitor::new("pupil-1").at(now).in_world(&world)
            };
            let read = Read::Messages { about_pupil: None };
            let answer = store.read(&visitor.arrive(), &read, now).await;
            answer.map_or_else(|error| format!("error: {error}"), |_| "rows".to_owned())
        });
        match timeout(Duration::from_secs(2), &mut reading).await {
            Ok(answer) => answer.unwrap(),
            Err(_) => {
                self.reading = Some(reading);
                "still waits".to_owned()
            }
        }
    }

    async fn loses(&mut self, world: &str) -> String {
        let machine = self.worlds[world].database.clone();
        Machines::remove(&*self.stage.virtax, &machine)
            .await
            .unwrap();
        let start = Instant::now();
        let ended = self.stage.live.store.disconnect(&self.world(world)).await;
        let took = start.elapsed().as_millis();
        let heard = self.reading.take().unwrap().await.unwrap();
        format!("disconnect took {took} ms: {ended:?}; the query: {heard}")
    }

    async fn connects(&self, machine: &str) -> String {
        let world = World::Test(yours_core::ids::TestWorldId::new("nobody").unwrap());
        let machine = MachineId::new(machine).unwrap();
        let connected = Connections::connect(&*self.stage.live.store, &world, &machine).await;
        format!("{connected:?}")
    }

    /// The tests of the update are over, as far as the ledger knows, and nobody has a version.
    async fn switches(
        &self,
        update: &str,
        operation: &str,
        to: &str,
        change: &str,
        stop: &str,
    ) -> String {
        let stage = &self.stage;
        let mut record = new_update(
            id(update),
            stage.release().await,
            ReleaseId::new(to).unwrap(),
        );
        record.state = UpdateState::Ready;
        stage.live.ledger.save_update(&record).await.unwrap();
        let invented = migration(INVENTED, INVENTED);
        let migrations = match change {
            "good" => vec![invented],
            // The first one works, and the second one can't.
            "bad" => vec![invented, migration("tables-again", SCHEMA)],
            "none" => vec![],
            other => panic!("not {other}"),
        };
        *stage.stops.stands.lock().unwrap() = match stop {
            "never" => None,
            "before" => Some(("switch", When::Started)),
            "after" => Some(("switch", When::Acted)),
            other => panic!("not {other}"),
        };
        let changes = Arc::new(Changes {
            store: stage.live.store.clone(),
            database: stage.database.clone(),
        });
        let switcher = Switcher::new(switch::Parts {
            runner: stage.runner.clone(),
            ledger: stage.live.ledger.clone(),
            live: stage.live.store.clone(),
            release: changes,
            pages: self.gate.clone(),
            points: stage.virtax.clone(),
            database: stage.database.clone(),
            fleet: stage.live.fleet.clone(),
            yeses: Arc::new(NobodySaidYes),
            limit: Arc::new(Limit(8)),
            one_pause: stage.one_pause.clone(),
        });
        let order = Order {
            update: id(update),
            operation: OperationId::new(operation).unwrap(),
            versions: Versions::new(BTreeMap::new()).unwrap(),
            migrations,
        };
        format!("{:?}", switcher.switch(&order).await)
    }
}

fn id(update: &str) -> UpdateId {
    UpdateId::new(update).unwrap()
}

fn migration(id: &str, sql: &str) -> Migration {
    Migration {
        id: MigrationId::new(id).unwrap(),
        path: AssetPath::new(format!("migrations/{id}.sql")).unwrap(),
        sha256: Hash::of(sql.as_bytes()),
    }
}
