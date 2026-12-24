use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_postgres::{Client, NoTls};
use yours_adapter_postgres::v1::Postgres;
use yours_core::ids::TestWorldId;
use yours_core::ports::live::Switch;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};
use yours_testkit::build::{operation, release};
use yours_testkit::school::School;
use yours_testkit::suite;

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub struct Case {
    pub port: u16,
    pub live_db: String,
    pub test_db: String,
    pub world: World,
}

pub async fn connect(config: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(config, NoTls)
        .await
        .expect("test SQL connection must work");
    // EOF is expected when a test deliberately crashes the server or cuts a socket.
    tokio::spawn(async move {
        let _ = connection.await;
    });
    client
}

fn settings() -> u16 {
    let container = std::env::var("VX_PG_CONTAINER").expect(
        "real Postgres is required: run bash crates/adapters/postgres/tests/run-postgres.sh",
    );
    assert!(
        container.starts_with("vx-pg-"),
        "only a runner-owned container is allowed"
    );
    let label = Command::new("docker")
        .args([
            "inspect",
            "--format",
            "{{index .Config.Labels \"vx-test\"}}",
            &container,
        ])
        .output()
        .expect("Docker is required; tests never silently skip");
    assert!(label.status.success(), "cannot inspect the test container");
    assert_eq!(
        String::from_utf8_lossy(&label.stdout).trim(),
        "data-tests-1"
    );
    std::env::var("VX_PG_PORT")
        .expect("runner must publish a loopback port")
        .parse()
        .expect("runner port must be a u16")
}

impl Case {
    pub async fn new() -> Self {
        let serial = NEXT.fetch_add(1, Ordering::SeqCst);
        let prefix = format!("vx_{}_{}", std::process::id(), serial);
        let case = Self {
            port: settings(),
            live_db: format!("{prefix}_live"),
            test_db: format!("{prefix}_test"),
            world: World::Test(TestWorldId::new("test-1").unwrap()),
        };
        let admin = connect(&case.config("postgres", "postgres", "bootstrap", case.port)).await;
        for (database, role) in [(&case.live_db, "vx_live"), (&case.test_db, "vx_test")] {
            admin
                .batch_execute(&format!("CREATE DATABASE {database} OWNER {role};"))
                .await
                .expect("create fresh database");
            admin.batch_execute(&format!(
                "REVOKE ALL ON DATABASE {database} FROM PUBLIC; GRANT CONNECT ON DATABASE {database} TO {role};"
            )).await.unwrap();
            let client = connect(&case.config(database, role, "seed", case.port)).await;
            seed(&client).await;
        }
        case
    }

    pub fn config(&self, database: &str, role: &str, name: &str, port: u16) -> String {
        format!(
            "host=127.0.0.1 port={port} user={role} dbname={database} sslmode=disable application_name={name}"
        )
    }

    pub async fn raw(&self, name: &str) -> Client {
        connect(&self.config(&self.live_db, "postgres", name, self.port)).await
    }

    pub async fn test_raw(&self, name: &str) -> Client {
        connect(&self.config(&self.test_db, "postgres", name, self.port)).await
    }

    pub async fn adapter(&self, name: &str) -> Arc<Postgres> {
        self.adapter_at(name, self.port).await
    }

    pub async fn adapter_at(&self, name: &str, live_port: u16) -> Arc<Postgres> {
        let databases = vec![
            (
                World::Live,
                Secret::new(self.config(&self.live_db, "vx_live", name, live_port)),
            ),
            (
                self.world.clone(),
                Secret::new(self.config(&self.test_db, "vx_test", name, self.port)),
            ),
        ];
        Arc::new(
            Postgres::connect(databases)
                .await
                .expect("Postgres v1 adapter must be built"),
        )
    }

    pub async fn suite(&self) -> suite::live::Setup {
        let adapter = self.adapter("suite").await;
        let (id, name) = suite::live::ONLY_IN_THE_TEST_WORLD;
        let newcomer = "INSERT INTO people VALUES ($1, $2, 'pupil', 'zoe@example.test')";
        let sql = self.test_raw("newcomer").await;
        sql.execute(newcomer, &[&id, &name]).await.unwrap();
        suite::live::Setup {
            store: adapter.clone(),
            state: adapter.clone(),
            names: adapter,
            test_world: self.world.clone(),
        }
    }

    pub fn plan(&self) -> Switch {
        Switch {
            operation: operation("the-switch"),
            from: release("release-1"),
            to: release("release-2"),
            people: School::invented()
                .people
                .into_iter()
                .map(|p| (p.id, AppVersion::Main))
                .collect(),
        }
    }
}

pub async fn seed(client: &Client) {
    client
        .batch_execute(include_str!("../fixture.sql"))
        .await
        .expect("fixture schema must be valid");
    let school = serde_json::to_value(School::invented()).unwrap();
    client.batch_execute("BEGIN").await.unwrap();
    for table in [
        "people",
        "classes",
        "parents",
        "assignments",
        "submissions",
        "messages",
        "extras",
    ] {
        let sql = format!(
            "INSERT INTO {table} SELECT * FROM jsonb_populate_recordset(NULL::{table}, $1)"
        );
        client
            .execute(&sql, &[&school[table]])
            .await
            .expect("fixture seed must fit the schema");
    }
    for table in ["assignments", "submissions", "messages"] {
        client.query_one(&format!(
            "SELECT setval(pg_get_serial_sequence('{table}', 'id'), (SELECT max(id) FROM {table}))"
        ), &[]).await.unwrap();
    }
    client.batch_execute("INSERT INTO access (person, version, epoch, last_epoch) SELECT id, 'main', 1, 1 FROM people; COMMIT")
        .await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM access", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        10
    );
}

pub fn crash_postgres() {
    let _ = settings();
    let container = std::env::var("VX_PG_CONTAINER").unwrap();
    for args in [
        vec!["-m", "immediate", "-w", "stop"],
        vec!["-l", "/tmp/vx-postgres.log", "-w", "start"],
    ] {
        let status = Command::new("docker")
            .args([
                "exec",
                "--user",
                "postgres",
                &container,
                "pg_ctl",
                "-D",
                "/var/lib/postgresql/data",
            ])
            .args(args)
            .status()
            .expect("run immediate PostgreSQL crash/restart");
        assert!(status.success(), "PostgreSQL crash/restart failed");
    }
}
