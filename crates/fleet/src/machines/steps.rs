use super::{
    Outside, Settings,
    operations::{Action, Work, decode, earlier, encode},
    resources::Created,
};
use serde_json::Value;
use std::time::Duration;
use yours_core::Answer;
use yours_core::ids::{DiskId, MachineId, NetworkId};
use yours_core::operation::{Found, Made, SoFar, Step, StepError};
use yours_core::ports::guest::{DialError, Limits, Method, PageRequest};
use yours_core::ports::platform::Which;

impl Step for Work {
    fn name(&self) -> &str {
        &self.name
    }

    fn run<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Made, StepError> {
        Box::pin(self.act(so_far))
    }

    fn look<'a>(&'a self, so_far: &'a SoFar) -> Answer<'a, Found, StepError> {
        Box::pin(async move {
            let which = Which::MadeBy(so_far.tag.clone());
            match &self.action {
                Action::Network => {
                    let found = self.outside.networks.list(&which).await?;
                    if let [one] = found.as_slice() {
                        Ok(Found::Done(encode(&one.id)?))
                    } else {
                        Ok(Found::Unsure)
                    }
                }
                Action::Disk(_) => {
                    let found = self.outside.disks.list(&which).await?;
                    if let [one] = found.as_slice() {
                        Ok(Found::Done(encode(&one.id)?))
                    } else {
                        Ok(Found::Unsure)
                    }
                }
                Action::Machine { disk, .. } => self.find_machine(so_far, disk).await,
                Action::Capture(_) => self.find_point(so_far).await,
                // These effects are idempotent. Completing an interrupted commit is also safe:
                // all prerequisites have durable results, and it runs under its names again.
                Action::Arrive(_)
                | Action::Write { .. }
                | Action::Health(_)
                | Action::Register { .. }
                | Action::Base { .. }
                | Action::Clean
                | Action::Delete { .. } => self.act(so_far).await.map(Found::Done),
            }
        })
    }

    fn undo<'a>(&'a self, so_far: &'a SoFar, made: Option<&'a Made>) -> Answer<'a, (), StepError> {
        Box::pin(async move {
            let which = Which::MadeBy(so_far.tag.clone());
            match &self.action {
                Action::Network => {
                    self.clean_machines(&so_far.tag.operation).await?;
                    if let Some(made) = made {
                        self.outside
                            .networks
                            .remove(&decode::<NetworkId>(made.clone())?)
                            .await?;
                    }
                    for one in self.outside.networks.list(&which).await? {
                        self.outside.networks.remove(&one.id).await?;
                    }
                }
                Action::Disk(_) => {
                    self.clean_machines(&so_far.tag.operation).await?;
                    if let Some(made) = made {
                        self.outside
                            .disks
                            .remove(&decode::<DiskId>(made.clone())?)
                            .await?;
                    }
                    for one in self.outside.disks.list(&which).await? {
                        self.outside.disks.remove(&one.id).await?;
                    }
                }
                Action::Machine { .. } => self.undo_machine(so_far, made).await?,
                Action::Capture(_) => self.undo_point(so_far, made).await?,
                Action::Delete { .. } => {
                    self.act(so_far).await?;
                }
                Action::Arrive(_)
                | Action::Write { .. }
                | Action::Health(_)
                | Action::Register { .. }
                | Action::Base { .. }
                | Action::Clean => {}
            }
            Ok(())
        })
    }

    fn is_point_of_no_return(&self) -> bool {
        matches!(
            self.action,
            Action::Register { .. } | Action::Base { .. } | Action::Clean | Action::Delete { .. }
        )
    }
}

impl Work {
    async fn write(
        &self,
        so_far: &SoFar,
        machine: &str,
        files: &[(yours_core::formats::change::FilePath, Vec<u8>)],
    ) -> Result<Made, StepError> {
        let made: Created = earlier(so_far, machine)?;
        let files: Vec<_> = files
            .iter()
            .map(|(path, content)| yours_core::formats::change::SourceFile {
                path: path.clone(),
                content: content.clone(),
            })
            .collect();
        self.outside.workspace.write(&made.machine, &files).await?;
        Ok(Value::Null)
    }

    async fn act(&self, so_far: &SoFar) -> Result<Made, StepError> {
        match &self.action {
            Action::Network => encode(&self.outside.networks.create(&so_far.tag).await?),
            Action::Disk(point) => encode(
                &self
                    .outside
                    .points
                    .copy_boot_disk(point, &so_far.tag)
                    .await?,
            ),
            Action::Machine {
                source,
                network,
                disk,
                memory_bytes,
            } => {
                let place = (network.as_str(), disk.as_deref());
                self.machine(so_far, source, place, *memory_bytes).await
            }
            Action::Capture(machine) => self.capture(so_far, machine).await,
            Action::Arrive(machine) => {
                let made: Created = earlier(so_far, machine)?;
                self.outside.machines.arrived(&made.machine).await?;
                Ok(Value::Null)
            }
            Action::Write { machine, files } => self.write(so_far, machine, files).await,
            Action::Health(machine) => {
                let made: Created = earlier(so_far, machine)?;
                health(&self.outside, self.settings, &made.machine).await?;
                Ok(Value::Null)
            }
            Action::Register {
                machine,
                network,
                world,
                purpose,
            } => {
                self.register(so_far, machine, network, world, purpose)
                    .await
            }
            Action::Base { new, point } => self.save_base(so_far, new, point).await,
            Action::Clean => {
                self.clean(&so_far.tag.operation).await?;
                Ok(Value::Null)
            }
            Action::Delete {
                machines,
                points,
                release,
                version,
                retirement,
            } => {
                self.delete_machines(machines, *retirement).await?;
                self.delete_build(points, release, version).await?;
                Ok(Value::Null)
            }
        }
    }
}

/// So many tries without an answer stay short: the first call to a new fork can hang, and then only a new one helps. More
/// of them would do harm: the app goes on with a question that we gave up, and a slow one never gets to the end.
const SHORT_TRIES: u32 = 2;
/// Every later one. The test of a wish waits as long for the same page (`crates/wishes/src/build/run.rs`).
const LONG_TRY: Duration = Duration::from_secs(10);

pub(super) async fn health(
    outside: &Outside,
    settings: Settings,
    machine: &MachineId,
) -> Result<(), StepError> {
    let request = PageRequest {
        method: Method::Get,
        path: "/health".to_owned(),
        headers: vec![],
        body: vec![],
    };
    let short = settings
        .health_try
        .clamp(Duration::from_millis(1), Duration::from_millis(999));
    let mut limits = Limits {
        time: short,
        bytes: 64 << 10,
    };
    let mut unanswered = 0;
    let poll = async {
        loop {
            // Bound probes even when a transport rejects immediately. This is the
            // health retry interval, not a way to order concurrent lifecycle calls.
            let retry = tokio::time::Instant::now() + short;
            match tokio::time::timeout(limits.time, outside.dialer.send(machine, &request, limits))
                .await
            {
                Ok(Ok(page)) if (200..300).contains(&page.status) => return Ok(()),
                Ok(Ok(page)) => {
                    return Err(StepError::Failed {
                        why: format!("health returned {}", page.status),
                    });
                }
                Ok(Err(DialError::TooLarge)) => {
                    return Err(StepError::Failed {
                        why: "health response too large".to_owned(),
                    });
                }
                // Nobody listens yet.
                Ok(Err(DialError::NotReached { .. })) => {}
                // The app can also be slow, and would never get enough time.
                Ok(Err(DialError::NoAnswer { .. })) | Err(_) => {
                    unanswered += 1;
                    if unanswered >= SHORT_TRIES {
                        limits.time = LONG_TRY;
                    }
                }
            }
            tokio::time::sleep_until(retry).await;
        }
    };
    tokio::time::timeout(settings.start_within, poll)
        .await
        .map_err(|_| StepError::Failed {
            why: "health deadline expired".to_owned(),
        })?
}
