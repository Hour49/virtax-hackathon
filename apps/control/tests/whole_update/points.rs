//! What a point of a database is worth here: it has to be of one moment, whoever saves meanwhile.

use crate::docker::{Container, Docker, run};
use crate::setting;
use crate::virtax::ANSWERS;
use std::time::Duration;
use tokio::time::sleep;

const SAVES: &str = "DO $$ BEGIN FOR number IN 1..100000000 LOOP
    INSERT INTO one VALUES (number); INSERT INTO two VALUES (number); COMMIT; END LOOP; END $$";
/// The longest time between two saves, in milliseconds.
const LONGEST_WAIT: &str = "SELECT floor(extract(epoch FROM max(wait)) * 1000)::bigint
    FROM (SELECT at - lag(at) OVER (ORDER BY number) AS wait FROM one) AS waits";

/// Inside the container, by the socket of the server.
fn psql(name: &str, sql: &str) -> Result<String, String> {
    let said = run(&["exec", name, "psql", "-U", "postgres", "-qAtc", sql])?;
    Ok(String::from_utf8(said).unwrap().trim().to_owned())
}

async fn asks(database: &Container, sql: &'static str) -> Result<String, String> {
    let name = database.name.clone();
    let said = tokio::task::spawn_blocking(move || psql(&name, sql));
    said.await.unwrap()
}

/// How many rows are in the first table, if both have the same ones without a gap.
async fn saved(database: &Container) -> u64 {
    let sql = "SELECT (SELECT count(*) FROM one), (SELECT count(*) FROM two),
        (SELECT coalesce(max(number), 0) FROM one), (SELECT coalesce(max(number), 0) FROM two)";
    let said = asks(database, sql).await.unwrap();
    let all: Vec<u64> = said.split('|').map(|one| one.parse().unwrap()).collect();
    assert!(all.iter().all(|one| *one == all[0]), "{said}");
    all[0]
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the images of whole-update.sh"]
async fn a_point_is_of_one_moment_and_whoever_saves_goes_on() {
    let name = setting("VX_UPDATE_RUN");
    let docker = Docker::new(name.clone(), setting("VX_UPDATE_GATEWAY"));
    let live = docker.create(&format!("{name}:postgres")).await;
    let live = docker.start(live, &ANSWERS).await;
    let tables = "CREATE TABLE one (number int, at timestamptz DEFAULT clock_timestamp());
        CREATE TABLE two (number int)";
    asks(&live, tables).await.unwrap();
    // Not a task: tokio would wait for its end, so a failure below would show only when the script's time is over.
    let saves = std::thread::spawn({
        let name = live.name.clone();
        move || psql(&name, SAVES)
    });
    let more_than = async |least: u64| {
        while saved(&live).await <= least {
            sleep(Duration::from_millis(50)).await;
        }
    };
    more_than(100).await;

    let before = saved(&live).await;
    let disk = docker.disk_of(&live).await;
    let after = saved(&live).await;
    more_than(after).await;
    // Postgres would repair a copy that was made while somebody saves, so the rows alone don't show that nobody could.
    let waited = asks(&live, LONGEST_WAIT).await.unwrap().parse();
    let copied = docker.stood_still()[0].copy.as_millis();
    let waited: u128 = waited.unwrap();
    assert!(
        waited >= copied,
        "saves waited {waited} ms, the copy took {copied} ms"
    );

    let copy = docker.create(&format!("{name}:postgres-empty")).await;
    docker.gets_disk(&copy, disk).await;
    let copy = docker.start(copy, &ANSWERS).await;
    let there = saved(&copy).await;
    assert!(
        (before..=after).contains(&there),
        "{before} {there} {after}"
    );
    docker.remove(&copy).await;
    docker.remove(&live).await;
    assert!(saves.join().unwrap().is_err(), "it saved until the end");
}
