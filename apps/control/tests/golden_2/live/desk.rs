//! People use the app while an update goes on in the background, as `control` will do it. The script says
//! what the owner does, one line at a time, and gets one line as the answer.

use crate::stage::{NobodySaidYes, Stage};
use crate::stand_ins::{Recorded, SchoolOfNext, Told};
use crate::steps::{Steps, Written};
use crate::wishes;
use control::shell::data::DataEndpoint;
use control::shell::serve::{Entrance, Shell};
use control::shell::settings::{Real, Settings};
use control::shell::site::Public;
use control::updates::{Connected, OwnersUpdate, Standing};
use control::wiring::releases::ReleaseFolder;
use control::wiring::system::{SystemClock, SystemIds};
use control::wiring::{Mounted, mount, visitors};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader, stdin};
use tokio::net::TcpListener;
use yours_checks::run::Runner as CheckRunner;
use yours_core::ids::ReleaseId;
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::LiveStore;
use yours_core::ports::router::PageGate;
use yours_core::ports::system::Ids;
use yours_core::ports::updates::Releases;
use yours_core::ports::versions::Observations;
use yours_core::serves::World;
use yours_testkit::build::person;
use yours_updates::copy::{SchoolMachine, SchoolParts};
use yours_updates::old_version::{self, Mixed};
use yours_updates::records::Records;
use yours_updates::run::{OwnerSays, Parts, Updates};
use yours_updates::switch::{self, Switcher};

pub struct Places<'a> {
    /// `evidence/first-test-2/run`.
    pub wishes: &'a Path,
    /// What `releases/make --to` made.
    pub releases: &'a Path,
    /// Where the script and the stand-in of the comparison meet.
    pub work: &'a Path,
}

struct Desk {
    stage: Arc<Stage>,
    update: Arc<OwnersUpdate>,
}

fn key() -> [u8; 32] {
    let mut key = [0; 32];
    key[..16].copy_from_slice(&SystemIds.random());
    key[16..].copy_from_slice(&SystemIds.random());
    key
}

/// The run of an update as in `control::wiring::live`, with the three stand-ins.
fn updates(
    stage: &Stage,
    places: &Places<'_>,
    releases: Arc<dyn Releases>,
    gate: Arc<dyn PageGate>,
    seen: Arc<dyn Observations>,
) -> Updates {
    let live = &stage.live;
    let copier = Arc::new(stage.copier(stage.virtax.clone(), gate.clone()));
    let switcher = Switcher::new(switch::Parts {
        runner: stage.runner.clone(),
        ledger: live.ledger.clone(),
        live: live.store.clone(),
        release: live.store.clone(),
        pages: gate,
        points: stage.virtax.clone(),
        database: stage.database.clone(),
        fleet: live.fleet.clone(),
        yeses: Arc::new(NobodySaidYes),
        one_pause: stage.one_pause.clone(),
    });
    let steps = Steps::new(&places.work.join("steps"));
    let checks = Arc::new(Written {
        checks: Arc::new(CheckRunner::new(seen.clone()).unwrap()),
        steps: steps.clone(),
    });
    let mixed = Mixed::new(old_version::Parts {
        ledger: live.ledger.clone(),
        live: live.store.clone(),
        release: live.store.clone(),
        fleet: live.fleet.clone(),
        releases: releases.clone(),
        checks: checks.clone(),
        observations: seen.clone(),
        copier: copier.clone(),
        clock: Arc::new(SystemClock),
        ids: Arc::new(SystemIds),
    });
    Updates::new(Parts {
        ledger: live.ledger.clone(),
        live: live.store.clone(),
        release: live.store.clone(),
        fleet: live.fleet.clone(),
        releases,
        build: Arc::new(Recorded {
            fleet: live.fleet.clone(),
            wishes: places.wishes.to_owned(),
            steps: steps.clone(),
        }),
        checks,
        four_way: Arc::new(Told {
            observations: seen.clone(),
            work: places.work.to_owned(),
            steps,
        }),
        records: Arc::new(Records {
            live: live.store.clone(),
            observations: seen,
            clock: Arc::new(SystemClock),
        }),
        old_with_new: Arc::new(mixed),
        copier,
        switcher: Arc::new(switcher),
        clock: Arc::new(SystemClock),
        ids: Arc::new(SystemIds),
        // As in `control`.
        known_pages: BTreeSet::new(),
    })
}

pub async fn serve(settings: &Settings, real: &Real, places: &Places<'_>) {
    let mut stage = Stage::open(real).await;
    let releases: Arc<dyn Releases> = Arc::new(ReleaseFolder::new(places.releases.to_owned()));
    stage.schools = Arc::new(SchoolMachine::new(SchoolParts {
        machines: stage.virtax.clone(),
        networks: stage.virtax.clone(),
        disks: stage.virtax.clone(),
        filler: Arc::new(SchoolOfNext {
            databases: stage.databases.clone(),
            releases: releases.clone(),
        }),
        image: real.database_image.clone(),
        size: stage.live.fleet.settings().database,
    }));
    let stage = Arc::new(stage);
    let public = TcpListener::bind(settings.public_address).await.unwrap();
    let data = TcpListener::bind(settings.data_address).await.unwrap();
    let router = visitors(settings, settings.public_address.port());
    let Mounted {
        access,
        sites,
        gate,
        mut work,
        observations,
    } = mount(stage.live.ports(), router, key()).await;
    let updates = Arc::new(updates(&stage, places, releases, gate, observations));
    // It opens the gate of the router.
    updates.recover().await.unwrap();
    let run = Connected {
        updates,
        ledger: stage.live.ledger.clone(),
    };
    let update = Arc::new(OwnersUpdate::new(Arc::new(run), Arc::new(SystemClock)));
    work.push(update.clone());
    let shell = Shell::start(
        Entrance {
            door: Box::new(public),
            site: Arc::new(Public::new(&settings.host, sites)),
        },
        Entrance {
            door: Box::new(data),
            site: Arc::new(DataEndpoint::new(real.doorman_key.clone(), access)),
        },
        work,
        settings.limits,
    );
    let desk = Desk { stage, update };
    println!("ready");
    let mut lines = BufReader::new(stdin()).lines();
    while let Some(line) = lines.next_line().await.unwrap() {
        let words: Vec<_> = line.split(' ').collect();
        println!("{}", desk.does(&words, places).await);
    }
    shell.stop().await;
}

impl Desk {
    async fn does(&self, words: &[&str], places: &Places<'_>) -> String {
        match *words {
            ["wishes"] => {
                wishes::put_in(&self.stage, places.wishes).await;
                "three people have a version".to_owned()
            }
            ["begin", release] => {
                let release = ReleaseId::new(release).unwrap();
                format!("{:?}", self.update.begin(&release).await)
            }
            ["stands"] => self.stands().await,
            // The only question that is open.
            ["says", answer] => {
                let Standing::WaitsForOwner { questions } = self.update.standing() else {
                    return "nobody asks".to_owned();
                };
                let [question] = &questions[..] else {
                    return format!("{} questions", questions.len());
                };
                let says = OwnerSays {
                    version: question.version.clone(),
                    build: question.build.clone(),
                    by: person("teacher-1"),
                    is_fine: answer == "yes",
                };
                format!("{:?}", self.update.owner_says(&says).await)
            }
            ["uses", name] => self.uses(name).await,
            ["found"] => self.found().await,
            _ => panic!("not {words:?}"),
        }
    }

    async fn stands(&self) -> String {
        let standing = match self.update.standing() {
            Standing::Nothing => "nothing".to_owned(),
            Standing::Works => "works".to_owned(),
            Standing::WaitsForOwner { questions } => {
                let about: Vec<_> = questions.iter().map(|one| one.version.as_str()).collect();
                format!("asks-the-owner {}", about.join(" "))
            }
            Standing::TriesAgain { why, .. } => format!("tries-again {why}"),
            Standing::Over { how, .. } => format!("over {how:?}"),
        };
        let updates = self.stage.live.ledger.updates().await.unwrap();
        let state = updates.last().map(|one| format!("{:?}", one.state));
        let state = state.unwrap_or_default();
        // One line for the script.
        format!("{state} {standing}").replace('\n', " ")
    }

    /// Which version somebody uses: `main`, one of ours, or `new-` and the one that it was made from.
    async fn uses(&self, name: &str) -> String {
        let live = &self.stage.live;
        let access = live.store.access(&World::Live, &person(name)).await;
        let version = access.unwrap().unwrap().version().to_string();
        for update in live.ledger.updates().await.unwrap() {
            for (old, tested) in &update.versions {
                let made = tested.tries.as_ref().and_then(|tries| match &tries.last {
                    yours_core::version::Try::Built(new) => Some(new.version.to_string()),
                    yours_core::version::Try::Running | yours_core::version::Try::NotUsable => None,
                });
                if made.as_ref() == Some(&version) {
                    return format!("new-{old}");
                }
            }
        }
        version
    }

    /// Everything that the ledger knows about the last update, as JSON.
    async fn found(&self) -> String {
        let updates = self.stage.live.ledger.updates().await.unwrap();
        serde_json::to_string(&updates.last()).unwrap()
    }
}
