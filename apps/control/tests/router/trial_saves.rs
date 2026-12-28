//! What somebody reads in a trial when the app can't say it (spec 02, "What a trial may save").

use crate::stage::{ANA, Plan, Stage, all, hello, html, play, text};
use control::frame::Pages;
use control::router::{OurPage, Saves, Show};
use std::sync::Arc;
use yours_core::ports::guest::DialError;

/// The app heard only "refused", or it doesn't look at the answer at all.
#[test]
fn a_save_that_the_trial_refused_has_our_page_and_not_the_apps() {
    play(async {
        let stage = Stage::new().await;
        stage.tries(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Trial).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        let ours = OurPage::NotInATrial {
            typed: hello().unwrap(),
        };
        let mut moves_on = html(303, "");
        let next = ("location".to_owned(), "/saved".to_owned());
        moves_on.headers.push(next);
        for page in [html(200, "Saved!"), moves_on, html(403, "Not allowed.")] {
            stage.watch.plan("/save", Plan::Page(page));
            let before = stage.watch.sent().len();
            stage.watch.saves_are(Saves::NotInATrial);
            let answer = tab.post("/save", &body).await;
            assert_eq!(stage.ours(&answer), ours);
            assert_eq!(answer.status(), 409);
            assert!(all(&answer, "location").is_empty());
            assert_eq!(stage.watch.sent().len(), before + 1);
        }
        stage.watch.assert_clean();
    });
}

/// A version can break over the refusal, or never answer. Each of its saves is certain then, so "we don't
/// know whether this was saved" would be wrong.
#[test]
fn a_version_that_breaks_over_the_refusal_has_the_same_page() {
    play(async {
        let stage = Stage::new().await;
        stage.tries(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Trial).await;
        let body = format!("_form_id={}&text=hello", tab.form().await);
        stage.watch.saves_are(Saves::NotInATrial);
        for plan in [Plan::Page(html(500, "an uncaught refusal")), Plan::Never] {
            stage.watch.plan("/save", plan);
            let ours = OurPage::NotInATrial {
                typed: hello().unwrap(),
            };
            assert_eq!(stage.ours(&tab.post("/save", &body).await), ours);
        }
        stage.watch.assert_clean();
    });
}

/// `"` becomes `&quot;`, so the text doesn't come back. The page for what is too large says that nothing was saved, and
/// here something can be.
#[test]
fn a_text_that_gets_too_long_is_left_out_and_the_page_stays_the_same() {
    play(async {
        let mut stage = Stage::new().await;
        stage
            .restart_with(|_, outside| outside.pages = Arc::new(Pages))
            .await;
        stage.tries(ANA, "steps").await;
        let tab = stage.opens(ANA, Show::Trial).await;
        let begin = format!("_form_id={}&text=", tab.form().await);
        stage.watch.saves_are(Saves::NotInATrial);
        for (hostile, is_shown) in [("a", true), ("\"", false)] {
            let body = begin.clone() + &hostile.repeat((1 << 20) - begin.len());
            let answer = tab.post("/save", &body).await;
            assert_eq!(answer.status(), 409, "{hostile}");
            let says = text(&answer);
            assert!(says.contains("This is only a trial"), "{hostile}");
            assert_eq!(says.contains("What you typed"), is_shown, "{hostile}");
        }
    });
}

/// The bar of a trial has no link "The normal app", and nobody has to go there: their own app is as it was. The same
/// version offers it when it is their app.
#[test]
fn a_page_that_fails_in_a_trial_names_no_link_that_is_not_there() {
    let broken = [
        Plan::Page(html(500, "what went wrong inside")),
        Plan::Never,
        Plan::Fails(DialError::NotReached {
            why: "a planned failure".to_owned(),
        }),
    ];
    play(async {
        let stage = Stage::new().await;
        for show in [Show::Trial, Show::Current] {
            match show {
                Show::Trial => stage.tries(ANA, "steps").await,
                Show::Current | Show::NormalApp => stage.moves_to(ANA, "steps").await,
            };
            let tab = stage.opens(ANA, show).await;
            let failed = |typed| OurPage::Failed {
                offers_normal_app: show == Show::Current,
                typed,
            };
            for plan in &broken {
                stage.watch.plan("/broken", plan.clone());
                assert_eq!(stage.ours(&tab.get("/broken").await), failed(None));
            }
            // The last plan reached no machine, so nothing was sent.
            let body = format!("_form_id={}&text=hello", tab.form().await);
            let answer = tab.post("/broken", &body).await;
            assert_eq!(stage.ours(&answer), failed(hello()));
        }
        stage.watch.assert_clean();
    });
}
