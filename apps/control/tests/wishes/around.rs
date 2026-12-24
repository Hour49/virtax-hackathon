//! What a page gets from the program (`Around`): who they are, where the app is, and what time it is. The other
//! tests know a page by its heading, so they would not notice that one of these is wrong.

use crate::browser::{MANAGE, Shown, all, people};
use crate::buttons::kept;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, STEPS, Town, reads};
use yours_testkit::build::person;

#[test]
fn the_example_is_for_their_role() {
    play(async {
        let town = Town::new().await;
        for (name, shows) in [
            (BEN, "no wish, a pupil"),
            ("teacher-1", "no wish, a teacher"),
            ("parent-1", "no wish, a parent"),
        ] {
            reads(&town.signs_in(name).await.opens("/").await, shows);
        }
    });
}

/// Only open wishes of other people that are older. Whoever comes later goes behind.
#[test]
fn the_line_counts_who_comes_first() {
    play(async {
        let town = Town::new().await;
        let mut line = Vec::new();
        for (name, words) in [
            (ANA, CLOCK),
            ("teacher-1", STEPS),
            ("parent-1", CLOCK),
            (BEN, STEPS),
        ] {
            let mut who = town.signs_in(name).await;
            let form = who.opens("/").await;
            who.sends(&form, words).await;
            line.push(who);
        }
        reads(&line[1].opens("/").await, "in line, one before it");
        reads(&line[3].opens("/").await, "in line, more before it");
    });
}

/// It says who they are, and it is the way back to the app, also from a question or from a form that didn't fit.
#[test]
fn every_page_has_the_bar() {
    play(async {
        let town = Town::new().await;
        let mut ben = town.signs_in(BEN).await;
        let session = ben.browser.session(MANAGE).await.unwrap();
        let who = people().into_iter().find(|one| one.id == person(BEN));
        let who = who.unwrap().name;
        // The browser has a frame of its own, which writes the name in another way.
        let links = |html: &str| all(html, "header a", "href");
        let has_bar = |page: &Shown, of: &[&str]| {
            let has = links(&page.html);
            let bar = |path: &&str| links(&town.ours.frame.manage_bar(&session, path));
            assert!(of.iter().any(|path| bar(path) == has), "{of:?}: {has:?}");
            assert!(page.text().contains(&who), "{of:?}: {}", page.text());
        };
        let form = ben.opens("/").await;
        has_bar(&form, &["/"]);
        // It is the first page again, at another address.
        let too_long = ben.sends(&form, &STEPS.repeat(1_000)).await;
        has_bar(&too_long, &["/", "/wish"]);
        ben.sends(&form, STEPS).await;
        town.builds().await;
        for path in ["/", "/trial/yes", "/trial/no"] {
            has_bar(&ben.opens(path).await, &[path]);
        }
    });
}

#[test]
fn the_links_lead_to_the_app_and_to_the_trial() {
    play(async {
        let (town, mut ben) = kept().await;
        let own = ben.opens("/").await;
        reads(&own, "their own app");
        reads(&ben.chooses(&own, "main").await, "the normal app");

        let form = ben.opens("/").await;
        ben.sends(&form, STEPS).await;
        town.builds().await;
        let trial = town.ours.frame.try_address();
        for path in ["/", "/trial/yes", "/trial/no"] {
            let page = ben.opens(path).await;
            let links = page.all("main a[href^=\"https:\"]", "href");
            assert_eq!(links, [&*trial], "{path}");
        }
    });
}
