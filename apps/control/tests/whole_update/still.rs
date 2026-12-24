//! How long a container stood still. A point is `docker commit` here, and that holds the container for as long as the
//! disk needs, on a busy computer longer than 15 seconds. On virtax a client of the live database waited 0.18 s at
//! most while a point was taken (13 points, `spikes/live/results/postgres-free.json` and `again/postgres-free.json`).
//! So a page that fails because of such a commit is our stand-in's fault, and says nothing about an update.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The shortest limit of a visitor's page that waits for the live database: the routing's (`request_time` of the
/// router). The session has 15 seconds.
const GIVES_UP: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Seen {
    commits: Vec<Commit>,
    has_spared: bool,
}

struct Commit {
    container: String,
    began: Instant,
    /// `None`: it still goes on.
    ended: Option<Instant>,
}

#[derive(Default)]
pub struct Still(Mutex<Seen>);

impl Still {
    /// Whoever waits for a point can give up. Docker goes on all the same, and the container stands still until the
    /// end, so this does not end with them.
    pub async fn during<T: Send + 'static>(
        self: &Arc<Self>,
        container: &str,
        commit: impl Future<Output = T> + Send + 'static,
    ) -> T {
        let (still, number) = (self.clone(), self.begins(container, Instant::now()));
        let commit = tokio::spawn(async move {
            let done = commit.await;
            still.ends(number, Instant::now());
            done
        });
        commit.await.unwrap()
    }

    fn begins(&self, container: &str, began: Instant) -> usize {
        let commits = &mut self.0.lock().unwrap().commits;
        commits.push(Commit {
            container: container.to_owned(),
            began,
            ended: None,
        });
        commits.len() - 1
    }

    fn ends(&self, number: usize, ended: Instant) {
        self.0.lock().unwrap().commits[number].ended = Some(ended);
    }

    /// Whether the page that failed between these two moments is counted apart: only if one commit held this container
    /// long enough during the page itself, and only one page in a run. The answer is for how long.
    pub fn spares(&self, container: &str, from: Instant, to: Instant) -> Option<Duration> {
        let mut seen = self.0.lock().unwrap();
        let its = seen.commits.iter().filter(|one| one.container == container);
        let during = its.map(|one| {
            let ended = one.ended.unwrap_or(to).min(to);
            ended.saturating_duration_since(one.began.max(from))
        });
        let longest = during.max().filter(|longest| *longest >= GIVES_UP)?;
        (!std::mem::replace(&mut seen.has_spared, true)).then_some(longest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = "the live database";

    /// Commits of a container, each from one second to another, and a page that failed between two of them.
    fn spares(commits: &[(&str, u64, Option<u64>)], page: (u64, u64)) -> Option<u64> {
        let (still, start) = (Still::default(), Instant::now());
        let at = |second| start + Duration::from_secs(second);
        for (container, began, ended) in commits {
            let number = still.begins(container, at(*began));
            if let Some(ended) = ended {
                still.ends(number, at(*ended));
            }
        }
        let spared = still.spares(LIVE, at(page.0), at(page.1));
        spared.map(|longest| longest.as_secs())
    }

    #[test]
    fn a_page_is_counted_apart_only_if_the_database_stood_still_long_enough_during_it() {
        assert_eq!(spares(&[(LIVE, 5, Some(40))], (10, 25)), Some(15));
        assert_eq!(spares(&[(LIVE, 5, None)], (10, 25)), Some(15));
        assert_eq!(spares(&[(LIVE, 10, Some(20))], (5, 21)), Some(10));
        for (commits, why) in [
            (vec![], "nothing stood still"),
            (vec![(LIVE, 10, Some(19))], "too short"),
            (vec![(LIVE, 0, Some(14))], "mostly before the page"),
            (vec![(LIVE, 20, Some(60))], "mostly after it"),
            (
                vec![(LIVE, 5, Some(11)), (LIVE, 15, Some(24))],
                "two short ones",
            ),
            (vec![(LIVE, 40, None)], "it began later"),
            (vec![("a copy", 0, Some(60))], "another container"),
        ] {
            assert_eq!(spares(&commits, (5, 25)), None, "{why}");
        }
    }

    #[tokio::test]
    async fn a_commit_that_nobody_waits_for_any_more_still_gets_its_end() {
        let still = Arc::<Still>::default();
        let (ends, commit) = tokio::sync::oneshot::channel::<()>();
        let mut waits = Box::pin(still.during(LIVE, commit));
        assert!(
            std::future::poll_fn(|context| std::task::Poll::Ready(waits.as_mut().poll(context)))
                .await
                .is_pending()
        );
        drop(waits);
        let has_ended = || still.0.lock().unwrap().commits[0].ended.is_some();
        assert!(!has_ended());
        ends.send(()).unwrap();
        while !has_ended() {
            tokio::task::yield_now().await;
        }
    }

    #[test]
    fn only_one_page_in_a_run_is_counted_apart() {
        let (still, start) = (Still::default(), Instant::now());
        let at = |second| start + Duration::from_secs(second);
        still.begins(LIVE, at(0));
        assert_eq!(still.spares(LIVE, at(0), at(1)), None);
        assert!(still.spares(LIVE, at(1), at(16)).is_some());
        assert_eq!(still.spares(LIVE, at(16), at(31)), None);
    }
}
