//! Networks and disks.

use crate::error::{not_now, platform, refused, unknown};
use crate::{Virtax, labels, or_gone, within};
use virtax::{Bytes, DiskState};
use yours_core::Answer;
use yours_core::ids::{DiskId, NetworkId};
use yours_core::ports::platform::{Disks, Networks, PlatformError, Seen, Tag, Which};

/// virtax answers a wait for a disk also when the disk failed, and that answer is not an error.
/// It calls a disk ready, too, that it cannot vouch for.
fn is_ready(state: &DiskState, doubtful: Option<&str>) -> Result<(), PlatformError> {
    match state {
        DiskState::Ready => doubtful.map_or(Ok(()), |why| {
            Err(refused(format!("the disk is unusable: {why}")))
        }),
        DiskState::Making { .. } => Err(not_now("the disk is still being made")),
        DiskState::Failed { why } => Err(refused(format!("the disk failed: {why}"))),
    }
}

impl Virtax {
    pub(crate) async fn our_network(&self, network: &NetworkId) -> Result<(), PlatformError> {
        let network = self.client.network(network.as_str()).get().await;
        self.check_ours(&network.map_err(platform)?.labels)
    }

    pub(crate) async fn our_disk(&self, disk: &DiskId) -> Result<(), PlatformError> {
        let disk = self.client.disk(disk.as_str()).get().await;
        self.check_ours(&disk.map_err(platform)?.labels)
    }

    /// Waits for a disk that we just made. If it cannot be made, it is removed again.
    pub(crate) async fn ready_disk(&self, disk: &virtax::DiskId) -> Result<DiskId, PlatformError> {
        let settled = self.client.disk(disk).ready().await.map_err(platform);
        match settled.and_then(|disk| is_ready(&disk.state, disk.doubtful.as_deref())) {
            Ok(()) => labels::own_id(disk.to_string(), DiskId::new),
            Err(error) => Err(self.take_back_disk(disk, error).await),
        }
    }

    /// A call failed after it had made this disk. `Refused`, `NotNow`, `Full` and `Gone` say that
    /// nothing was made, so they are only true once the disk is removed.
    pub(crate) async fn take_back_disk(
        &self,
        disk: &virtax::DiskId,
        error: PlatformError,
    ) -> PlatformError {
        if matches!(error, PlatformError::Unknown { .. }) {
            return error;
        }
        let removed = self.client.disk(disk).remove().await;
        match or_gone(removed.map(|_| ()).map_err(platform)) {
            Ok(()) => error,
            Err(left) => unknown(format!("{error}, and its disk is still there: {left}")),
        }
    }
}

impl Networks for Virtax {
    fn create<'a>(&'a self, tag: &'a Tag) -> Answer<'a, NetworkId, PlatformError> {
        Box::pin(within(self.short, async move {
            let network = self.client.networks().create();
            let network = network.name(labels::name("network", tag));
            let network = network.labels(self.labels(tag));
            let network = network.await.map_err(platform)?;
            labels::own_id(network.id.to_string(), NetworkId::new)
        }))
    }

    fn remove<'a>(&'a self, network: &'a NetworkId) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.short, async move {
            let removed = async {
                self.our_network(network).await?;
                let removed = self.client.network(network.as_str()).remove().await;
                removed.map(|_| ()).map_err(platform)
            };
            or_gone(removed.await)
        }))
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<NetworkId>>, PlatformError> {
        Box::pin(within(self.short, async move {
            let asked = labels::asked(&self.mark, which);
            let list = self.client.networks().list();
            let list = asked
                .iter()
                .fold(list, |list, (key, value)| list.label(key, value));
            let all = list.await.map_err(platform)?.into_iter();
            let all = all.map(|one| (one.id.to_string(), one.labels));
            labels::seen(&asked, all, NetworkId::new)
        }))
    }
}

impl Disks for Virtax {
    fn create<'a>(&'a self, bytes: u64, tag: &'a Tag) -> Answer<'a, DiskId, PlatformError> {
        Box::pin(within(self.long, async move {
            let disk = self.client.disks().create(Bytes::new(bytes));
            let disk = disk.name(labels::name("disk", tag));
            let disk = disk.labels(self.labels(tag)).await.map_err(platform)?;
            self.ready_disk(&disk.id).await
        }))
    }

    fn remove<'a>(&'a self, disk: &'a DiskId) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.short, async move {
            let removed = async {
                self.our_disk(disk).await?;
                let removed = self.client.disk(disk.as_str()).remove().await;
                removed.map(|_| ()).map_err(platform)
            };
            or_gone(removed.await)
        }))
    }

    /// Without the disks inside points: they go with their point, and nothing else can remove them.
    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<DiskId>>, PlatformError> {
        Box::pin(within(self.short, async move {
            let asked = labels::asked(&self.mark, which);
            let list = self.client.disks().list().frozen(false);
            let list = asked
                .iter()
                .fold(list, |list, (key, value)| list.label(key, value));
            let all = list.await.map_err(platform)?.into_iter();
            let all = all.map(|one| (one.id.to_string(), one.labels));
            labels::seen(&asked, all, DiskId::new)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_disk_is_not_ready() {
        assert_eq!(is_ready(&DiskState::Ready, None), Ok(()));
        let making = is_ready(&DiskState::Making { waiting: None }, None);
        assert!(matches!(making, Err(PlatformError::NotNow { .. })));
        let why = "no such image".to_owned();
        let failed = is_ready(&DiskState::Failed { why }, None);
        assert!(matches!(failed, Err(PlatformError::Refused { .. })));
    }
}
