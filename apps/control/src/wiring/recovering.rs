//! Ends a copy or a switch that an earlier run left in the middle.

use crate::shell::work::{Stop, Work, WorkError};
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use yours_core::Answer;
use yours_updates::copy::{Copier, Recovered};
use yours_updates::switch::{Ended, Switcher};

/// The first pass is before anybody comes. If something is not over then, the pages stay closed as
/// long as they have to, and this goes on until it is.
pub struct Recovering {
    pub copier: Arc<Copier>,
    pub switcher: Arc<Switcher>,
}

impl Recovering {
    /// A guess. Each pass asks virtax and the live database again.
    pub const EVERY: Duration = Duration::from_secs(60);

    /// `true`: nothing is cut off any more. The copy goes first, because it only lets people save
    /// again. The switch lets the pages in when it is over.
    pub async fn pass(&self) -> bool {
        let copy = match self.copier.recover().await {
            Ok(Recovered::Nothing | Recovered::Ended) => true,
            Ok(Recovered::NotOver { step, why }) => {
                tracing::error!(step, %why, "a copy is not over");
                false
            }
            Err(error) => {
                tracing::error!(%error, "a copy is not over");
                false
            }
        };
        let switch = match self.switcher.recover().await {
            Ok(None | Some(Ended::NewRelease | Ended::OldRelease { .. })) => true,
            Ok(Some(Ended::NotOver { step, why })) => {
                tracing::error!(step, %why, "a switch is not over");
                false
            }
            Err(error) => {
                tracing::error!(%error, "a switch is not over");
                false
            }
        };
        copy && switch
    }
}

impl Work for Recovering {
    fn name(&self) -> &'static str {
        "recovering"
    }

    fn run<'a>(&'a self, mut stop: Stop) -> Answer<'a, (), WorkError> {
        Box::pin(async move {
            loop {
                tokio::select! {
                    biased;
                    () = stop.asked() => return Ok(()),
                    () = sleep(Self::EVERY) => {}
                }
                if self.pass().await {
                    return Ok(());
                }
            }
        })
    }
}
