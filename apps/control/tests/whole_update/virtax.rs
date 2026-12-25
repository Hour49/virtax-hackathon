//! virtax, as far as an update sees it. The machines, disks, networks and points are those of the fake, and
//! each machine with a database has a real Postgres: a point has its disk, and a fork begins with that.

use crate::docker::{Container, Disk, Docker};
use control::wiring::databases::Streams;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tokio::net::TcpStream;
use yours_adapter_postgres::v1::Tunnel;
use yours_core::Answer;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::formats::release::ImageRef;
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId};
use yours_core::ports::guest::{
    CommandResult, DialError, Dialer, Limits, Page, PageRequest, Workspace,
};
use yours_core::ports::platform::{
    Capacity, Disks, Machines, Networks, Phase, PlatformError, Points, Room, Seen, Size, Tag, Which,
};
use yours_testkit::platform::FakePlatform;

/// Asks the server itself, by its socket.
pub const ANSWERS: [&str; 5] = ["psql", "-U", "postgres", "-qAtc", "SELECT 1"];

pub struct Virtax {
    pub fake: Arc<FakePlatform>,
    pub docker: Arc<Docker>,
    /// The image of a database, and its name in Docker.
    pub database: (ImageRef, String),
    pub databases: Mutex<BTreeMap<MachineId, Container>>,
    pub points: Mutex<BTreeMap<PointId, Disk>>,
}

impl Virtax {
    /// `disk`: that of a point. `None`: a new one.
    async fn starts(&self, machine: &MachineId, disk: Option<Disk>) {
        let image = &self.database.1;
        let container = match disk {
            None => self.docker.create(image).await,
            Some(disk) => {
                let container = self.docker.create(&format!("{image}-empty")).await;
                self.docker.gets_disk(&container, disk).await;
                container
            }
        };
        let container = self.docker.start(container, &ANSWERS).await;
        let mut all = self.databases.lock().unwrap();
        all.insert(machine.clone(), container);
    }

    async fn holds(&self, machine: &MachineId, how: &str) {
        let container = self.databases.lock().unwrap().get(machine).cloned();
        if let Some(container) = container {
            self.docker.holds(&container, how).await;
        }
    }
}

/// The calls that go to the fake as they are.
macro_rules! passes {
    ($($name:ident($($arg:ident: $type:ty),*) -> $ok:ty, $error:ty;)*) => {
        $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, $error> {
            self.fake.$name($($arg),*)
        })*
    };
}
/// The same for names that several ports have.
macro_rules! passes_to {
    ($port:ident: $($name:ident($($arg:ident: $type:ty),*) -> $ok:ty;)*) => {
        $(fn $name<'a>(&'a self, $($arg: $type),*) -> Answer<'a, $ok, PlatformError> {
            $port::$name(&*self.fake, $($arg),*)
        })*
    };
}

impl Machines for Virtax {
    fn create<'a>(
        &'a self,
        image: &'a ImageRef,
        size: Size,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(async move {
            let machine = Machines::create(&*self.fake, image, size, network, tag).await?;
            if image == &self.database.0 {
                self.starts(&machine, None).await;
            }
            Ok(machine)
        })
    }

    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(async move {
            let machine = self.fake.start_from(point, boot, network, tag).await?;
            let disk = self.points.lock().unwrap().get(point).cloned();
            if disk.is_some() {
                self.starts(&machine, disk).await;
            }
            Ok(machine)
        })
    }

    /// Its Postgres stands still too.
    fn pause<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            let ran = self.fake.stands_still(machine) == Ok(false);
            self.fake.pause(machine).await?;
            if ran {
                self.holds(machine, "pause").await;
            }
            Ok(())
        })
    }

    fn resume<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            let stood = self.fake.stands_still(machine) == Ok(true);
            self.fake.resume(machine).await?;
            if stood {
                self.holds(machine, "unpause").await;
            }
            Ok(())
        })
    }

    fn remove<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            Machines::remove(&*self.fake, machine).await?;
            let container = self.databases.lock().unwrap().remove(machine);
            if let Some(container) = container {
                self.docker.remove(&container).await;
            }
            Ok(())
        })
    }

    passes! {
        phase(machine: &'a MachineId) -> Phase, PlatformError;
        arrived(machine: &'a MachineId) -> (), PlatformError;
        sleep(machine: &'a MachineId) -> (), PlatformError;
        wake(machine: &'a MachineId) -> (), PlatformError;
    }
    passes_to! { Machines: list(which: &'a Which) -> Vec<Seen<MachineId>>; }
}

impl Points for Virtax {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        Box::pin(async move {
            let point = self.fake.capture(machine, tag).await?;
            let container = self.databases.lock().unwrap().get(machine).cloned();
            if let Some(container) = container {
                let disk = self.docker.disk_of(&container).await;
                self.points.lock().unwrap().insert(point.clone(), disk);
            }
            Ok(point)
        })
    }

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            Points::remove(&*self.fake, point).await?;
            self.points.lock().unwrap().remove(point);
            Ok(())
        })
    }

    passes! {
        ready(point: &'a PointId) -> (), PlatformError;
        copy_boot_disk(point: &'a PointId, tag: &'a Tag) -> DiskId, PlatformError;
    }
    passes_to! { Points: list(which: &'a Which) -> Vec<Seen<PointId>>; }
}

impl Networks for Virtax {
    passes_to! { Networks:
        create(tag: &'a Tag) -> NetworkId;
        remove(network: &'a NetworkId) -> ();
        list(which: &'a Which) -> Vec<Seen<NetworkId>>;
    }
}

impl Disks for Virtax {
    passes_to! { Disks:
        create(bytes: u64, tag: &'a Tag) -> DiskId;
        remove(disk: &'a DiskId) -> ();
        list(which: &'a Which) -> Vec<Seen<DiskId>>;
    }
}

impl Capacity for Virtax {
    fn room(&self) -> Answer<'_, Room, PlatformError> {
        self.fake.room()
    }
}

impl Dialer for Virtax {
    passes! {
        send(machine: &'a MachineId, request: &'a PageRequest, limits: Limits) -> Page, DialError;
    }
}

impl Workspace for Virtax {
    passes! {
        read_all(machine: &'a MachineId) -> Vec<SourceFile>, PlatformError;
        write(machine: &'a MachineId, files: &'a [SourceFile]) -> (), PlatformError;
        run(machine: &'a MachineId, command: &'a [String], limits: Limits) -> CommandResult, PlatformError;
    }
    passes_to! { Workspace: remove(machine: &'a MachineId, file: &'a FilePath) -> (); }
}

impl Streams for Virtax {
    fn stream<'a>(
        &'a self,
        machine: &'a MachineId,
        port: u16,
    ) -> Answer<'a, Box<dyn Tunnel>, DialError> {
        Box::pin(async move {
            let container = self.databases.lock().unwrap().get(machine).cloned();
            let not_reached = |why: String| DialError::NotReached { why };
            let none = || not_reached(format!("{machine} has no database"));
            let address = container.ok_or_else(none)?.address;
            let stream = TcpStream::connect((address.as_str(), port)).await;
            let stream = stream.map_err(|error| not_reached(error.to_string()))?;
            Ok(Box::new(stream) as Box<dyn Tunnel>)
        })
    }
}
