//! Worlds that get their database while the program runs. Each "machine" is a database of its own on
//! the one server of the test. All have the same role, as a copy has the role of the live database.

use crate::support::db::{connect, seed};
use crate::support::*;
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_postgres::Client;
use tokio_postgres::types::ToSql;
use yours_adapter_postgres::v1::{Login, Postgres, Tunnel, Tunnels};
use yours_core::Answer;
use yours_core::access::Refusal;
use yours_core::formats::class_app_v1::{NewMessage, Write};
use yours_core::ids::MachineId;
use yours_core::ports::connections::Connections;
use yours_core::ports::live::{
    DataError, LiveStore, ReleaseState, Saved, StoreError, Switch, SwitchError,
};
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_core::text::Text;
use yours_testkit::build::{Visitor, operation, person, release as release_id, step};
use yours_testkit::school::School;
use yours_testkit::suite::connections::{Outside, Setup, run};

/// The names of the connections of the store, and of the ones that a point holds.
const OURS: &str = "data-service";
const OLD: &str = "from-the-point";
const LOCK: i64 = 92001;
/// Only a broken adapter comes near it.
const LONG: Duration = Duration::from_secs(30);
/// How many saves get a connection at once, as the adapter has it.
const ROOM: u16 = 16;

fn failed(why: impl std::fmt::Display) -> StoreError {
    let why = why.to_string();
    StoreError::Failed { why }
}

struct Server {
    case: Case,
    /// The name of the database in each machine.
    databases: BTreeMap<MachineId, String>,
    old: Mutex<Vec<Client>>,
    /// Looks from another database, so that nobody takes it for a connection to one of these.
    observer: Client,
}

impl Server {
    async fn start() -> (Arc<Self>, [MachineId; 3]) {
        let case = Case::new().await;
        let admin = case.config("postgres", "postgres", "observer", case.port);
        let observer = connect(&admin).await;
        let mut databases = BTreeMap::new();
        let machines = [1, 2, 3].map(|number| MachineId::new(format!("machine-{number}")).unwrap());
        for (machine, number) in machines.iter().zip(1..) {
            let name = format!("{}_{number}", case.live_db);
            let sql = format!("CREATE DATABASE {name} OWNER vx_live");
            observer.batch_execute(&sql).await.unwrap();
            databases.insert(machine.clone(), name);
        }
        let server = Self {
            case,
            databases,
            old: Mutex::default(),
            observer,
        };
        for (machine, number) in machines.iter().zip(1..) {
            let client = server.enter(machine, "seed").await;
            seed(&client).await;
            let release = format!("UPDATE release SET release = 'release-{number}'");
            client.batch_execute(&release).await.unwrap();
        }
        (Arc::new(server), machines)
    }

    /// With the role of the data service, which may end this connection at any time.
    async fn enter(&self, machine: &MachineId, name: &str) -> Client {
        connect(&self.settings(machine, name)).await
    }

    fn settings(&self, machine: &MachineId, name: &str) -> String {
        let database = &self.databases[machine];
        self.case.config(database, "vx_live", name, self.case.port)
    }

    async fn count(&self, machine: &MachineId, name: &str, waits: bool) -> usize {
        let sql = "SELECT count(*) FROM pg_stat_activity
            WHERE datname = $1 AND application_name = $2 AND (NOT $3 OR wait_event_type = 'Lock')";
        let database = &self.databases[machine];
        let params: [&(dyn ToSql + Sync); 3] = [database, &name, &waits];
        let row = self.observer.query_one(sql, &params).await.unwrap();
        let count: i64 = row.get(0);
        usize::try_from(count).unwrap()
    }

    async fn messages(&self, machine: &MachineId) -> i64 {
        let client = self.enter(machine, "reader").await;
        let sql = "SELECT count(*) FROM messages WHERE text = 'A late save'";
        client.query_one(sql, &[]).await.unwrap().get(0)
    }

    /// The store, with the live world in this machine.
    async fn store(self: &Arc<Self>, machine: &MachineId) -> Arc<Postgres> {
        let store = Arc::new(Postgres::on_machines(self.clone()));
        store.connect(&World::Live, machine).await.unwrap();
        store
    }
}

impl Tunnels for Server {
    fn open<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            // All of them are on the one server. The login says which database it is.
            if !self.databases.contains_key(machine) {
                return Err(failed("no such machine"));
            }
            let stream = TcpStream::connect(("127.0.0.1", self.case.port)).await;
            Ok(Box::new(stream.map_err(failed)?) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, machine: &MachineId) -> Result<Login, StoreError> {
        let database = self.databases.get(machine);
        Ok(Login {
            user: "vx_live".to_owned(),
            password: Secret::new("not-asked-for".to_owned()),
            database: database.ok_or_else(|| failed("no such machine"))?.clone(),
        })
    }
}

impl Outside for Server {
    fn leave_a_connection<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            // Its first statement needs these tables, so nobody may still be in them.
            let client = self.enter(machine, OLD).await;
            let begun = "BEGIN; UPDATE release SET release = 'half-done';
                LOCK TABLE gate, release, access IN ACCESS EXCLUSIVE MODE";
            let begins = timeout(LONG, client.batch_execute(begun)).await;
            begins.map_err(failed)?.map_err(failed)?;
            self.old.lock().await.push(client);
            Ok(())
        })
    }

    fn old_ones<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, usize, StoreError> {
        Box::pin(async move { Ok(self.count(machine, OLD, false).await) })
    }

    /// The server needs a moment to see that a connection was closed.
    fn none_of_ours<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), StoreError> {
        Box::pin(async move {
            let gone = async { while self.count(machine, OURS, false).await > 0 {} };
            timeout(LONG, gone).await.map_err(failed)
        })
    }
}

#[tokio::test]
async fn the_port_suite() {
    run(async || {
        let (server, machines) = Server::start().await;
        let store = Arc::new(Postgres::on_machines(server.clone()));
        Setup {
            connections: store.clone(),
            store: store.clone(),
            state: store,
            outside: server,
            machines,
            empty: MachineId::new("no-such-machine").unwrap(),
        }
    })
    .await;
}

type Saving = Pin<Box<dyn Future<Output = Result<Saved, DataError>> + Send>>;

fn save(store: &Arc<Postgres>, number: u16) -> Saving {
    let store = store.clone();
    Box::pin(async move {
        let who = Visitor::new("pupil-1");
        let write = Write::CreateMessage(NewMessage {
            to: person("teacher-1"),
            about_pupil: person("pupil-1"),
            text: Text::new("A late save").unwrap(),
        });
        store
            .save(&who.arrive(), step(number), &write, who.now)
            .await
    })
}

/// Saves that hold every connection, stopped inside the first machine's database, and one that has
/// to wait for its turn.
async fn a_full_house(
    server: &Server,
    machine: &MachineId,
    store: &Arc<Postgres>,
) -> (
    Client,
    Vec<JoinHandle<Result<Saved, DataError>>>,
    Pin<Box<dyn Future<Output = Result<Saved, DataError>> + Send>>,
) {
    let blocker = server.enter(machine, "holder").await;
    pause_in(&blocker, "messages", LOCK, false).await;
    hold(&blocker, LOCK).await;
    let running = (1..=ROOM).map(|number| tokio::spawn(save(store, number)));
    let running = running.collect();
    let all_wait = async { while server.count(machine, OURS, true).await < ROOM.into() {} };
    timeout(LONG, all_wait).await.expect("the saves must begin");
    let mut last = save(store, ROOM + 1);
    let mut context = Context::from_waker(Waker::noop());
    assert!(last.as_mut().poll(&mut context).is_pending());
    (blocker, running, last)
}

async fn a_move_cuts_off_what_runs(to_another: bool) {
    let (server, [first, second, _]) = Server::start().await;
    let store = server.store(&first).await;
    let (blocker, running, last) = a_full_house(&server, &first, &store).await;

    if to_another {
        store.connect(&World::Live, &second).await.unwrap();
    } else {
        store.disconnect(&World::Live).await.unwrap();
    }
    for save in running {
        let answer = timeout(LONG, save).await.expect("it must end").unwrap();
        let is_clear = matches!(answer, Err(DataError::Store(StoreError::Failed { .. })));
        assert!(is_clear, "{answer:?}");
    }
    let last = timeout(LONG, last).await.expect("it must end");
    match last {
        Err(DataError::Store(StoreError::Failed { .. })) => {}
        // It got its turn after the move, and there another release is live.
        Err(DataError::Refused(Refusal::OldRelease)) if to_another => {}
        other => panic!("{other:?}"),
    }
    // Nobody waited for the earlier machine, which still works on them. Otherwise its own time limit
    // would have ended them.
    assert!(server.count(&first, OURS, true).await > 0);

    // Even now that nothing stops them any more.
    release(&blocker, LOCK).await;
    server.none_of_ours(&first).await.unwrap();
    assert_eq!(server.messages(&first).await, 0);
}

#[tokio::test]
async fn a_move_cuts_off_the_running_saves_and_nothing_of_them_is_saved() {
    a_move_cuts_off_what_runs(true).await;
}

#[tokio::test]
async fn a_world_that_loses_its_database_cuts_off_the_running_saves_too() {
    a_move_cuts_off_what_runs(false).await;
}

/// The switch of a release stops inside its commit, because that is where the test can hold it.
#[tokio::test]
async fn a_commit_that_is_on_its_way_during_a_move_has_an_uncertain_answer() {
    let (server, [first, second, _]) = Server::start().await;
    let store = server.store(&first).await;
    store.close_gate(&World::Live).await.unwrap();
    let blocker = server.enter(&first, "holder").await;
    pause_in(&blocker, "release", LOCK, true).await;
    hold(&blocker, LOCK).await;
    let switching = {
        let store = store.clone();
        let people = School::invented().people.into_iter();
        let switch = Switch {
            operation: operation("the-switch"),
            from: release_id("release-1"),
            to: release_id("release-9"),
            people: people.map(|one| (one.id, AppVersion::Main)).collect(),
        };
        tokio::spawn(async move { store.switch(&World::Live, &switch).await })
    };
    let commits = async { while server.count(&first, OURS, true).await == 0 {} };
    timeout(LONG, commits).await.expect("the commit must begin");

    store.connect(&World::Live, &second).await.unwrap();
    let answer = timeout(LONG, switching).await.expect("it must end");
    let answer = answer.unwrap();
    let is_uncertain = matches!(answer, Err(SwitchError::Store(StoreError::Unknown { .. })));
    assert!(is_uncertain, "{answer:?}");
    assert!(server.count(&first, OURS, true).await > 0, "it waited");

    // It happens after all, in the machine that no world has any more.
    release(&blocker, LOCK).await;
    server.none_of_ours(&first).await.unwrap();
    let there = "SELECT release FROM release";
    let there: String = blocker.query_one(there, &[]).await.unwrap().get(0);
    assert_eq!(there, "release-9");
    let live = store.live(&World::Live).await.unwrap();
    assert_eq!(live.release, release_id("release-2"));
}
