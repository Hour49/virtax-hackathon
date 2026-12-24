//! Ana's and Ben's own versions on a real fleet, for the programs that run on virtax.

use crate::scenes::{ANA, BEN, session_key};
use control::wiring::live::Live;
use control::wiring::system::SystemClock;
use std::time::Instant;
use yours_core::formats::change::{FilePath, SourceFile};
use yours_core::ids::PointId;
use yours_core::ports::fleet::{Fleet, NewBuild};
use yours_core::ports::ledger::Ledger;
use yours_core::ports::live::{AccessChange, LiveStore, Session};
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;
use yours_core::serves::{Serves, World};
use yours_testkit::build::{built, person, version, wish};

/// Both versions are the class app with this one file.
const PAGE: &[u8] = include_bytes!("../../../../guests/hostile/minimal/pages/hostile.php");

/// Ana uses `hostile` and Ben `steps`, each in a fork of their own that already runs.
pub async fn put_in(live: &Live, base: &PointId) {
    for (name, id) in [(ANA, "hostile"), (BEN, "steps")] {
        let build = NewBuild {
            version: version(id),
            parent: base.clone(),
            files: vec![SourceFile {
                path: FilePath::new("pages/hostile.php").unwrap(),
                content: PAGE.to_vec(),
            }],
        };
        let mut record = built(id);
        let point = live.fleet.publish(&build).await.unwrap();
        record.build.as_mut().unwrap().clean_point = point;
        live.ledger.save_version(&record).await.unwrap();
        starts(live, name, id).await;
    }
}

async fn starts(live: &Live, name: &str, id: &str) {
    let (person, now) = (person(name), SystemClock.now());
    let change = AccessChange::MoveTo(wish(id));
    let row = live
        .store
        .change_access(&World::Live, &person, &change, now)
        .await;
    let session = Session {
        key: Secret::new(session_key(name)),
        person: person.clone(),
        until: now.plus(3600),
    };
    live.store.add_session(&session).await.unwrap();
    let serves = Serves::Private {
        version: version(id),
        person,
        epoch: row.unwrap().epoch(),
    };
    let since = Instant::now();
    let lease = live.fleet.lease(&World::Live, &serves).await.unwrap();
    drop(lease);
    println!("        {name} has a fork after {:?}", since.elapsed());
}
