//! Where a save comes from, and its form ID (spec 03, "Browser protection"; `contracts/class-app-v1`,
//! "Headers and the form ID").

use crate::requests::action;
use crate::stage::{ANA, BEN, HOST, Stage, Tab, play};
use control::router::{GivenBack, OurPage, Show, Typed};
use yours_core::ports::live::AccessChange;
use yours_core::serves::World;
use yours_testkit::build::release;
use yours_testkit::school::School;

fn form_over(typed: &[(&str, &str)]) -> OurPage {
    given_back(GivenBack::FormOver, typed)
}

pub fn given_back(why: GivenBack, typed: &[(&str, &str)]) -> OurPage {
    let typed = typed.iter();
    let typed = typed.map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
    OurPage::GivenBack {
        why,
        typed: Typed(typed.collect()),
    }
}

/// A hostile page of another view knows a form ID and the address, and the browser sends the cookie
/// along. Only the origin tells.
#[test]
fn a_save_from_another_place_is_refused() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let other = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let address = &tab.view.address;
        let origins = [
            None,
            Some("null".to_owned()),
            Some(String::new()),
            Some(format!("https://app.{HOST}")),
            Some(format!("https://{HOST}")),
            Some(format!("https://{}", other.view.address)),
            Some(format!("http://{address}")),
            Some(format!("https://{address}:81")),
            Some(format!("https://{address}.evil.test")),
            Some(format!("https://{address}/")),
            Some(format!("https://evil.test https://{address}")),
        ];
        for origin in &origins {
            let mut request = tab.save("/steps", &format!("_form_id={form}"));
            request.headers_mut().remove("origin");
            if let Some(origin) = origin {
                let origin = origin.parse().unwrap();
                request.headers_mut().insert("origin", origin);
            }
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::Refused, "{origin:?}");
        }
        let mut twice = tab.save("/steps", &format!("_form_id={form}"));
        let evil = "https://evil.test".parse().unwrap();
        twice.headers_mut().append("origin", evil);
        let answer = stage.ask(twice).await;
        assert_eq!(stage.ours(&answer), OurPage::Refused);
        assert_eq!(stage.watch.sent().len(), 1);
        stage.watch.assert_clean();
    });
}

#[test]
fn a_save_has_the_type_of_a_form() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        for kind in [
            None,
            Some("text/plain"),
            Some("multipart/form-data; boundary=x"),
            Some("application/json"),
            Some("application/x-www-form-urlencoded-not"),
        ] {
            let mut request = tab.save("/steps", &format!("_form_id={form}"));
            request.headers_mut().remove("content-type");
            if let Some(kind) = kind {
                let kind = kind.parse().unwrap();
                request.headers_mut().insert("content-type", kind);
            }
            let answer = stage.ask(request).await;
            assert_eq!(stage.ours(&answer), OurPage::Refused, "{kind:?}");
        }
        assert_eq!(stage.watch.sent().len(), 1);
    });
}

/// The person gets back what they typed, as they typed it and without our ID.
#[test]
fn a_form_id_must_be_one_that_this_view_got() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let same_person = stage.opens(ANA, Show::Current).await;
        let ben = stage.opens(BEN, Show::Current).await;
        let form = tab.form().await;
        let foreign = [same_person.form().await, ben.form().await];
        let mut ids = vec![
            String::new(),
            "f".repeat(32),
            form.to_uppercase(),
            format!("{form}0"),
            format!("%20{form}"),
        ];
        ids.retain(|id| *id != form);
        ids.extend(foreign);
        let mut bodies: Vec<String> = ids.iter().map(|id| format!("_form_id={id}&")).collect();
        bodies.push(String::new());
        bodies.push(format!("_form_id={form}&_form_id={form}&"));
        bodies.push(format!("_form_id={form}&%5Fform_id={}&", "f".repeat(32)));
        let before = stage.watch.sent().len();
        for id in bodies {
            let body = format!("{id}text=caf%C3%A9+au+lait%26&day=1&day=2&empty=");
            let answer = tab.post("/steps?_form_id=1", &body).await;
            let typed = [
                ("text", "café au lait&"),
                ("day", "1"),
                ("day", "2"),
                ("empty", ""),
            ];
            assert_eq!(stage.ours(&answer), form_over(&typed), "{body}");
        }
        assert_eq!(stage.watch.sent().len(), before);
        stage.watch.assert_clean();
    });
}

#[test]
fn a_form_works_for_a_day() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let old = tab.form().await;
        stage.clock.pass(3600);
        let newer = tab.form().await;
        assert_ne!(old, newer);
        stage.clock.pass(23 * 3600 - 1);
        assert_eq!(status(&tab, &old).await, 200);
        stage.clock.pass(1);
        let answer = tab.post("/steps", &format!("_form_id={old}&a=b")).await;
        assert_eq!(stage.ours(&answer), form_over(&[("a", "b")]));
        assert_eq!(status(&tab, &newer).await, 200);
        stage.watch.assert_clean();
    });
}

async fn status(tab: &Tab, form: &str) -> u16 {
    let answer = tab.post("/steps", &format!("_form_id={form}")).await;
    answer.status().as_u16()
}

/// A double click. Both are sent as the same action, and the data service counts it once. A page
/// request of its own makes the pass of each.
#[test]
fn the_same_form_sent_twice_is_the_same_action() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let first = format!("_form_id={form}&text=one");
        let edited = format!("_form_id={form}&text=two");
        for (path, body) in [
            ("/steps", &first),
            ("/steps", &first),
            ("/steps", &edited),
            ("/other", &first),
        ] {
            assert_eq!(tab.post(path, body).await.status(), 200);
        }
        let sent = stage.watch.sent().split_off(1);
        let actions: Vec<_> = sent.iter().map(|one| &one.page.pass.action).collect();
        assert_eq!(actions[0].0, action(&form, "/steps", &first));
        assert_eq!(actions[0], actions[1]);
        assert_ne!(actions[0], actions[2]);
        assert_ne!(actions[0], actions[3]);
        // The watch refuses a request ID that comes twice.
        stage.watch.assert_clean();
    });
}

#[test]
fn a_save_of_one_megabyte_is_fine_and_one_byte_more_is_not() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let begin = format!("_form_id={form}&text=");
        let body = format!("{begin}{}", "a".repeat((1 << 20) - begin.len()));
        assert_eq!(tab.post("/steps", &body).await.status(), 200);
        let answer = tab.post("/steps", &format!("{body}a")).await;
        assert_eq!(stage.ours(&answer), OurPage::TooLarge);
        assert_eq!(stage.watch.sent().len(), 2);
        stage.watch.assert_clean();
    });
}

/// It comes a moment after the switch, or after the person moved on in another window. Old forms
/// never go to new code, and nobody loses their text.
#[test]
fn a_form_of_an_old_version_is_given_back() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let body = format!("text=my+homework&_form_id={form}");
        let typed = [("text", "my homework")];
        let updated = given_back(GivenBack::AppUpdated, &typed);
        stage.switch().await;
        let answer = tab.post("/steps", &body).await;
        assert_eq!(stage.ours(&answer), updated);

        // The form is not known on the new address either.
        let new = stage.opens(ANA, Show::Current).await;
        let answer = new.post("/steps", &body).await;
        assert_eq!(stage.ours(&answer), form_over(&typed));

        let form = new.form().await;
        let to = yours_testkit::build::wish("steps");
        stage.change(ANA, AccessChange::MoveTo(to)).await;
        let body = format!("text=my+homework&_form_id={form}");
        let answer = new.post("/steps", &body).await;
        assert_eq!(stage.ours(&answer), updated);
        assert_eq!(stage.watch.sent().len(), 2);
        stage.watch.assert_clean();
    });
}

/// A switch gives everybody a new epoch. If one ever does not, the release alone is enough.
#[test]
fn a_form_of_an_old_release_is_given_back_also_with_the_same_epoch() {
    play(async {
        let stage = Stage::new().await;
        let tab = stage.opens(ANA, Show::Current).await;
        let form = tab.form().await;
        let epoch = stage.epoch(ANA).await;
        let (school, next) = (School::invented(), release("release-2"));
        stage.live.add_world(World::Live, school, next);
        assert_eq!(stage.epoch(ANA).await, epoch);
        let body = format!("_form_id={form}&text=hello");
        let answer = tab.post("/steps", &body).await;
        let updated = given_back(GivenBack::AppUpdated, &[("text", "hello")]);
        assert_eq!(stage.ours(&answer), updated);
        assert_eq!(stage.watch.sent().len(), 1);
    });
}
