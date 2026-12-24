//! Filling the database in a new machine. As in tests.rs, the ignored ones need the container of
//! tests/run-postgres.sh.

use super::school::{RELEASE, Seed, fill_machine};
use super::tests::{MESSAGES, connect, count, database, machine};
use super::*;
use std::io;
use std::pin::Pin;
use std::process::Command;
use std::sync::Once;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio_postgres::Client;
use yours_core::formats::release::{Migration, MigrationId};
use yours_core::ids::ReleaseId;
use yours_testkit::build::{contract_2, release};

const LIMIT: Duration = Duration::from_secs(60);
const STARTING: &str = "known-to-everybody";
const OURS: &str = "hunter2-the-real-one";
static NEXT: AtomicUsize = AtomicUsize::new(0);
/// Everybody else gets in without a password.
static RULE: Once = Once::new();

/// Nothing listens in the machine yet. It shows at the first read only.
struct NobodyThere;

impl AsyncRead for NobodyThere {
    fn poll_read(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        _: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::ErrorKind::ConnectionRefused.into()))
    }
}

impl AsyncWrite for NobodyThere {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Poll::Ready(Ok(bytes.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// One machine with an empty database, and a user of its own who has the starting password.
struct Machine {
    port: u16,
    name: String,
    /// So many tries find nobody there.
    starts_after: usize,
    tries: AtomicUsize,
}

impl Tunnels for Machine {
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            if self.tries.fetch_add(1, Ordering::SeqCst) < self.starts_after {
                return Ok(Box::new(NobodyThere) as Box<dyn Tunnel>);
            }
            let stream = tokio::net::TcpStream::connect(("127.0.0.1", self.port)).await;
            Ok(Box::new(stream.unwrap()) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, _: &MachineId) -> Result<Login, StoreError> {
        Ok(Login {
            user: self.name.clone(),
            password: Secret::new(OURS.to_owned()),
            database: self.name.clone(),
        })
    }
}

fn docker(arguments: &[&str]) -> String {
    let done = Command::new("docker").args(arguments).output().unwrap();
    assert!(done.status.success(), "{done:?}");
    let (mut text, log) = (done.stdout, done.stderr);
    text.extend(log);
    String::from_utf8_lossy(&text).into_owned()
}

fn container() -> String {
    std::env::var("VX_PG_CONTAINER").unwrap()
}

impl Machine {
    fn dead() -> Arc<Self> {
        Arc::new(Self {
            port: 1,
            name: "app".to_owned(),
            starts_after: usize::MAX,
            tries: AtomicUsize::new(0),
        })
    }

    /// The server asks this user for the password, and writes down everything they say. Also gives
    /// the superuser's connection to the database.
    async fn new(starts_after: usize) -> (Arc<Self>, Client) {
        let settings = database().await;
        let sql = connect(&settings).await;
        let of = |name: &str| {
            let mut parts = settings.split(' ');
            let its = parts.find_map(|part| part.strip_prefix(name));
            its.unwrap().to_owned()
        };
        let number = NEXT.fetch_add(1, Ordering::SeqCst);
        let name = format!("vx_machine_{}_{number}", std::process::id());
        RULE.call_once(|| {
            let rule = "1i host all /^vx_machine_ all scram-sha-256";
            let file = "/var/lib/postgresql/data/pg_hba.conf";
            docker(&["exec", &container(), "sed", "-i", rule, file]);
        });
        let database = of("dbname=");
        let user = format!(
            "CREATE ROLE {name} LOGIN PASSWORD '{STARTING}';
             ALTER ROLE {name} SET log_statement = 'all';
             ALTER ROLE {name} SET log_min_duration_statement = 0;
             GRANT ALL ON SCHEMA public TO {name};
             SELECT pg_reload_conf()"
        );
        sql.batch_execute(&user).await.unwrap();
        // The user and the database have one name, so that the login is short.
        let port = of("port=").parse().unwrap();
        let admin = connect(&settings.replace(&database, "postgres")).await;
        drop(sql);
        let there = format!("SELECT count(*) FROM pg_stat_activity WHERE datname = '{database}'");
        while count(&admin, &there).await > 0 {}
        let rename = format!("ALTER DATABASE {database} RENAME TO {name}");
        admin.batch_execute(&rename).await.unwrap();
        let sql = connect(&settings.replace(&database, &name)).await;
        let machine = Self {
            port,
            name,
            starts_after,
            tries: AtomicUsize::new(0),
        };
        // Until the server has read the rule.
        while machine.lets_in("a-wrong-one").await {}
        (Arc::new(machine), sql)
    }

    async fn fill(self: &Arc<Self>, limit: Duration) -> Result<(), StoreError> {
        self.fill_for(RELEASE, limit).await
    }

    async fn fill_for(self: &Arc<Self>, name: &str, limit: Duration) -> Result<(), StoreError> {
        let starting = Secret::new(STARTING.to_owned());
        let release = ReleaseId::new(name).unwrap();
        fill_machine(
            self.clone(),
            &machine("machine-1"),
            &release,
            Seed::Test,
            &starting,
            limit,
        )
        .await
    }

    async fn lets_in(&self, password: &str) -> bool {
        let settings = format!(
            "host=127.0.0.1 port={} user={name} dbname={name} password={password}",
            self.port,
            name = self.name
        );
        let connected = tokio_postgres::connect(&settings, tokio_postgres::NoTls).await;
        match connected {
            Ok(_) => true,
            Err(error) => {
                assert_eq!(error.code().unwrap().code(), "28P01", "{error}");
                false
            }
        }
    }
}

fn why(filled: Result<(), StoreError>) -> String {
    match filled {
        Err(StoreError::Failed { why }) => why,
        other => panic!("{other:?}"),
    }
}

/// Its tables would be the wrong ones.
#[tokio::test]
async fn a_release_whose_tables_we_do_not_have_is_refused_before_anything_is_opened() {
    let dead = Machine::dead();
    let (tunnels, starting) = (dead.clone(), Secret::new(STARTING.to_owned()));
    let third = release("release-3");
    let first = machine("machine-1");
    let filled = fill_machine(tunnels, &first, &third, Seed::Test, &starting, LIMIT).await;
    let why = why(filled);
    assert!(why.contains("release-3"), "{why}");
    assert_eq!(dead.tries.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn a_database_that_never_answers_is_given_up_when_the_time_is_over() {
    let start = tokio::time::Instant::now();
    let dead = Machine::dead();
    why(dead.fill(LIMIT).await);
    assert!(
        dead.tries.load(Ordering::SeqCst) > 10,
        "it asked too rarely"
    );
    let waited = start.elapsed();
    assert!(waited >= LIMIT && waited < LIMIT * 2, "{waited:?}");
}

/// The server listens already, and refuses everybody until it has started.
struct StillStarting(AtomicUsize);

impl Tunnels for StillStarting {
    fn open<'a>(&'a self, _: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            self.0.fetch_add(1, Ordering::SeqCst);
            let (ours, mut server) = tokio::io::duplex(1024);
            let fields = b"SFATAL\0VFATAL\0C57P03\0Mthe database system is starting up\0\0";
            let length = u32::try_from(fields.len() + 4).unwrap().to_be_bytes();
            let answer = [b"E", length.as_slice(), fields].concat();
            tokio::spawn(async move {
                server.read_u8().await.unwrap();
                server.write_all(&answer).await.unwrap();
                // It hears the rest too, so that our side gets the answer and not a closed line.
                while server.read_u8().await.is_ok() {}
            });
            Ok(Box::new(ours) as Box<dyn Tunnel>)
        })
    }

    fn login(&self, machine: &MachineId) -> Result<Login, StoreError> {
        Machine::dead().login(machine)
    }
}

#[tokio::test(start_paused = true)]
async fn a_server_that_says_it_is_starting_is_asked_again() {
    let new = Arc::new(StillStarting(AtomicUsize::new(0)));
    let starting = Secret::new(STARTING.to_owned());
    let first = machine("machine-1");
    let filled = fill_machine(
        new.clone(),
        &first,
        &release(RELEASE),
        Seed::Test,
        &starting,
        LIMIT,
    )
    .await;
    let why = why(filled);
    assert!(why.contains("57P03"), "{why}");
    assert!(new.0.load(Ordering::SeqCst) > 10, "it asked too rarely");
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_new_machine_gets_the_school_and_our_password_as_soon_as_it_answers() {
    let (new, sql) = Machine::new(3).await;
    assert!(new.lets_in(STARTING).await);
    assert_eq!(new.fill(LIMIT).await, Ok(()));
    assert_eq!(new.tries.load(Ordering::SeqCst), 4);

    // What everybody can know is worth nothing now.
    assert!(new.lets_in(OURS).await);
    assert!(!new.lets_in(STARTING).await);
    assert!(count(&sql, MESSAGES).await > 0);
    let ours = "SELECT count(*) FROM pg_stat_activity
        WHERE datname = current_database() AND application_name = 'data-service'";
    while count(&sql, ours).await > 0 {}

    let store = Postgres::on_machines(new.clone());
    let first = machine("machine-1");
    drop(sql);
    let mut connected = Connections::connect(&store, &World::Live, &first).await;
    // Until the server has seen that the superuser is gone, whom we may not end.
    while matches!(&connected, Err(StoreError::Failed { why }) if why.contains("42501")) {
        connected = Connections::connect(&store, &World::Live, &first).await;
    }
    assert_eq!(connected, Ok(()));
    let live = store.live(&World::Live).await.unwrap();
    assert_eq!(live.release.as_str(), RELEASE);

    let log = docker(&["logs", &container()]);
    assert!(log.contains("yours.password"), "the server logs nothing");
    assert!(!log.contains(OURS), "our password is in the server's log");
}

#[tokio::test]
#[ignore = "needs real Postgres"]
async fn without_the_school_there_is_no_new_password_and_the_other_way_round() {
    // Somebody's table is there.
    let (machine, sql) = Machine::new(0).await;
    let somebody = "CREATE TABLE shop (id text)";
    sql.batch_execute(somebody).await.unwrap();
    let why_not = why(machine.fill(LIMIT).await);
    assert!(why_not.contains("not empty"), "{why_not}");
    assert!(machine.lets_in(STARTING).await && !machine.lets_in(OURS).await);

    // The password can't be set, because that needs this language.
    let (machine, sql) = Machine::new(0).await;
    let without = "REVOKE USAGE ON LANGUAGE plpgsql FROM PUBLIC";
    sql.batch_execute(without).await.unwrap();
    let why_not = why(machine.fill(LIMIT).await);
    assert!(why_not.starts_with("the password"), "{why_not}");
    assert!(machine.lets_in(STARTING).await);
    let tables = "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'";
    assert_eq!(count(&sql, tables).await, 0);
}

/// It was filled before, or it is not one of our images. Waiting would change nothing.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_refused_password_ends_the_waiting_at_once() {
    let (machine, _sql) = Machine::new(1).await;
    machine.fill(LIMIT).await.unwrap();
    let before = machine.tries.load(Ordering::SeqCst);
    let why = why(machine.fill(LIMIT).await);
    assert!(why.contains("28P01"), "{why}");
    assert_eq!(machine.tries.load(Ordering::SeqCst), before + 1);
}

/// The whole database as text: what `pg_dump` writes, without the names of the user and the database.
fn dump(machine: &Machine) -> String {
    let name = &machine.name;
    let all = [
        "exec",
        &container(),
        "pg_dump",
        "-U",
        "postgres",
        "--inserts",
        name,
    ];
    let dump = docker(&all);
    // A newer pg_dump writes a random key around the dump.
    let lines = dump.lines().filter(|line| !line.starts_with('\\'));
    lines.collect::<Vec<_>>().join("\n").replace(name, "it")
}

/// A live database of release 1, brought to release 2 by its real change.
async fn updated() -> Arc<Machine> {
    let (machine_1, sql) = Machine::new(0).await;
    machine_1.fill(LIMIT).await.unwrap();
    let store = Postgres::on_machines(machine_1.clone());
    let first = machine("machine-1");
    drop(sql);
    // Until the server has seen that the superuser is gone.
    while Connections::connect(&store, &World::Live, &first)
        .await
        .is_err()
    {}
    store.close_gate(&World::Live).await.unwrap();
    let change = Migration {
        id: MigrationId::new(crate::v2::CHANGE_ID).unwrap(),
        ..contract_2()
    };
    store.migrate(&World::Live, &[change]).await.unwrap();
    store.open_gate(&World::Live).await.unwrap();
    store.disconnect(&World::Live).await.unwrap();
    machine_1
}

/// The tests of a wish on release 2 run in this school, and the update moves the live data there. So a
/// difference between the two would be a test on something that nobody has.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn the_school_of_release_2_is_what_its_change_makes_of_the_first_one() {
    let (new, sql) = Machine::new(0).await;
    assert_eq!(new.fill_for("release-2", LIMIT).await, Ok(()));
    assert!(new.lets_in(OURS).await && !new.lets_in(STARTING).await);
    let live = "SELECT count(*) FROM release WHERE release = 'release-2' AND last_switch IS NULL";
    assert_eq!(count(&sql, live).await, 1);

    let old = updated().await;
    let (made, updated) = (dump(&new), dump(&old));
    for part in [
        "teacher_only_is_from_the_pupil",
        "due_at",
        "May I draw the birds",
        "setval",
    ] {
        assert!(made.contains(part), "no {part} in the dump");
    }
    // The switch writes this row, and no change does.
    let release = |name| format!("INSERT INTO public.release VALUES (true, '{name}', NULL);");
    let updated = updated.replace(&release("release-1"), &release("release-2"));
    assert!(updated.contains(&release("release-2")), "{updated}");
    for (made, updated) in made.lines().zip(updated.lines()) {
        assert_eq!(made, updated);
    }
    assert_eq!(made.lines().count(), updated.lines().count());
}

/// The last step fails: the password can't be set without this language. Then nothing is there, also not the
/// change.
#[tokio::test]
#[ignore = "needs real Postgres"]
async fn a_school_of_release_2_that_fails_in_the_end_leaves_nothing() {
    let (machine, sql) = Machine::new(0).await;
    let without = "REVOKE USAGE ON LANGUAGE plpgsql FROM PUBLIC";
    sql.batch_execute(without).await.unwrap();
    let why_not = why(machine.fill_for("release-2", LIMIT).await);
    assert!(why_not.starts_with("the password"), "{why_not}");
    assert!(machine.lets_in(STARTING).await && !machine.lets_in(OURS).await);
    let tables = "SELECT count(*) FROM pg_tables WHERE schemaname = 'public'";
    assert_eq!(count(&sql, tables).await, 0);
}
