//! The data of an app package on a real Postgres: the suite of its port, a comparison with the fake, and what only two
//! connections at the same moment can show (spec 10). `run-app-postgres.sh` starts a server and runs it. The address of
//! a server where we may make databases is in `VX_PG_ADMIN`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use serde_json::json;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio_postgres::{Client, NoTls};
use yours_adapter_postgres::app::{AppSeed, fill};
use yours_adapter_postgres::v1::Postgres;
use yours_core::access::Refusal;
use yours_core::ids::TestWorldId;
use yours_core::ports::app_store::AppStore;
use yours_core::ports::live::{DataError, Gate, ReleaseState, Saved};
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_testkit::build::{Visitor, release, school_time, step};
use yours_testkit::live::FakeLive;
use yours_testkit::suite::app::{Setup, change, compare};
use yours_testkit::{club, suite};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn admin() -> String {
    std::env::var("VX_PG_ADMIN")
        .expect("run bash crates/adapters/postgres/tests/run-app-postgres.sh")
}

async fn connect(address: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(address, NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

fn seed() -> AppSeed {
    AppSeed {
        contract: Arc::new(club::contract()),
        data: Arc::new(club::data()),
    }
}

struct Case {
    store: Arc<Postgres>,
    test_world: World,
    /// Of the live database.
    address: String,
}

impl Case {
    async fn new() -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let test_world = World::Test(TestWorldId::new("test-1").unwrap());
        let mut databases = Vec::new();
        for (world, kind) in [(World::Live, "live"), (test_world.clone(), "test")] {
            let name = format!("app_{}_{number}_{kind}", std::process::id());
            let sql = format!("CREATE DATABASE {name}");
            connect(&admin()).await.batch_execute(&sql).await.unwrap();
            let address = format!("{} dbname={name}", admin());
            fill(
                &Secret::new(address.clone()),
                &seed(),
                &release("release-1"),
            )
            .await
            .unwrap();
            databases.push((world, address));
        }
        let address = databases[0].1.clone();
        let databases = databases.into_iter();
        let databases = databases.map(|(world, address)| (world, Secret::new(address)));
        let store = Postgres::connect(databases.collect()).await.unwrap();
        Self {
            store: Arc::new(store.with_app(Arc::new(club::contract()))),
            test_world,
            address,
        }
    }

    fn setup(&self) -> Setup {
        Setup {
            app: self.store.clone(),
            live: self.store.clone(),
            state: self.store.clone(),
            names: self.store.clone(),
            test_world: self.test_world.clone(),
        }
    }

    /// Somebody else's transaction that holds the place of the save that runs.
    async fn another_save(&self) -> Client {
        let client = connect(&self.address).await;
        let sql = "BEGIN; SELECT pg_advisory_xact_lock(hashtext('app'), hashtext('saves'))";
        client.batch_execute(sql).await.unwrap();
        client
    }

    /// Returns when so many of our statements wait for a lock. It asks the server, so nothing depends on how fast it is.
    async fn waiting(&self, many: i64) {
        let client = connect(&self.address).await;
        let sql = "SELECT count(*) FROM pg_stat_activity
            WHERE datname = current_database() AND wait_event_type = 'Lock'";
        loop {
            if client.query_one(sql, &[]).await.unwrap().get::<_, i64>(0) == many {
                return;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    async fn save(&self, who: &str, form: &str, to: &str) -> Result<Saved, DataError> {
        let from = Visitor::new(who).sends(form).arrive();
        let write = change(
            "games.state",
            json!({ "id": 3, "from": "planned", "state": to }),
        );
        self.store
            .save_app(&from, step(1), &write, school_time())
            .await
    }

    async fn count(&self, sql: &str) -> i64 {
        let client = connect(&self.address).await;
        client.query_one(sql, &[]).await.unwrap().get(0)
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_passes_the_suite() {
    suite::app::run(async || Case::new().await.setup()).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_and_the_fake_give_the_same_answers() {
    for seed in [1, 2, 3] {
        let case = Case::new().await;
        let fake = FakeLive::default();
        let contract = Arc::new(club::contract());
        fake.add_app(World::Live, contract, &club::data(), release("release-1"));
        let compared = compare(seed, 1500, &fake, &*case.store).await;
        println!("seed {seed}: {compared:?}");
        assert!(compared.answered > 300 && compared.refused > 100 && compared.changed > 5);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_role_that_is_taken_away_while_the_save_waits_counts() {
    let case = Arc::new(Case::new().await);
    let other = case.another_save().await;
    let its = case.clone();
    let save = tokio::spawn(async move { its.save("bo", "a form", "played").await });
    case.waiting(1).await;
    let sql = r#"UPDATE app."memberships" SET role = 'fan' WHERE who = 'bo'; COMMIT"#;
    other.batch_execute(sql).await.unwrap();
    assert_eq!(
        save.await.unwrap(),
        Err(DataError::Refused(Refusal::AppRule))
    );
    assert_eq!(case.count(r#"SELECT count(*) FROM app."log""#).await, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_equal_saves_at_once_count_once_and_two_different_ones_do_not_overwrite() {
    let case = Arc::new(Case::new().await);
    let other = case.another_save().await;
    let saves = [("same", "played"), ("same", "played"), ("another", "lost")];
    let saves = saves.map(|(form, to)| {
        let its = case.clone();
        tokio::spawn(async move { its.save("bo", form, to).await })
    });
    case.waiting(3).await;
    other.batch_execute("COMMIT").await.unwrap();
    let [first, second, third] = saves;
    let same = [first.await.unwrap(), second.await.unwrap()];
    let another = third.await.unwrap();
    let now = |saved: &Result<Saved, DataError>| matches!(saved, Ok(Saved::Now(_)));
    // Whoever comes first wins, and the others learn it.
    if now(&another) {
        assert_eq!(same, [Err(DataError::Changed), Err(DataError::Changed)]);
    } else {
        assert_eq!(another, Err(DataError::Changed));
        assert_eq!(same.iter().filter(|one| now(one)).count(), 1, "{same:?}");
        let before = same
            .iter()
            .filter(|one| matches!(one, Ok(Saved::Before(_))));
        assert_eq!(before.count(), 1, "{same:?}");
    }
    assert_eq!(case.count(r#"SELECT count(*) FROM app."log""#).await, 1);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_the_gate_waits_for_a_save_that_runs() {
    let case = Arc::new(Case::new().await);
    let other = case.another_save().await;
    let its = case.clone();
    let save = tokio::spawn(async move { its.save("bo", "a form", "played").await });
    case.waiting(1).await;
    let its = case.clone();
    let closing = tokio::spawn(async move { its.store.close_gate(&World::Live).await });
    case.waiting(2).await;
    assert!(!closing.is_finished());
    other.batch_execute("COMMIT").await.unwrap();
    assert!(matches!(save.await.unwrap(), Ok(Saved::Now(_))));
    assert_eq!(closing.await.unwrap(), Ok(()));
    assert_eq!(case.store.gate(&World::Live).await, Ok(Gate::Closed));
    assert_eq!(
        case.save("bo", "later", "lost").await,
        Err(DataError::GateClosed)
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_database_that_has_something_in_it_is_not_filled() {
    let case = Case::new().await;
    let address = Secret::new(case.address.clone());
    let again = fill(&address, &seed(), &release("release-1")).await;
    assert!(again.unwrap_err().to_string().contains("not empty"));
}
