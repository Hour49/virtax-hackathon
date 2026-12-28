//! Ana offers her change, an owner opens it, and Ben uses it too: in the program, with the buttons that stand on the pages.
//! "teacher-1" and "teacher-2" own the app. The first test is about the first rule.

use crate::browser::{APP, MANAGE, Shown, TRY, all};
use crate::elsewhere::FROM_ELSEWHERE;
use crate::stage::{ANA, BEN, play};
use crate::town::{CLOCK, Person, STEPS, Town, fields};
use control::frame::FORM_ID;
use control::manage::shared::{
    BUILD, Deed, EPOCH, FAMILY, OPEN, OTHERS, SHARE, SHARING, STOP, TAKE_BACK, TRY as TRY_IT,
    VERSION,
};
use yours_core::access::Role;
use yours_core::ids::VersionId;
use yours_core::ports::ledger::Ledger;
use yours_core::serves::{AppVersion, World};
use yours_core::version::Sharing;
use yours_testkit::build::person;

const OWNER: &str = "teacher-1";
const YES: &str = "/trial/yes";
const NO: &str = "/trial/no";

struct Shared {
    town: Town,
    ana: Person,
    version: VersionId,
}

/// Ana wished for `STEPS` and keeps it.
async fn kept() -> Shared {
    let town = Town::owned_by(&[OWNER, "teacher-2"], |_| {}).await;
    let mut ana = town.signs_in(ANA).await;
    let page = ana.opens("/").await;
    ana.sends(&page, STEPS).await;
    town.builds().await;
    let page = ana.opens(YES).await;
    ana.presses(&page, YES).await;
    let version = town.made().await[0].id.clone();
    assert_eq!(*town.row(ANA).await.version(), wish(&version));
    Shared { town, ana, version }
}

fn wish(version: &VersionId) -> AppVersion {
    AppVersion::Wish(version.clone())
}

/// The page is there. Until it is built, this is where a test ends.
#[track_caller]
fn is_there(page: &Shown) {
    assert_eq!(page.status, 200, "spec 13 is not built: {}", page.html);
}

fn has_button(page: &Shown, action: &str) -> bool {
    let form = format!("form[action=\"{action}\"][method=\"post\"]");
    !page.all(&form, "action").is_empty()
}

impl Shared {
    /// Ana sees first what others will see, and then says yes.
    async fn offers(&mut self) {
        let question = self
            .ana
            .opens(&format!("{SHARE}?{VERSION}={}", self.version))
            .await;
        is_there(&question);
        let text = question.text();
        assert!(text.contains(STEPS), "{text}");
        assert!(text.contains("your name and this sentence"), "{text}");
        is_there(&self.ana.presses(&question, SHARE).await);
    }

    async fn owner_opens(&mut self) {
        let mut owner = self.town.signs_in(OWNER).await;
        let page = owner.opens(SHARING).await;
        is_there(&page);
        is_there(&owner.presses(&page, OPEN).await);
    }

    async fn opened() -> Self {
        let mut shared = kept().await;
        shared.offers().await;
        shared.owner_opens().await;
        shared
    }

    /// Ben tries it, and the page asks if they want to keep it.
    async fn ben_tries(&self) -> (Person, Shown) {
        let mut ben = self.town.signs_in(BEN).await;
        let page = ben.opens(OTHERS).await;
        is_there(&page);
        ben.presses(&page, TRY_IT).await;
        let question = ben.opens(YES).await;
        is_there(&question);
        (ben, question)
    }

    async fn ben_joins(&self) -> Person {
        let (mut ben, question) = self.ben_tries().await;
        ben.presses(&question, YES).await;
        assert_eq!(*self.town.row(BEN).await.version(), wish(&self.version));
        ben
    }

    /// Somebody makes the form for this deed up. **Its field is right,** because it follows from their own session.
    async fn made_up(
        &self,
        who: &mut Person,
        action: &str,
        deed: Deed<'_>,
        more: &[(&str, &str)],
    ) -> Shown {
        let session = who.browser.session(MANAGE).await.unwrap();
        let field = self.town.ours.frame.deed_field(&session, &deed.to_string());
        let form = all(&field, "input", "value").remove(0);
        let mut fields = vec![(FORM_ID, form.as_str())];
        fields.extend(more);
        who.browser
            .send(who.browser.post(MANAGE, action, &fields))
            .await
    }

    async fn gets_the_role(&self, name: &str, role: Role) {
        let change = |school: &mut yours_testkit::school::School| {
            let mut people = school.people.iter_mut();
            people.find(|one| one.id == person(name)).unwrap().role = role;
        };
        let live = &self.town.stage().live;
        live.change_school(&World::Live, change).unwrap();
    }
}

/// **Rule 1: a pupil's change is never for a teacher or a parent.** Not on a page, and not for somebody who makes the request
/// up. The teacher even owns the app and has opened it for others.
#[test]
fn a_teacher_gets_a_pupils_change_by_no_request() {
    play(async {
        let shared = Shared::opened().await;
        let id = shared.version.as_str();
        // For Ben the same requests work. So what stops the others is who they are.
        let mut ben = shared.town.signs_in(BEN).await;
        let page = ben.opens(OTHERS).await;
        assert!(page.text().contains(STEPS), "{}", page.text());
        assert!(has_button(&page, TRY_IT));

        for name in [OWNER, "teacher-2", "parent-1"] {
            let mut who = shared.town.signs_in(name).await;
            let page = who.opens(OTHERS).await;
            is_there(&page);
            assert!(!page.html.contains(STEPS), "{name}");
            assert!(!page.html.contains(id), "{name}");
            assert!(!has_button(&page, TRY_IT), "{name}");

            // The start. They learn no more than about a version that isn't there.
            let before = shared.town.rows().await;
            let nobodys = VersionId::new("nobodys").unwrap();
            let mut answers = Vec::new();
            for version in [&shared.version, &nobodys] {
                let more = [(VERSION, version.as_str())];
                let try_it = Deed::Try(version);
                let page = shared.made_up(&mut who, TRY_IT, try_it, &more).await;
                answers.push((page.status, page.text()));
            }
            assert_eq!(answers[0].0, 404, "{name}");
            assert_eq!(answers[0], answers[1], "{name}");
            assert_eq!(shared.town.rows().await, before, "{name}");

            // The yes, with a trial that they should never have had.
            let epoch = shared.town.stage().tries(name, id).await;
            let before = shared.town.rows().await;
            let number = u64::from(epoch).to_string();
            let more = [(VERSION, id), (EPOCH, number.as_str())];
            let yes = Deed::Yes(&shared.version, epoch);
            let page = shared.made_up(&mut who, YES, yes, &more).await;
            assert_ne!(page.status, 200, "{name}");
            assert_eq!(shared.town.rows().await, before, "{name}");
        }
        // The very same way brings Ben there.
        let more = [(VERSION, id)];
        let try_it = Deed::Try(&shared.version);
        shared.made_up(&mut ben, TRY_IT, try_it, &more).await;
        let epoch = shared.town.row(BEN).await.stored_trial().unwrap().epoch;
        let number = u64::from(epoch).to_string();
        let more = [(VERSION, id), (EPOCH, number.as_str())];
        let yes = Deed::Yes(&shared.version, epoch);
        shared.made_up(&mut ben, YES, yes, &more).await;
        assert_eq!(*shared.town.row(BEN).await.version(), wish(&shared.version));
    });
}

/// Going back is a way in, too. Ben joined as a pupil and is a teacher now.
#[test]
fn whoever_has_another_role_now_finds_no_way_back() {
    play(async {
        let shared = Shared::opened().await;
        let mut ben = shared.ben_joins().await;
        let page = ben.opens("/?app").await;
        ben.chooses(&page, "main").await;
        // While Ben is a pupil, the way back is there.
        let with_way = ben.opens("/?app").await;
        let way_back = fields(&with_way, "/use", Some(shared.version.as_str()));

        shared.gets_the_role(BEN, Role::Teacher).await;
        let page = ben.opens("/?app").await;
        assert!(!page.html.contains(shared.version.as_str()));
        // And the button of the old page finds nothing.
        let before = shared.town.rows().await;
        let page = ben.browser.send(ben.form("/use", &way_back)).await;
        assert_eq!(page.status, 404, "{}", page.html);
        assert_eq!(shared.town.rows().await, before);

        shared.gets_the_role(BEN, Role::Pupil).await;
        ben.chooses(&with_way, shared.version.as_str()).await;
        assert_eq!(*shared.town.row(BEN).await.version(), wish(&shared.version));
    });
}

#[test]
fn the_whole_way_with_what_each_of_them_reads() {
    play(async {
        let mut shared = kept().await;
        // From "My wishes", outside of <main>, so that the pages of today stay as they are.
        let page = shared.ana.opens("/").await;
        let links = page.all("aside a", "href");
        assert!(links.iter().any(|link| link == OTHERS), "{links:?}");
        shared.offers().await;
        let mut ben = shared.town.signs_in(BEN).await;
        let page = ben.opens(OTHERS).await;
        is_there(&page);
        assert!(!has_button(&page, TRY_IT), "the owner has not answered");

        shared.owner_opens().await;
        let page = ben.opens(OTHERS).await;
        let text = page.text();
        for part in [
            "Use it too?",
            "Ana Mără made this:",
            STEPS,
            "It sees what you see here.",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        ben.presses(&page, TRY_IT).await;
        let trial = ben.browser.open(TRY, "/").await;
        assert_eq!(trial.status, 200);
        assert!(
            trial.text().contains("Ana Mără wished for"),
            "{}",
            trial.text()
        );
        assert!(!trial.text().contains("Your wish"), "{}", trial.text());

        let question = ben.opens(YES).await;
        let text = question.text();
        for part in [
            "Ana Mără wished for",
            STEPS,
            "It sees what you see here.",
            "From then on it can save and send in your name.",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert_eq!(*shared.town.row(BEN).await.version(), AppVersion::Main);
        ben.presses(&question, YES).await;
        assert_eq!(*shared.town.row(BEN).await.version(), wish(&shared.version));

        // Our bar says whose it is. The app can't write in there.
        let app = ben.browser.open(APP, "/").await;
        let bar = app.parsed();
        let bar = bar.select(&crate::browser::selector("header")).next();
        let bar: String = bar.unwrap().text().collect();
        assert!(bar.contains("Ana Mără's change"), "{bar}");
        assert!(!bar.contains("Your version"), "{bar}");
        // It is in the list, and Ben can go away and come back.
        let page = ben.opens("/?app").await;
        assert!(page.text().contains(STEPS), "{}", page.text());
        ben.chooses(&page, "main").await;
        let page = ben.opens("/?app").await;
        ben.chooses(&page, shared.version.as_str()).await;
        assert_eq!(*shared.town.row(BEN).await.version(), wish(&shared.version));
    });
}

/// **Rule 7.** The state and the table that open a machine for several people stay as they were.
#[test]
fn no_shared_machine_comes_out_of_it() {
    play(async {
        let shared = Shared::opened().await;
        shared.ben_joins().await;
        let row = shared.town.version(&shared.version).await;
        assert_eq!(row.sharing, Sharing::Private);
        let ledger = shared.town.stage().ledger.open_again();
        let approval = ledger.approval(&row.build.unwrap().hash).await;
        assert_eq!(approval, Ok(None));
    });
}

/// For everybody else the owner's page is not there, and their forms find nothing.
#[test]
fn only_an_owner_opens_it_or_takes_it_back() {
    play(async {
        let mut shared = kept().await;
        shared.offers().await;
        let mut owner = shared.town.signs_in(OWNER).await;
        is_there(&owner.opens(SHARING).await);
        let row = shared.town.version(&shared.version).await;
        let (family, build) = (row.family, row.build.unwrap().hash);
        for name in [ANA, BEN, "parent-1"] {
            let mut who = shared.town.signs_in(name).await;
            let missing = who.opens("/there-is-no-such-page").await;
            let page = who.opens(SHARING).await;
            assert_eq!((page.status, page.text()), (404, missing.text()), "{name}");
            let hash = build.0.to_string();
            let more = [(FAMILY, family.as_str()), (BUILD, hash.as_str())];
            let before = shared.open().await;
            let open = Deed::Open(&family, &build);
            let page = shared.made_up(&mut who, OPEN, open, &more).await;
            assert_eq!(page.status, 404, "{name}");
            let back = Deed::TakeBack(&family);
            let page = shared.made_up(&mut who, TAKE_BACK, back, &more).await;
            assert_eq!(page.status, 404, "{name}");
            assert_eq!(shared.open().await, before, "{name}");
        }
    });
}

impl Shared {
    async fn open(&self) -> Option<yours_core::sharing::Open> {
        let ledger = self.town.stage().ledger.open_again();
        let mut wishes = ledger.shared_wishes().await.unwrap();
        assert!(wishes.len() <= 1);
        wishes.pop().and_then(|wish| wish.open)
    }
}

/// No page of another address can press one of them, and no field of another session or another button counts.
#[test]
fn nobody_else_presses_these_buttons() {
    play(async {
        let mut shared = kept().await;
        let path = format!("{SHARE}?{VERSION}={}", shared.version);
        let question = shared.ana.opens(&path).await;
        is_there(&question);
        let share = fields(&question, SHARE, None);
        cannot_be_pressed(&shared, &shared.ana, SHARE, &share).await;
        shared.offers().await;

        let mut owner = shared.town.signs_in(OWNER).await;
        let page = owner.opens(SHARING).await;
        let open = fields(&page, OPEN, None);
        cannot_be_pressed(&shared, &owner, OPEN, &open).await;
        owner.presses(&page, OPEN).await;
        let page = owner.opens(SHARING).await;
        let back = fields(&page, TAKE_BACK, None);
        cannot_be_pressed(&shared, &owner, TAKE_BACK, &back).await;

        let page = shared.ana.opens(OTHERS).await;
        let stop = fields(&page, STOP, None);
        cannot_be_pressed(&shared, &shared.ana, STOP, &stop).await;
        let mut ben = shared.town.signs_in(BEN).await;
        let page = ben.opens(OTHERS).await;
        let try_it = fields(&page, TRY_IT, None);
        cannot_be_pressed(&shared, &ben, TRY_IT, &try_it).await;
        ben.presses(&page, TRY_IT).await;
        for action in [YES, NO] {
            let page = ben.opens(action).await;
            let answer = fields(&page, action, None);
            cannot_be_pressed(&shared, &ben, action, &answer).await;
        }
    });
}

async fn cannot_be_pressed(
    shared: &Shared,
    who: &Person,
    action: &str,
    fields: &[(String, String)],
) {
    let before = (shared.open().await, shared.town.rows().await);
    for (way, change) in FROM_ELSEWHERE {
        let mut request = who.form(action, fields);
        change(&mut request);
        let page = shared.town.answers(request).await;
        assert_eq!(page.status, 403, "{action}, {way}");
    }
    let mut wrong = fields.to_vec();
    let field = wrong.iter_mut().find(|(name, _)| name == FORM_ID).unwrap();
    field.1 = "0".repeat(field.1.len());
    let page = shared.town.answers(who.form(action, &wrong)).await;
    assert_eq!(page.status, 403, "{action}, the field of nobody");
    let now = (shared.open().await, shared.town.rows().await);
    assert_eq!(now, before, "{action}");
}

/// Ben has an open wish. A trial of another change would put it out of date.
#[test]
fn nobody_begins_while_a_wish_of_their_own_is_open() {
    play(async {
        let shared = Shared::opened().await;
        let mut ben = shared.town.signs_in(BEN).await;
        let before = ben.opens(OTHERS).await;
        is_there(&before);
        let page = ben.opens("/").await;
        ben.sends(&page, CLOCK).await;
        let page = ben.opens(OTHERS).await;
        assert!(!has_button(&page, TRY_IT), "{}", page.html);
        // The button of the old page doesn't get past that.
        let rows = shared.town.rows().await;
        let page = ben.presses(&before, TRY_IT).await;
        assert_eq!(page.status, 409, "{}", page.html);
        assert_eq!(shared.town.rows().await, rows);
    });
}

/// "No" and "Just remove it": the app is as it was, and it is offered again.
#[test]
fn a_no_leaves_everything_as_it_was() {
    play(async {
        let shared = Shared::opened().await;
        let (mut ben, _) = shared.ben_tries().await;
        let question = ben.opens(NO).await;
        // What the AI decided and "build it again" are for the author only.
        assert!(!question.html.contains("card"), "{}", question.html);
        ben.presses(&question, NO).await;
        let row = shared.town.row(BEN).await;
        assert_eq!(*row.version(), AppVersion::Main);
        assert_eq!(row.stored_trial(), None);
        assert!(has_button(&ben.opens(OTHERS).await, TRY_IT));
    });
}

/// The owner reads the code of now: every file, whole. The same rules are in `code.rs`, for every kind of change.
#[test]
fn the_owner_reads_every_file_above_the_button() {
    play(async {
        let mut shared = kept().await;
        shared.offers().await;
        let mut owner = shared.town.signs_in(OWNER).await;
        let page = owner.opens(SHARING).await;
        is_there(&page);
        let text = page.text();
        for part in [
            "pages/steps.php",
            "public/app.css",
            "p { margin: 0 }",
            STEPS,
            "Ana Mără",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        let (code, _) = page.html.split_once(&format!("action=\"{OPEN}\"")).unwrap();
        assert!(
            code.contains("public/app.css"),
            "the button is below the code"
        );
        // And they can't miss that there is more of it: the page scrolls, and no box in it.
        let rules = page.html.split('}').filter(|rule| rule.contains(".code"));
        let rules: Vec<_> = rules.collect();
        assert!(!rules.is_empty() && page.html.contains("<pre class=\"code\""));
        for rule in rules {
            for word in ["height", "overflow:", "overflow-y", "line-clamp"] {
                assert!(!rule.contains(word), "{word} in {rule}");
            }
        }
    });
}

/// After the owner's no: Ben hears why and can go home, and Ana keeps the change. The program starts again right after the
/// write, so nothing hangs on its memory.
#[test]
fn after_an_owners_no_ben_has_the_normal_app() {
    play(async {
        let shared = Shared::opened().await;
        let mut ben = shared.ben_joins().await;
        let mut owner = shared.town.signs_in("teacher-2").await;
        let page = owner.opens(SHARING).await;
        is_there(&owner.presses(&page, TAKE_BACK).await);
        shared.town.starts_with(|_| {}).await;

        let app = ben.browser.open(APP, "/").await;
        assert!(
            app.text().contains("This change was taken back"),
            "{}",
            app.text()
        );
        assert!(!app.text().contains(STEPS), "{}", app.text());
        let page = ben.opens("/?app").await;
        ben.chooses(&page, "main").await;
        assert_eq!(*shared.town.row(BEN).await.version(), AppVersion::Main);
        let page = ben.opens("/?app").await;
        assert!(!page.html.contains(shared.version.as_str()), "no way back");
        assert_eq!(*shared.town.row(ANA).await.version(), wish(&shared.version));
        let mut ana = shared.town.signs_in(ANA).await;
        let app = ana.browser.open(APP, "/").await;
        assert!(app.text().contains(STEPS), "{}", app.text());
    });
}
