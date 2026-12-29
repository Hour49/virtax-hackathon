//! Our databases in machines: the way to them, how we sign in, and how a new one is filled.

use crate::shell::settings::LiveSchool;
use crate::wiring::live::Platform;
use crate::wiring::package::AppPackage;
use std::sync::Arc;
use std::time::Duration;
use yours_adapter_postgres::app;
use yours_adapter_postgres::v1::school::{Seed, fill_machine};
use yours_adapter_postgres::v1::{Login, Tunnel, Tunnels};
use yours_adapter_virtax::Virtax;
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{MachineId, ReleaseId};
use yours_core::operation::StepError;
use yours_core::ports::guest::DialError;
use yours_core::ports::live::StoreError;
use yours_core::ports::platform::Size;
use yours_core::ports::updates::Releases;
use yours_core::secret::Secret;
use yours_updates::copy::{SchoolFiller, SchoolMachine, SchoolParts};

/// What the image of our databases has. Its README has the same words.
const PORT: u16 = 5432;
const USER: &str = "postgres";
const DATABASE: &str = "postgres";
/// Everybody can know it. It opens only a database that has nothing in it: whoever fills one sets our
/// password in the same transaction.
pub const STARTING_PASSWORD: &str = "starting-password";
/// How long a database may take after its machine runs. In our nested VM on a busy computer it took
/// less than 3 s (24 December 2026).
const FIRST_ANSWER: Duration = Duration::from_secs(20);

/// A way into a machine by its ID. Whoever uses it limits the time.
pub trait Streams: Send + Sync {
    fn stream<'a>(
        &'a self,
        machine: &'a MachineId,
        port: u16,
    ) -> Answer<'a, Box<dyn Tunnel>, DialError>;
}

impl Streams for Virtax {
    fn stream<'a>(
        &'a self,
        machine: &'a MachineId,
        port: u16,
    ) -> Answer<'a, Box<dyn Tunnel>, DialError> {
        Box::pin(async move {
            let stream = Self::stream(self, machine, port).await?;
            Ok(Box::new(stream) as Box<dyn Tunnel>)
        })
    }
}

/// All databases have one password, because a copy has the one of the live database.
#[derive(Clone)]
pub struct Databases {
    pub streams: Arc<dyn Streams>,
    pub password: Secret<String>,
}

impl Tunnels for Databases {
    fn open<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Box<dyn Tunnel>, StoreError> {
        Box::pin(async move {
            let stream = self.streams.stream(machine, PORT).await;
            stream.map_err(|error| StoreError::Failed {
                why: error.to_string(),
            })
        })
    }

    fn login(&self, _: &MachineId) -> Result<Login, StoreError> {
        Ok(Login {
            user: USER.to_owned(),
            password: self.password.clone(),
            database: DATABASE.to_owned(),
        })
    }
}

/// What a new database begins with.
enum Begins {
    School(Seed),
    /// The releases say what they have changed since the first one.
    App(Arc<AppPackage>, Arc<dyn Releases>),
}

/// Fills new databases.
struct Filler {
    databases: Databases,
    begins: Begins,
}

impl SchoolFiller for Filler {
    fn fill<'a>(
        &'a self,
        machine: &'a MachineId,
        release: &'a ReleaseId,
    ) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            let starting = Secret::new(STARTING_PASSWORD.to_owned());
            let tunnels = Arc::new(self.databases.clone());
            let limit = FIRST_ANSWER;
            let filled = match &self.begins {
                Begins::School(seed) => {
                    fill_machine(tunnels, machine, release, *seed, &starting, limit).await
                }
                Begins::App(package, releases) => {
                    let changes = package.changes_up_to(release, &**releases).await;
                    let changes = changes.map_err(|error| StepError::Failed {
                        why: error.to_string(),
                    })?;
                    let seed = package.seed(changes);
                    app::fill_machine(tunnels, machine, release, &seed, &starting, limit).await
                }
            };
            filled.map_err(|error| match error {
                StoreError::Unknown { why } => StepError::Unknown { why },
                StoreError::Failed { .. }
                | StoreError::Refused { .. }
                | StoreError::Damaged { .. } => StepError::Failed {
                    why: error.to_string(),
                },
            })
        })
    }
}

/// Makes the machine of a new live database, with the package or the school that the profile asks for.
pub(super) fn live_school<P: Platform>(
    school: LiveSchool,
    package: Option<(Arc<AppPackage>, Arc<dyn Releases>)>,
    platform: &Arc<P>,
    databases: &Databases,
    image: &ImageRef,
    size: Size,
) -> Arc<SchoolMachine> {
    let begins = match (package, school) {
        (Some((package, releases)), _) => Begins::App(package, releases),
        (None, LiveSchool::Test) => Begins::School(Seed::Test),
        (None, LiveSchool::Demo) => Begins::School(Seed::Demo),
    };
    machines(begins, platform, databases, image, size)
}

/// Makes the databases of test worlds, with the data of the package if there is one.
pub(super) fn test_worlds<P: Platform>(
    package: Option<(Arc<AppPackage>, Arc<dyn Releases>)>,
    platform: &Arc<P>,
    databases: &Databases,
    image: &ImageRef,
    size: Size,
) -> Arc<SchoolMachine> {
    match package {
        Some((package, releases)) => machines(
            Begins::App(package, releases),
            platform,
            databases,
            image,
            size,
        ),
        None => schools(platform, databases, image, size),
    }
}

/// Makes machines with the school of test worlds, whatever the profile says.
pub fn schools<P: Platform>(
    platform: &Arc<P>,
    databases: &Databases,
    image: &ImageRef,
    size: Size,
) -> Arc<SchoolMachine> {
    machines(Begins::School(Seed::Test), platform, databases, image, size)
}

fn machines<P: Platform>(
    begins: Begins,
    platform: &Arc<P>,
    databases: &Databases,
    image: &ImageRef,
    size: Size,
) -> Arc<SchoolMachine> {
    let databases = databases.clone();
    Arc::new(SchoolMachine::new(SchoolParts {
        machines: platform.clone(),
        networks: platform.clone(),
        disks: platform.clone(),
        filler: Arc::new(Filler { databases, begins }),
        image: image.clone(),
        size,
    }))
}
