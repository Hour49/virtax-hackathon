//! Machines and forks: make, start from a point, sleep, wake, stop, remove.
//!
//! virtax says of a machine where it is (`phase`) and where it is going (`wanted`). `stand.rs` turns the two into one
//! answer. When virtax gives no clear one, ours is `Unknown`: it may have happened, so whoever asked has to look before
//! trying again. Only what surely did nothing is called refused (`error.rs`).

use crate::error::{after_a_change, platform, unknown};
use crate::stand::Stand;
use crate::{Virtax, labels, or_gone, within};
use std::time::Duration;
use tokio::time::{Instant, sleep, timeout_at};
use virtax::{Bytes, Conflict, Egress, Error, Net};
use yours_core::Answer;
use yours_core::formats::release::ImageRef;
use yours_core::ids::{DiskId, MachineId, NetworkId, PointId};
use yours_core::ports::platform::{Disks, Machines, Phase, PlatformError, Seen, Size, Tag, Which};

/// Between two tries, when virtax needs a moment.
const PAUSE: Duration = Duration::from_millis(20);

/// Between two tries, when virtax gives no clear answer.
const LONG_PAUSE: Duration = Duration::from_secs(1);

/// The one way into a machine. It must have this name in a fork too, because virtax matches the
/// devices of a fork with those of its point by name.
fn only_net(network: &NetworkId) -> Net {
    Net::new("eth0", network.as_str()).egress(Egress::Nothing)
}

impl Virtax {
    pub(crate) async fn our_machine(
        &self,
        machine: &MachineId,
    ) -> Result<virtax::Machine, PlatformError> {
        let machine = self.client.machine(machine.as_str()).get().await;
        let machine = machine.map_err(platform)?;
        self.check_ours(&machine.labels)?;
        Ok(machine)
    }

    async fn make_machine(
        &self,
        image: &ImageRef,
        size: Size,
        network: &NetworkId,
        tag: &Tag,
    ) -> Result<MachineId, PlatformError> {
        // Before the disk, so that there is nothing to take back.
        self.our_network(network).await?;
        let disk = self.disk_from(image, tag).await?;
        let size = virtax::Size::new(size.processors, Bytes::new(size.memory_bytes));
        let machine = self.client.machines().create_oci(&disk, size);
        let machine = machine.net(only_net(network));
        let machine = machine.name(labels::name("machine", tag));
        let labels = self.labels(tag).into_iter();
        let machine = labels.fold(machine, |machine, (key, value)| machine.label(key, value));
        match machine.await {
            Ok(machine) => labels::own_id(machine.id.to_string(), MachineId::new),
            Err(error) => Err(self.take_back_disk(&disk, platform(error)).await),
        }
    }

    /// In a task of its own: when nobody waits for this call any more, virtax goes on making the
    /// disk, so the lock has to stay too.
    async fn disk_from(
        &self,
        image: &ImageRef,
        tag: &Tag,
    ) -> Result<virtax::DiskId, PlatformError> {
        let one_at_a_time = self.image.clone().lock_owned().await;
        let disk = self.client.disks().from_image(image.as_str());
        let disk = disk.name(labels::name("disk", tag));
        let disk = disk.labels(self.labels(tag));
        let (virtax, tag) = (self.clone(), tag.clone());
        let made = tokio::spawn(async move {
            let asked = within(virtax.long, async { disk.await.map_err(platform) }).await;
            if let Err(PlatformError::Unknown { .. }) = &asked {
                virtax.settled_by_tag(tag).await;
            }
            let disk = asked?.id;
            virtax.settled(&disk).await;
            drop(one_at_a_time);
            virtax.ready_disk(&disk).await?;
            Ok(disk)
        });
        let stopped = |_| Err(unknown("the program stopped while it made a disk"));
        made.await.unwrap_or_else(stopped)
    }

    /// The same as `settled`, for a disk whose ID got lost with the answer. If virtax has none with this tag, it hasn't
    /// got the wish. It could still get it later, and then the lock opens early.
    async fn settled_by_tag(&self, tag: Tag) {
        let which = Which::MadeBy(tag);
        loop {
            match Disks::list(self, &which).await {
                Err(PlatformError::Unknown { .. }) => sleep(LONG_PAUSE).await,
                Err(_) => return,
                Ok(disks) => {
                    for disk in disks {
                        self.settled(&disk.id.as_str().into()).await;
                    }
                    return;
                }
            }
        }
    }

    /// Waits until virtax no longer works on the disk, however that ended. Each question has a time limit, because
    /// an answer can get lost. The waiting has none: until virtax says so, it may still be writing the image.
    /// Meanwhile new machines from an image wait, and each `create` ends as `Unknown` at its own limit, until virtax
    /// answers clearly or our program starts again. Machines that run and forks from a point go on.
    async fn settled(&self, disk: &virtax::DiskId) {
        loop {
            let ready = async { self.client.disk(disk).ready().await.map_err(platform) };
            let answer = within(self.long, ready).await;
            if !matches!(answer, Err(PlatformError::Unknown { .. })) {
                return;
            }
            sleep(LONG_PAUSE).await;
        }
    }

    async fn make_fork(
        &self,
        point: &PointId,
        boot: &DiskId,
        network: &NetworkId,
        tag: &Tag,
    ) -> Result<MachineId, PlatformError> {
        tokio::try_join!(
            self.our_point(point),
            self.our_disk(boot),
            self.our_network(network)
        )?;
        let machines = self.client.machines();
        let fork = machines.create_from_point(point.as_str(), boot.as_str());
        let fork = fork.net(only_net(network));
        let fork = fork.name(labels::name("fork", tag));
        // All of them, or the fork has the labels of its point.
        let labels = self.labels(tag).into_iter();
        let fork = labels.fold(fork, |fork, (key, value)| fork.label(key, value));
        let fork = fork.await.map_err(platform)?;
        labels::own_id(fork.id.to_string(), MachineId::new)
    }

    /// Waits until the machine rests, and says whether that is where it should be. It leaves a
    /// stream open until the machine changes again, so look first whether there is a need to wait.
    async fn follow(
        &self,
        machine: &MachineId,
        goal: virtax::Phase,
        limit: Duration,
    ) -> Result<(), PlatformError> {
        let end = Instant::now() + limit;
        let mut changes = self.client.machine(machine.as_str()).watch();
        let mut last = None;
        loop {
            let Ok(change) = timeout_at(end, changes.next()).await else {
                return Err(last.map_or_else(
                    || unknown("virtax does not say where the machine is"),
                    |stand: Stand| stand.too_late(),
                ));
            };
            let Some(change) = change else {
                return Err(PlatformError::Gone);
            };
            let stand = Stand::from(&change.map_err(platform)?);
            if let Some(answer) = stand.reached(goal) {
                return answer;
            }
            last = Some(stand);
        }
    }

    /// Where our machine stands now.
    pub(crate) async fn stand(&self, machine: &MachineId) -> Result<Stand, PlatformError> {
        let machine = within(self.short, self.our_machine(machine)).await?;
        Ok(Stand::from(&machine))
    }

    /// Asks for the phase, unless the machine has it or is on its way there, and waits for it.
    async fn bring_to(
        &self,
        machine: &MachineId,
        goal: virtax::Phase,
        ask: virtax::Lifecycle,
    ) -> Result<(), PlatformError> {
        let stand = self.stand(machine).await?;
        if stand.is_at(goal) {
            return Ok(());
        }
        if stand.wanted != goal {
            within(self.short, async { ask.await.map_err(platform) }).await?;
        }
        self.follow(machine, goal, self.long).await
    }

    /// Lets a machine that stands still go on, and starts one that is stopped. virtax refuses both while
    /// the machine is on its way somewhere else, such as into a pause whose answer got lost.
    async fn go_on(&self, machine: &MachineId) -> Result<(), PlatformError> {
        let running = virtax::Phase::Running;
        let mut stand = self.stand(machine).await?;
        if stand.phase != stand.wanted && stand.wanted != running {
            // Also when it got somewhere else or takes too long: what counts is where it is then.
            let _ = self.follow(machine, stand.wanted, self.long).await;
            stand = self.stand(machine).await?;
        }
        let handle = self.client.machine(machine.as_str());
        let ask = if stand.phase == virtax::Phase::Stopped {
            handle.start()
        } else {
            handle.resume()
        };
        self.bring_to(machine, running, ask).await
    }

    /// Stops the machine if it holds memory, and says whether it had to.
    async fn stop(&self, machine: &MachineId) -> Result<bool, PlatformError> {
        let mut stand = self.stand(machine).await?;
        if stand.phase != stand.wanted && stand.wanted == virtax::Phase::Hibernated {
            // A stop would now take half a minute, and one that sleeps can be removed at once. It
            // falls asleep in a few seconds. If it does not, there is still time to stop it below.
            let limit = self.long / 6;
            let asleep = self.follow(machine, virtax::Phase::Hibernated, limit);
            if asleep.await == Err(PlatformError::Gone) {
                return Err(PlatformError::Gone);
            }
            stand = self.stand(machine).await?;
        }
        let holds_memory = |phase| matches!(phase, virtax::Phase::Running | virtax::Phase::Paused);
        if !holds_memory(stand.phase) && !holds_memory(stand.wanted) {
            return Ok(false);
        }
        let handle = self.client.machine(machine.as_str());
        let stop = async { handle.stop().force().await.map_err(platform) };
        within(self.short, stop).await?;
        let stopped = self.follow(machine, virtax::Phase::Stopped, self.long);
        stopped.await.map_err(after_a_change)?;
        Ok(true)
    }

    async fn stop_and_remove(&self, machine: &MachineId) -> Result<(), PlatformError> {
        let mut stopped = false;
        loop {
            stopped |= match self.stop(machine).await {
                Err(error) if stopped => return Err(after_a_change(error)),
                answer => answer?,
            };
            match self.client.machine(machine.as_str()).remove().await {
                Ok(_) => return Ok(()),
                // It counted as stopped before it had started, and then the server said that it
                // runs. So it has to stop once more.
                Err(Error::Conflict(Conflict::WrongPhase { .. })) => sleep(PAUSE).await,
                Err(error) if stopped => return Err(after_a_change(platform(error))),
                Err(error) => return Err(platform(error)),
            }
        }
    }
}

impl Machines for Virtax {
    fn create<'a>(
        &'a self,
        image: &'a ImageRef,
        size: Size,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(within(
            self.long,
            self.make_machine(image, size, network, tag),
        ))
    }

    fn start_from<'a>(
        &'a self,
        point: &'a PointId,
        boot: &'a DiskId,
        network: &'a NetworkId,
        tag: &'a Tag,
    ) -> Answer<'a, MachineId, PlatformError> {
        Box::pin(within(
            self.short,
            self.make_fork(point, boot, network, tag),
        ))
    }

    fn phase<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, Phase, PlatformError> {
        Box::pin(async move { self.stand(machine).await?.phase() })
    }

    fn arrived<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move {
            let running = virtax::Phase::Running;
            if let Some(answer) = self.stand(machine).await?.reached(running) {
                return answer;
            }
            self.follow(machine, running, self.long).await
        })
    }

    fn sleep<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        let ask = self.client.machine(machine.as_str()).hibernate();
        Box::pin(self.bring_to(machine, virtax::Phase::Hibernated, ask))
    }

    fn wake<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        let ask = self.client.machine(machine.as_str()).wake();
        Box::pin(self.bring_to(machine, virtax::Phase::Running, ask))
    }

    fn pause<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        let ask = self.client.machine(machine.as_str()).pause();
        Box::pin(self.bring_to(machine, virtax::Phase::Paused, ask))
    }

    fn resume<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(self.go_on(machine))
    }

    fn remove<'a>(&'a self, machine: &'a MachineId) -> Answer<'a, (), PlatformError> {
        Box::pin(async move { or_gone(within(self.long, self.stop_and_remove(machine)).await) })
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<MachineId>>, PlatformError> {
        Box::pin(within(self.short, async move {
            let asked = labels::asked(&self.mark, which);
            let list = self.client.machines().list();
            let list = asked
                .iter()
                .fold(list, |list, (key, value)| list.label(key, value));
            let all = list.await.map_err(platform)?.into_iter();
            let all = all.map(|one| (one.id.to_string(), one.labels));
            labels::seen(&asked, all, MachineId::new)
        }))
    }
}
