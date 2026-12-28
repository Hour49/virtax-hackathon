//! The `offline` profile: every port is a fake. An update from `offline-1` to `offline-2` goes all the way.

use super::live::{FOR_A_COPY, FOR_A_SWITCH, Limit};
use super::package::{AppPackage, Hosted, check_runner};
use super::{Mounted, Parts, Ports, WiringError, mount_app, random};
use crate::router;
use crate::shell::settings::LiveSchool;
use serde_json::json;
use std::collections::BTreeSet;
use std::fmt::Display;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::change::FilePath;
use yours_core::formats::release::{AppSource, ImageRef};
use yours_core::ids::{MachineId, PersonId, ReleaseId};
use yours_core::operation::{NoHook, Runner, StepError};
use yours_core::ports::fleet::Fleet;
use yours_core::ports::live_database::LiveDatabase;
use yours_core::ports::updates::NewRelease;
use yours_core::secret::Secret;
use yours_core::serves::World;
use yours_core::time::Time;
use yours_core::version::Verdict;
use yours_testkit::connections::FakeConnections;
use yours_testkit::fleet::{FakeFleet, SIZE};
use yours_testkit::guest::{Inside, PlainApp};
use yours_testkit::kept_pages::FakeKeptPages;
use yours_testkit::ledger::FakeLedger;
use yours_testkit::live::FakeLive;
use yours_testkit::live_database::FakeDatabase;
use yours_testkit::platform::FakePlatform;
use yours_testkit::school::School;
use yours_testkit::system::{FakeClock, FakeIds};
use yours_testkit::updates::{FakeFourWay, FakeOldWithNew, FakeRecords, FakeReleases};
use yours_updates::copy::{self, Copier, SchoolFiller, SchoolMachine, SchoolParts};
use yours_updates::pause::OnePause;
use yours_updates::rebuild::{self, Rebuilder};
use yours_updates::run::{self, Updates};
use yours_updates::switch::{self, Switcher};

const FIRST: &str = "offline-1";
const SECOND: &str = "offline-2";

fn wrong(_: impl Display) -> WiringError {
    WiringError::OfflineSeed
}

pub(super) async fn connect(
    router: router::Settings,
    owners: Vec<PersonId>,
    school: LiveSchool,
    package: Option<Arc<AppPackage>>,
) -> Result<Parts, WiringError> {
    let fakes = Fakes::new(school, package).await?;
    let releases = Arc::new(fakes.releases().await?);
    let mut mounted = mount_app(
        fakes.ports(releases.clone()),
        router,
        owners,
        random()?,
        fakes.hosted(),
    )
    .await?;
    let updates = Arc::new(fakes.updates(&mounted, releases).await?);
    let owners_update = mounted.connect_updates(updates.clone(), fakes.platform.clone());
    Ok(Parts {
        access: mounted.access,
        sites: mounted.sites,
        work: mounted.work,
        updates: Some(updates),
        owners_update: Some(owners_update),
        ledger: fakes.ledger.clone(),
        doorman_key: Secret::new(random()?.iter().map(|byte| format!("{byte:02x}")).collect()),
        contracts: fakes.package.map(|package| package.contracts.clone()),
    })
}

struct Fakes {
    package: Option<Arc<AppPackage>>,
    live: Arc<FakeLive>,
    ledger: Arc<FakeLedger>,
    clock: Arc<FakeClock>,
    ids: Arc<FakeIds>,
    platform: Arc<FakePlatform>,
    database: Arc<FakeDatabase>,
    fleet: Arc<FakeFleet>,
    /// The one of the whole program, for wishes and for updates.
    connections: Arc<FakeConnections>,
    /// The run of an update writes them, and the owner's page shows them.
    kept: Arc<FakeKeptPages>,
    runner: Arc<Runner>,
}

impl Fakes {
    async fn new(
        school: LiveSchool,
        package: Option<Arc<AppPackage>>,
    ) -> Result<Self, WiringError> {
        let release = ReleaseId::new(FIRST).map_err(wrong)?;
        let time = Time::from_seconds(1_798_027_200).map_err(wrong)?;
        let school = match school {
            LiveSchool::Test => School::invented(),
            LiveSchool::Demo => School::for_the_demo(),
        };
        let live = Arc::new(FakeLive::new(school, release.clone()));
        if let Some(package) = &package {
            live.add_app(
                World::Live,
                package.contracts.clone(),
                &package.data,
                release,
            );
        }
        let ledger = Arc::new(FakeLedger::default());
        let clock = Arc::new(FakeClock::new(time));
        let platform = Arc::new(FakePlatform::default());
        let database = FakeDatabase::start(platform.clone(), live.clone()).await;
        let database = Arc::new(database.map_err(wrong)?);
        let connections = FakeConnections::new(platform.clone(), live.clone());
        connections.starts_with(World::Live, database.machine().await.map_err(wrong)?);
        let fleet = FakeFleet::new(platform.clone(), ledger.clone(), clock.clone())
            .with_live(live.clone())
            .with_database(database.clone());
        Ok(Self {
            package,
            fleet: Arc::new(fleet),
            connections: Arc::new(connections),
            runner: Arc::new(Runner::new(ledger.clone(), Arc::new(NoHook))),
            ids: Arc::default(),
            kept: Arc::default(),
            live,
            ledger,
            clock,
            platform,
            database,
        })
    }

    fn hosted(&self) -> Option<Hosted> {
        self.package.clone().map(|package| Hosted {
            package,
            store: self.live.clone(),
        })
    }

    fn ports(&self, releases: Arc<FakeReleases>) -> Ports {
        Ports {
            live: self.live.clone(),
            release: self.live.clone(),
            ledger: self.ledger.clone(),
            fleet: self.fleet.clone(),
            connections: self.connections.clone(),
            workspace: self.platform.clone(),
            dialer: self.platform.clone(),
            kept: self.kept.clone(),
            releases,
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            runner: self.runner.clone(),
            ai: None,
        }
    }

    /// A small app without data stands in for both releases of the class app. The first one is live.
    async fn releases(&self) -> Result<FakeReleases, WiringError> {
        let (first, app) = (ReleaseId::new(FIRST).map_err(wrong)?, app('0')?);
        self.add_app(&app, "The offline app")?;
        let school = self.fleet.capture_school(&first).await.map_err(wrong)?;
        let base = self.fleet.build_base(&first, &app, &school).await;
        base.map_err(wrong)?;

        let (app, title) = (self::app('1')?, "The offline app, release 2");
        self.add_app(&app, title)?;
        let person = match &self.package {
            Some(package) => package.data.people().map(|(id, _)| id).next(),
            None => School::invented()
                .people
                .into_iter()
                .next()
                .map(|one| one.id),
        };
        let person = person.ok_or(WiringError::OfflineSeed)?;
        let check = json!({
            "version": 1,
            "names": { "links": [], "headings": [], "labels": [], "records": [] },
            "scenes": [{ "as": person, "steps": [
                { "open": "/" },
                { "expect_status": 200 },
                { "expect_text": { "target": { "page": true }, "contains": title } },
            ] }],
        });
        let releases = FakeReleases::default();
        releases.add(NewRelease {
            id: ReleaseId::new(SECOND).map_err(wrong)?,
            previous: Some(first),
            app,
            migrations: vec![],
            owner_checks: vec![serde_json::from_value(check).map_err(wrong)?],
            contract: 1.try_into().map_err(wrong)?,
            keeps: vec![],
            renames: vec![],
            label_renames: vec![],
            endless_pages: [].into(),
        });
        Ok(releases)
    }

    fn add_app(&self, app: &AppSource, title: &str) -> Result<(), WiringError> {
        let home = FilePath::new("pages/home.php").map_err(wrong)?;
        let inside = Inside {
            files: [(home, format!("<main><h1>{title}</h1></main>").into_bytes())].into(),
            ..Inside::default()
        };
        let added = self.fleet.add_app(app, Arc::new(PlainApp), inside);
        added.map_err(wrong)
    }

    /// The run, the copy, the switch, the rebuild and the check runner are the real ones. What compares pages and
    /// data finds no difference.
    async fn updates(
        &self,
        mounted: &Mounted,
        releases: Arc<FakeReleases>,
    ) -> Result<Updates, WiringError> {
        let one_pause = OnePause::default();
        let copier = Copier::new(copy::Parts {
            runner: self.runner.clone(),
            ledger: self.ledger.clone(),
            release: self.live.clone(),
            pages: mounted.gate.clone(),
            points: self.database.clone(),
            database: self.database.clone(),
            fleet: self.fleet.clone(),
            connections: self.connections.clone(),
            schools: Arc::new(self.schools()?),
            limit: Arc::new(Limit(FOR_A_COPY)),
            one_pause: one_pause.clone(),
        });
        let switcher = Switcher::new(switch::Parts {
            runner: self.runner.clone(),
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: self.live.clone(),
            pages: mounted.gate.clone(),
            points: self.database.clone(),
            database: self.database.clone(),
            fleet: self.fleet.clone(),
            yeses: mounted.trials.clone(),
            limit: Arc::new(Limit(FOR_A_SWITCH)),
            one_pause,
        });
        let checks = check_runner(self.package.as_deref(), mounted.observations.clone())?;
        let build = Rebuilder::new(rebuild::Ports {
            fleet: self.fleet.clone(),
            workspace: self.platform.clone(),
            rebuild: mounted.rebuild.clone(),
        });
        Ok(Updates::new(run::Parts {
            ledger: self.ledger.clone(),
            live: self.live.clone(),
            release: self.live.clone(),
            fleet: self.fleet.clone(),
            releases,
            build: Arc::new(build),
            checks: Arc::new(checks),
            four_way: Arc::new(FakeFourWay::all_same()),
            records: Arc::new(FakeRecords::new(|_| Ok(Verdict::Passed))),
            old_with_new: Arc::new(FakeOldWithNew::default()),
            observations: mounted.observations.clone(),
            kept: self.kept.clone(),
            copier: Arc::new(copier),
            switcher: Arc::new(switcher),
            clock: self.clock.clone(),
            ids: self.ids.clone(),
            known_pages: BTreeSet::new(),
        }))
    }

    fn schools(&self) -> Result<SchoolMachine, WiringError> {
        let image = image("offline-school", 'f')?;
        let app = Arc::new(PlainApp);
        self.platform.add_image(&image, app, Inside::default());
        Ok(SchoolMachine::new(SchoolParts {
            machines: self.platform.clone(),
            networks: self.platform.clone(),
            disks: self.platform.clone(),
            filler: Arc::new(Filled(self.database.clone(), self.package.clone())),
            image,
            size: SIZE,
        }))
    }
}

/// Tells the fake database what is in the machine.
struct Filled(Arc<FakeDatabase>, Option<Arc<AppPackage>>);

impl SchoolFiller for Filled {
    fn fill<'a>(
        &'a self,
        machine: &'a MachineId,
        release: &'a ReleaseId,
    ) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            // The second release changes no data here, so both have the same school.
            let school = FakeLive::new(School::invented(), release.clone());
            if let Some(package) = &self.1 {
                let (contracts, release) = (package.contracts.clone(), release.clone());
                school.add_app(World::Live, contracts, &package.data, release);
            }
            let rows = school
                .point(&World::Live)
                .map_err(|error| StepError::Failed {
                    why: error.to_string(),
                })?;
            self.0.add_school(machine.clone(), rows);
            Ok(())
        })
    }
}

fn image(name: &str, letter: char) -> Result<ImageRef, WiringError> {
    let digest = letter.to_string().repeat(64);
    ImageRef::new(format!("{name}@sha256:{digest}")).map_err(wrong)
}

fn app(letter: char) -> Result<AppSource, WiringError> {
    let reference = image("offline-app", letter)?;
    Ok(AppSource::Image { reference })
}
