use crate::error::{not_now, platform, refused};
use crate::{Virtax, labels, or_gone, within};
use virtax::PointState;
use yours_core::Answer;
use yours_core::ids::{DiskId, MachineId, PointId};
use yours_core::ports::platform::{PlatformError, Points, Seen, Tag, Which};

/// virtax answers a wait for a point also when the point failed, and that answer is not an error.
/// It calls a point ready, too, that it cannot vouch for, and then refuses every fork of it.
fn is_ready(state: &PointState, doubtful: Option<&str>) -> Result<(), PlatformError> {
    match state {
        PointState::Ready => doubtful.map_or(Ok(()), |why| {
            Err(refused(format!("the point is unusable: {why}")))
        }),
        PointState::Keeping => Err(not_now("the point is still being made")),
        PointState::Failed { why } => Err(refused(format!("the point failed: {why}"))),
    }
}

impl Virtax {
    pub(crate) async fn our_point(&self, point: &PointId) -> Result<virtax::Point, PlatformError> {
        let point = self.client.point(point.as_str()).get().await;
        let point = point.map_err(platform)?;
        self.check_ours(&point.labels)?;
        Ok(point)
    }

    async fn copy_boot(&self, point: &PointId, tag: &Tag) -> Result<DiskId, PlatformError> {
        let point = self.our_point(point).await?;
        is_ready(&point.state, point.doubtful.as_deref())?;
        let boot = point
            .disk("boot")
            .ok_or_else(|| refused("the point has no boot disk"))?;
        let copy = self.client.disk(boot).copy();
        let copy = copy.name(labels::name("disk", tag));
        let copy = copy.labels(self.labels(tag));
        let copy = copy.await.map_err(platform)?.id;
        self.ready_disk(&copy).await
    }
}

impl Points for Virtax {
    fn capture<'a>(
        &'a self,
        machine: &'a MachineId,
        tag: &'a Tag,
    ) -> Answer<'a, PointId, PlatformError> {
        Box::pin(within(self.short, async move {
            self.our_machine(machine).await?;
            let point = self.client.machine(machine.as_str()).capture();
            let point = point.name(labels::name("point", tag));
            let point = point.labels(self.labels(tag)).await.map_err(platform)?;
            labels::own_id(point.id.to_string(), PointId::new)
        }))
    }

    fn ready<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.long, async move {
            self.our_point(point).await?;
            let settled = self.client.point(point.as_str()).ready().await;
            let point = settled.map_err(platform)?;
            is_ready(&point.state, point.doubtful.as_deref())
        }))
    }

    fn copy_boot_disk<'a>(
        &'a self,
        point: &'a PointId,
        tag: &'a Tag,
    ) -> Answer<'a, DiskId, PlatformError> {
        Box::pin(within(self.long, self.copy_boot(point, tag)))
    }

    fn remove<'a>(&'a self, point: &'a PointId) -> Answer<'a, (), PlatformError> {
        Box::pin(within(self.short, async move {
            let removed = async {
                self.our_point(point).await?;
                let removed = self.client.point(point.as_str()).remove().await;
                removed.map(|_| ()).map_err(platform)
            };
            or_gone(removed.await)
        }))
    }

    fn list<'a>(&'a self, which: &'a Which) -> Answer<'a, Vec<Seen<PointId>>, PlatformError> {
        Box::pin(within(self.short, async move {
            let asked = labels::asked(&self.mark, which);
            let list = self.client.points().list();
            let list = asked
                .iter()
                .fold(list, |list, (key, value)| list.label(key, value));
            let all = list.await.map_err(platform)?.into_iter();
            let all = all.map(|one| (one.id.to_string(), one.labels));
            labels::seen(&asked, all, PointId::new)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_point_is_not_ready() {
        assert_eq!(is_ready(&PointState::Ready, None), Ok(()));
        let keeping = is_ready(&PointState::Keeping, None);
        assert!(matches!(keeping, Err(PlatformError::NotNow { .. })));
        let why = "no room for its memory".to_owned();
        let failed = is_ready(&PointState::Failed { why }, None);
        assert!(matches!(failed, Err(PlatformError::Refused { .. })));
    }
}
