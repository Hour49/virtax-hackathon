//! A read has 1.5 seconds at the data endpoint, and the router hears of it (spec 02). Tokio's clock stands
//! still and jumps, so these seconds take no time.

use crate::data::assert_refused;
use crate::held::Held;
use crate::stage::{Classroom, MESSAGE, classroom, classroom_on};
use control::router::{Ended, OpenPage, Passes, Saves};
use control::shell::site::Site;
use http::Method;
use std::time::Duration;
use tokio::time::{Instant, timeout};
use yours_core::ids::{FormId, RequestId};
use yours_core::ports::live::LiveStore;
use yours_testkit::build::Visitor;

const LIMIT: Duration = Duration::from_millis(1500);

/// The database stands still.
fn stalled() -> Classroom {
    classroom_on("pupil-1", |live| Held::new(&live, true))
}

fn page() -> RequestId {
    RequestId::new("request-1").unwrap()
}

/// The doorman waits 2 seconds. We have to be the first to give up, or nobody knows why.
#[tokio::test(start_paused = true)]
async fn a_read_is_refused_after_a_second_and_a_half_and_the_router_hears_why() {
    let room = stalled();
    let began = Instant::now();
    let read = room.endpoint.answer(room.read("/v1/me"));
    let Ok(answer) = timeout(Duration::from_secs(60), read).await else {
        panic!("the read was never given up");
    };
    assert_eq!(began.elapsed(), LIMIT);
    assert_refused(&answer, "a read that took too long");
    let ended = Ended {
        saves: Saves::Known,
        data_took_too_long: true,
    };
    assert_eq!(Passes::close(&*room.access, &page()), ended);
}

#[tokio::test(start_paused = true)]
async fn a_save_is_not_given_up() {
    let room = stalled();
    let save = room.save(Method::POST, "/v1/messages", MESSAGE);
    let save = room.endpoint.answer(save);
    assert!(timeout(Duration::from_secs(14), save).await.is_err());
    let ended = Ended {
        saves: Saves::Uncertain,
        data_took_too_long: false,
    };
    assert_eq!(Passes::close(&*room.access, &page()), ended);
}

#[test]
fn a_page_whose_data_was_in_time_says_so() {
    let room = classroom("pupil-1");
    assert_eq!(room.send(room.read("/v1/me")).status(), 200);
    let ended = Ended {
        saves: Saves::Known,
        data_took_too_long: false,
    };
    assert_eq!(Passes::close(&*room.access, &page()), ended);
}

/// From the router's page view to the store. A repeat of ours is safe only because of this.
#[test]
fn a_page_that_the_router_opened_as_a_view_can_not_save() {
    let mut room = classroom("pupil-1");
    let family = "family-steps";
    let mut pass = Visitor::new("pupil-1")
        .on("version-steps", family, yours_testkit::build::epoch(2))
        .pass();
    pass.request = RequestId::new("request-view").unwrap();
    let view = OpenPage {
        pass,
        form: None,
        may_write: false,
    };
    let wire = Passes::open(&*room.access, &view).unwrap();
    room.pass = wire.expose().clone();
    let record = format!("/v1/extras/{family}/one");
    let count = || {
        let read = yours_core::formats::class_app_v1::Read::Messages { about_pupil: None };
        let now = yours_testkit::build::school_time();
        let from = room.visitor.arrive();
        let seen = room.live.read(&from, &read, now);
        yours_testkit::run(seen).unwrap()["items"].clone()
    };
    let before = count();
    for form in ["b".repeat(32), "c".repeat(32)] {
        let form = FormId::new(form).unwrap();
        for (method, target, body) in [
            (Method::POST, "/v1/messages", MESSAGE),
            (Method::PUT, record.as_str(), r#"{"value":true}"#),
            (Method::DELETE, record.as_str(), ""),
        ] {
            let mut save = room.save(method, target, body);
            let form = form.as_str().parse().unwrap();
            save.headers_mut().insert("x-app-form-id", form);
            assert_refused(&room.send(save), target);
        }
    }
    assert_eq!(count(), before);
    assert_eq!(room.send(room.read("/v1/me")).status(), 200);
}
