//! The Home of the class app has places too (spec 12, part 2). Their names are only for this, and the AI never hears of the list.

use crate::BEN;
use crate::author::{Author, WISH};
use crate::place::panel;
use crate::town::{Story, Town};
use scraper::{Html, Selector};
use std::time::Duration;
use tokio::time::sleep;
use yours_testkit::updates::FakeReleases;

/// What `pages/home.php` of both releases writes for a pupil, without its style.
const HOME: &str = r#"<nav><a href="/">Home</a> <a href="/assignments">Assignments</a> <a href="/messages">Messages</a></nav>
<h1>Hello, Dorian.</h1>
<section><p>6</p><h2>Assignments to view</h2></section>
<section><p>1</p><h2>Messages to read</h2></section>
<section><h2>Your classes</h2><ul><li><a href="/assignments?class=7a">Class 7a</a></li></ul></section>
"#;
const VOCABULARY: &str = include_str!("../../../../contracts/check/app-names.json");

/// Red without our second list: then only the menu has names. And a wish without a place asks the AI as before, to the letter.
#[tokio::test(start_paused = true)]
async fn the_home_of_the_class_app_has_places_and_the_ai_hears_no_name_of_them() {
    let town = Town::of(Story {
        author: Author::new(Duration::from_secs(25)),
        home: HOME,
        releases: FakeReleases::default(),
    });
    let town = town.await;
    let mut ben = town.signs_in(BEN).await;
    let (_, inside) = ben.opens_the_app().await;
    let list = panel(&mut ben, &inside, "&list").await;
    let page = Html::parse_document(&list.html);
    let links = Selector::parse("section.wish a[href*=\"place=\"]").unwrap();
    let names: Vec<String> = page
        .select(&links)
        .map(|link| link.text().collect())
        .collect();
    let all = [
        "Assignments",
        "Messages",
        "Assignments to view",
        "Messages to read",
        "Your classes",
    ];
    assert_eq!(names, all);

    let write = panel(&mut ben, &inside, "").await;
    ben.browser
        .presses(&write, "Send", &[("words", WISH)])
        .await;
    let is_asked = || {
        town.author
            .model
            .asked()
            .iter()
            .any(|one| one.prompt == "wish-check")
    };
    for _ in 0..100 {
        if !is_asked() {
            sleep(Duration::from_secs(10)).await;
        }
    }
    let asked = town.author.model.asked();
    assert_eq!(town.wish().await.words.as_str(), WISH);
    let check = asked.iter().find(|one| one.prompt == "wish-check").unwrap();
    assert!(check.input.contains(VOCABULARY.trim()), "{}", check.input);
    for one in &asked {
        // The page itself is a file of the app, and the AI reads those.
        let ours = one.input.replace(HOME, "");
        for name in [
            "Assignments to view",
            "Messages to read",
            "Your classes",
            "\"Status\"",
        ] {
            assert!(!ours.contains(name), "{}: {name}", one.prompt);
        }
    }
}
