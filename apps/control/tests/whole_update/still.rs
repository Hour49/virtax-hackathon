//! How long a container stood still. A point is `docker commit` here, and that holds the container for as long as the
//! disk needs, on a busy computer longer than 15 seconds. On virtax a client of the live database waited 0.18 s at
//! most while a point was taken (13 points, `spikes/live/results/postgres-free.json` and `again/postgres-free.json`).
//! So a page that fails because of such a commit is our stand-in's fault, and says nothing about an update.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The shortest limit of a visitor's page that waits for the live database: the routing's (`request_time` of the
/// router). The session has 15 seconds.
const GIVES_UP: Duration = Duration::from_secs(10);
/// What a visitor gets if the live database does not answer: `Frame::failed`. The pages with 503 ("we are updating",
/// "is starting") are the update's own, so they are never spared.
const NO_DATABASE: (&str, &str) = ("HTTP/1.1 502 ", "Something went wrong on our side");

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

    /// Whether this answer to one request, from its beginning to its end, is counted apart: only if it says that the
    /// database was silent, if one commit held this container for long enough of the request and still did at its end,
    /// and only once in a run. The result is for how long.
    pub fn spares(
        &self,
        container: &str,
        page: &str,
        from: Instant,
        to: Instant,
    ) -> Option<Duration> {
        let (status, title) = NO_DATABASE;
        if !page.starts_with(status) || !page.contains(title) {
            return None;
        }
        let mut seen = self.0.lock().unwrap();
        let its = seen.commits.iter().filter(|one| one.container == container);
        let holds = its.filter(|one| one.ended.is_none_or(|ended| ended >= to));
        let during = holds.map(|one| to.saturating_duration_since(one.began.max(from)));
        let longest = during.max().filter(|longest| *longest >= GIVES_UP)?;
        (!std::mem::replace(&mut seen.has_spared, true)).then_some(longest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = "the live database";
    const SILENT: &str =
        "HTTP/1.1 502 Bad Gateway\r\n\r\n<h1>Something went wrong on our side</h1>";

    /// Commits of a container, each from one second to another, and a request that failed from second 5 to second 25.
    fn spares(commits: &[(&str, u64, Option<u64>)], page: &str) -> Option<u64> {
        let (still, start) = (Still::default(), Instant::now());
        let at = |second| start + Duration::from_secs(second);
        for (container, began, ended) in commits {
            let number = still.begins(container, at(*began));
            if let Some(ended) = ended {
                still.ends(number, at(*ended));
            }
        }
        let spared = still.spares(LIVE, page, at(5), at(25));
        spared.map(|longest| longest.as_secs())
    }

    #[test]
    fn a_page_is_counted_apart_only_if_the_database_stood_still_until_it_failed() {
        assert_eq!(spares(&[(LIVE, 0, Some(40))], SILENT), Some(20));
        assert_eq!(spares(&[(LIVE, 0, None)], SILENT), Some(20));
        assert_eq!(spares(&[(LIVE, 15, Some(25))], SILENT), Some(10));
        for (commits, why) in [
            (vec![], "nothing stood still"),
            (vec![(LIVE, 16, Some(60))], "too short"),
            (vec![(LIVE, 0, Some(20))], "it was over 5 s before"),
            (
                vec![(LIVE, 5, Some(14)), (LIVE, 16, Some(60))],
                "two short ones",
            ),
            (vec![(LIVE, 40, None)], "it began later"),
            (vec![("a copy", 0, Some(60))], "another container"),
        ] {
            assert_eq!(spares(&commits, SILENT), None, "{why}");
        }
    }

    #[test]
    fn a_page_that_says_something_else_is_never_counted_apart() {
        for page in [
            "HTTP/1.1 503 Service Unavailable\r\n\r\n<h1>One moment, we are updating</h1>",
            "HTTP/1.1 503 Service Unavailable\r\n\r\n<h1>Something went wrong on our side</h1>",
            "HTTP/1.1 502 Bad Gateway\r\n\r\n<p>Something went wrong. Please try again.</p>",
        ] {
            assert_eq!(spares(&[(LIVE, 0, None)], page), None, "{page}");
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
        assert_eq!(still.spares(LIVE, SILENT, at(0), at(1)), None);
        assert!(still.spares(LIVE, SILENT, at(1), at(16)).is_some());
        assert_eq!(still.spares(LIVE, SILENT, at(16), at(31)), None);
    }
}
