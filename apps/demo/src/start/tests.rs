//! What `tests/start` has no way to see: two ends, and the address itself.

use super::*;
use crate::docker::Ways;
use std::future::pending;
use std::path::Path;
use std::pin::pin;
use std::sync::Mutex;
use yours_core::Answer;

/// Docker says yes to everything until its first container. Then it is gone, also for whoever wants to clean up.
#[derive(Default)]
struct Dying {
    is_gone: Mutex<bool>,
}

impl Dying {
    fn answers<T: Send + 'static>(&self, what: T) -> Answer<'_, T, DockerError> {
        let is_gone = *self.is_gone.lock().unwrap();
        let why = "Docker is gone".to_owned();
        Box::pin(async move {
            if is_gone {
                Err(DockerError::Failed { why })
            } else {
                Ok(what)
            }
        })
    }
}

impl Docker for Dying {
    fn version(&self) -> Answer<'_, String, DockerError> {
        self.answers("1".to_owned())
    }

    fn build<'a>(&'a self, _: &'a Path) -> Answer<'a, Image, DockerError> {
        self.answers(Image("app".to_owned()))
    }

    fn start<'a>(&'a self, _: &'a NewContainer) -> Answer<'a, Ways, DockerError> {
        *self.is_gone.lock().unwrap() = true;
        let why = "Docker is gone".to_owned();
        Box::pin(async { Err(DockerError::Failed { why }) })
    }

    fn labelled(&self) -> Answer<'_, Vec<Thing>, DockerError> {
        self.answers(vec![])
    }

    fn remove<'a>(&'a self, _: &'a Thing) -> Answer<'a, (), DockerError> {
        self.answers(())
    }
}

const THIS: Run = Run {
    process: 47,
    started: 11,
};

fn settings(check: bool) -> Settings {
    Settings {
        run: THIS,
        port: 0,
        check,
        app: concat!(env!("CARGO_MANIFEST_DIR"), "/../../guests/class-app").into(),
        system: "linux",
        free_memory: Some(LEAST_MEMORY),
        recorded: vec![],
        owner_checks: vec![],
        most_new: crate::MOST_NEW,
    }
}

/// Whoever is in the same network must not get to the demo: there is no password, and one version is hostile.
#[tokio::test]
async fn only_this_computer_reaches_the_visitors_address() {
    let mut demo = Demo {
        settings: settings(false),
        docker: Arc::new(Dying::default()),
        says: &mut Vec::new(),
        stop: Stop(pin!(pending())),
        began: Vec::new(),
    };
    let Ok(door) = demo.looks_at_the_computer().await else {
        panic!("it has no address");
    };
    let address = door.local_addr().unwrap();
    assert!(address.ip().is_loopback(), "{address}");
}

/// CI must not read "all is well" from a check that nobody has finished.
#[tokio::test]
async fn a_check_that_is_ended_early_is_no_good_end() {
    let ends = async |check| {
        let docker = Arc::new(Dying::default());
        run(settings(check), docker, &mut Vec::new(), ready(())).await
    };
    assert!(matches!(ends(true).await, Err(Failed::EndedEarly)));
    assert!(ends(false).await.is_ok(), "somebody has seen enough");
}

#[tokio::test]
async fn when_docker_is_gone_all_that_we_began_counts_as_left() {
    let docker = Arc::new(Dying::default());
    let why = run(settings(false), docker, &mut Vec::new(), pending()).await;
    let Err(Failed::Left { left, after }) = why else {
        panic!("{why:?}");
    };
    let container = Thing {
        id: "yours-demo-47-11-normal-app".to_owned(),
        run: THIS,
    };
    assert_eq!(left, [container]);
    let after = after.map(|why| *why);
    assert!(
        matches!(
            after,
            Some(Failed::Docker {
                step: Step::Versions,
                ..
            })
        ),
        "{after:?}"
    );
}
