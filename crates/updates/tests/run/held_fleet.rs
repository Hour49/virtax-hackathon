//! A fleet, with a turnstile before the calls that a test names. So something else can happen before they are done.

use crate::turnstile::Turnstile;
use std::sync::Arc;
use yours_core::Answer;
use yours_core::formats::release::AppSource;
use yours_core::ids::{PointId, ReleaseId};
use yours_core::lease::Lease;
use yours_core::ports::fleet::{
    Fleet, FleetError, FreeRoom, NewBuild, Retire, TestWorld, WorldCopy,
};
use yours_core::serves::{Serves, World};

pub enum Call<'a> {
    CopyWorld,
    Retire(&'a Retire),
}

pub struct HeldFleet<L> {
    pub inner: Arc<dyn Fleet>,
    pub turnstile: Arc<Turnstile<L>>,
    /// What stands at the turnstile for this call. `None`: it does not wait.
    pub waits: fn(&Call<'_>) -> Option<L>,
    /// Happens as soon as this is removed.
    pub removed: Box<dyn Fn(&Retire) + Send + Sync>,
}

impl<L: Clone> HeldFleet<L> {
    async fn pass(&self, call: Call<'_>) {
        if let Some(what) = (self.waits)(&call) {
            self.turnstile.pass(what).await;
        }
    }
}

impl<L: Clone + Send + Sync> Fleet for HeldFleet<L> {
    /// Until it goes on, the fleet does not count the room of this world as taken.
    fn copy_world<'a>(&'a self, copy: &'a WorldCopy) -> Answer<'a, TestWorld, FleetError> {
        Box::pin(async move {
            self.pass(Call::CopyWorld).await;
            self.inner.copy_world(copy).await
        })
    }

    fn retire<'a>(&'a self, what: &'a Retire) -> Answer<'a, (), FleetError> {
        Box::pin(async move {
            self.pass(Call::Retire(what)).await;
            let answer = self.inner.retire(what).await;
            (self.removed)(what);
            answer
        })
    }

    fn build_base<'a>(
        &'a self,
        release: &'a ReleaseId,
        app: &'a AppSource,
        school: &'a PointId,
    ) -> Answer<'a, PointId, FleetError> {
        self.inner.build_base(release, app, school)
    }

    fn workspace<'a>(&'a self, from: &'a PointId) -> Answer<'a, Lease, FleetError> {
        self.inner.workspace(from)
    }

    fn publish<'a>(&'a self, build: &'a NewBuild) -> Answer<'a, PointId, FleetError> {
        self.inner.publish(build)
    }

    fn lease<'a>(&'a self, world: &'a World, serves: &'a Serves) -> Answer<'a, Lease, FleetError> {
        self.inner.lease(world, serves)
    }

    fn free_room(&self) -> Answer<'_, FreeRoom, FleetError> {
        self.inner.free_room()
    }
}
