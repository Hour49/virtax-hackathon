//! Who may use somebody else's wish, and who says yes. Every reason is taken alone: the same person is offered it when only
//! that one is taken away.

use std::collections::BTreeSet;
use yours_core::access::{PersonAccess, Role};
use yours_core::ids::{BuildHash, Hash, PersonId, UpdateId};
use yours_core::sharing::{NamedWish, Open, OwnersNo, OwnersYes, SharedWish};
use yours_core::version::{UpdateRecord, UpdateState, VersionRecord, WishState};
use yours_sharing::approval::Click;
use yours_sharing::opening::{
    Facts, MOST_JOINED, NotOffered, NotOpened, OwnersFacts, Standing, current, may_open, offer,
    stands,
};
use yours_testkit::build::{at, built, family, person, release, version, wish};

fn hash(text: &str) -> BuildHash {
    BuildHash(Hash::of(text.as_bytes()))
}

/// Ana's `steps` is open. Nico uses the normal app and has the same role. `plan` is somebody else's.
struct Case {
    role: Option<Role>,
    author_role: Option<Role>,
    person: PersonId,
    row: PersonAccess,
    wish: SharedWish,
    versions: Vec<VersionRecord>,
    live: &'static str,
    updates: Vec<UpdateRecord>,
}

type Change = fn(&mut Case);

impl Case {
    fn new() -> Self {
        let wish_of = |id: &str, author: &str| VersionRecord {
            author: person(author),
            ..built(id)
        };
        Self {
            role: Some(Role::Pupil),
            author_role: Some(Role::Pupil),
            person: person("nico"),
            row: PersonAccess::new_person(),
            wish: SharedWish {
                family: family("steps"),
                wishes: vec![NamedWish {
                    version: version("steps"),
                    family: family("steps"),
                    build: hash("steps"),
                    author: person("ana"),
                }],
                joined: BTreeSet::new(),
                factory: None,
                open: Some(Open {
                    offered: Some(at(1)),
                    approved: Some(OwnersYes {
                        build: hash("steps"),
                        by: person("olga"),
                        at: at(2),
                    }),
                    taken_back: None,
                }),
            },
            versions: vec![wish_of("steps", "ana"), wish_of("plan", "ben")],
            live: "release-1",
            updates: vec![],
        }
    }

    fn uses(&mut self, id: &str) {
        self.row = PersonAccess::new_person().move_to(wish(id)).unwrap();
    }

    fn open(&mut self) -> &mut Open {
        self.wish.open.as_mut().unwrap()
    }

    fn offer(&self) -> Result<String, NotOffered> {
        let version = offer(&Facts {
            person: &self.person,
            role: self.role,
            author_role: self.author_role,
            row: &self.row,
            wish: &self.wish,
            versions: &self.versions,
            live: &release(self.live),
            updates: &self.updates,
        });
        version.map(|version| version.to_string())
    }

    fn stands(&self) -> Standing {
        stands(&self.wish, &self.versions, &release(self.live))
    }

    /// `steps` was built again for the next release, which is live. Whoever used it came along.
    fn is_updated(&mut self) {
        let mut new = built("steps-2");
        new.family = family("steps");
        new.author = person("ana");
        new.build.as_mut().unwrap().release = release("release-2");
        self.versions[0].build = None;
        self.versions.push(new);
        self.live = "release-2";
    }

    fn may_open(&self, by: &str, build: &str) -> Result<(), NotOpened> {
        let click = Click {
            by: person(by),
            build: hash(build),
        };
        may_open(
            &click,
            &OwnersFacts {
                owners: &["olga", "ana", "nico"].map(person),
                wish: &self.wish,
                versions: &self.versions,
                live: &release(self.live),
                everyone: &[(self.person.clone(), self.row.clone())],
            },
        )
    }
}

/// **The first rule.**
#[test]
fn the_same_role_and_no_other() {
    let roles = [Role::Pupil, Role::Teacher, Role::Parent];
    for author in roles {
        for role in roles {
            let mut case = Case::new();
            (case.role, case.author_role) = (Some(role), Some(author));
            let expected = if role == author {
                Ok("steps".to_owned())
            } else {
                Err(NotOffered::NotForThem)
            };
            assert_eq!(case.offer(), expected, "{role:?} and {author:?}");
        }
    }
}

/// Two people of whom we know nothing are not alike. And the roles of an app package fit nobody.
#[test]
fn a_role_that_we_do_not_know_fits_nobody() {
    let admin = Role::of(&["admin".to_owned()].into());
    let pupil = Some(Role::Pupil);
    for (role, author) in [
        (None, pupil),
        (pupil, None),
        (None, None),
        (Some(admin), Some(admin)),
    ] {
        let mut case = Case::new();
        (case.role, case.author_role) = (role, author);
        assert_eq!(case.offer(), Err(NotOffered::NotForThem), "{role:?}");
    }
}

/// Or somebody of another role could learn from the answer what is there.
#[test]
fn the_role_comes_before_every_other_reason() {
    let all: [fn(&mut Case); 4] = [
        |case| case.open().approved = None,
        |case| case.uses("steps"),
        |case| case.wish.joined = many(MOST_JOINED),
        |case| case.wish.joined = [person("nico")].into(),
    ];
    for (number, change) in all.into_iter().enumerate() {
        let mut case = Case::new();
        change(&mut case);
        assert_ne!(case.offer(), Err(NotOffered::NotForThem), "{number}");
        case.role = Some(Role::Teacher);
        assert_eq!(case.offer(), Err(NotOffered::NotForThem), "{number}");
    }
}

fn many(number: usize) -> BTreeSet<PersonId> {
    (0..number)
        .map(|one| person(&format!("one-{one}")))
        .collect()
}

#[test]
fn every_yes_that_is_missing_keeps_it_closed() {
    let all: [(Change, Standing); 6] = [
        (|case| case.wish.open = None, Standing::NotOffered),
        (|case| case.open().offered = None, Standing::NotOffered),
        (|case| case.open().approved = None, Standing::Waiting),
        (
            |case| case.open().approved.as_mut().unwrap().build = hash("another"),
            Standing::Waiting,
        ),
        (|case| is_taken_back(case), Standing::TakenBack),
        (
            |case| {
                case.open().offered = None;
                is_taken_back(case);
            },
            Standing::TakenBack,
        ),
    ];
    assert_eq!(Case::new().stands(), Standing::Open);
    for (number, (change, standing)) in all.into_iter().enumerate() {
        let mut case = Case::new();
        change(&mut case);
        assert_eq!(case.stands(), standing, "{number}");
        assert_eq!(case.offer(), Err(NotOffered::NotOpen), "{number}");
    }
}

fn is_taken_back(case: &mut Case) {
    case.open().taken_back = Some(OwnersNo {
        by: person("olga"),
        at: at(3),
    });
}

#[test]
fn only_a_kept_wish_on_the_normal_app_for_the_live_release_can_be_open() {
    let all: [fn(&mut VersionRecord); 5] = [
        |row| row.state = WishState::Trying,
        |row| row.cannot_start = true,
        |row| row.parent = wish("plan"),
        |row| row.build = None,
        |row| row.build.as_mut().unwrap().release = release("release-0"),
    ];
    let now = |case: &Case| {
        let live = release(case.live);
        current(&case.wish, &case.versions, &live).map(|row| row.id.to_string())
    };
    assert_eq!(now(&Case::new()).as_deref(), Some("steps"));
    for (number, change) in all.into_iter().enumerate() {
        let mut case = Case::new();
        change(&mut case.versions[0]);
        assert_eq!(now(&case), None, "{number}");
        assert_eq!(case.stands(), Standing::Waiting, "{number}");
        assert_eq!(case.offer(), Err(NotOffered::NotOpen), "{number}");
    }
}

#[test]
fn whoever_has_said_yes_goes_back_without_a_trial() {
    let layer = |case: &mut Case| {
        let mut row = built("layer");
        row.parent = wish("steps");
        case.versions.push(row);
        case.uses("layer");
    };
    let all: [fn(&mut Case); 3] = [
        |case| case.person = person("ana"),
        |case| case.uses("steps"),
        |case| case.wish.joined = [person("nico")].into(),
    ];
    for (number, change) in all.into_iter().chain([layer as fn(&mut Case)]).enumerate() {
        let mut case = Case::new();
        change(&mut case);
        assert_eq!(case.offer(), Err(NotOffered::SaidYes), "{number}");
    }
    let mut case = Case::new();
    case.uses("plan");
    assert_eq!(
        case.offer(),
        Ok("steps".to_owned()),
        "a change of their own"
    );
}

#[test]
fn five_people_ever_join_it() {
    assert_eq!(MOST_JOINED, 5);
    let mut case = Case::new();
    case.wish.joined = many(4);
    assert_eq!(case.offer(), Ok("steps".to_owned()));
    case.wish.joined = many(5);
    assert_eq!(case.offer(), Err(NotOffered::Full));
}

/// Until it is cleared up, nobody knows which versions are left.
#[test]
fn nobody_begins_while_an_update_switches() {
    let mut case = Case::new();
    let id = UpdateId::new("the-update").unwrap();
    case.updates = vec![UpdateRecord {
        id,
        from: release("release-0"),
        to: release("release-1"),
        state: UpdateState::Done,
        switch: None,
        versions: [].into(),
        used_before: [].into(),
        lost_switches: 0,
        later_copies: 0,
        without_the_owner: false,
        why_stopped: None,
        cleared_up: false,
    }];
    assert_eq!(case.offer(), Err(NotOffered::Updating));
    case.updates[0].cleared_up = true;
    assert_eq!(case.offer(), Ok("steps".to_owned()));
}

/// The author's yes was to a name and a sentence, and they are the same. The owner's was to code, and that is another one.
#[test]
fn after_an_update_nobody_new_gets_it_until_the_owner_has_read_it() {
    let mut case = Case::new();
    case.is_updated();
    assert_eq!(case.stands(), Standing::Waiting);
    assert_eq!(case.offer(), Err(NotOffered::NotOpen));
    assert_eq!(case.may_open("olga", "steps"), Err(NotOpened::OtherBuild));
    assert_eq!(case.may_open("olga", "steps-2"), Ok(()));
    case.open().approved.as_mut().unwrap().build = hash("steps-2");
    assert_eq!(case.offer(), Ok("steps-2".to_owned()));
}

#[test]
fn the_owners_yes_is_for_one_build_and_never_for_ones_own() {
    let mut case = Case::new();
    assert_eq!(case.may_open("olga", "steps"), Err(NotOpened::NotWaiting));
    case.open().approved = None;
    assert_eq!(case.may_open("ben", "steps"), Err(NotOpened::NotAnOwner));
    assert_eq!(case.may_open("ana", "steps"), Err(NotOpened::OwnWish));
    assert_eq!(case.may_open("olga", "plan"), Err(NotOpened::OtherBuild));
    assert_eq!(case.may_open("olga", "steps"), Ok(()));
    // Nico owns the app too. That is fine as long as they have nothing to do with it.
    assert_eq!(case.may_open("nico", "steps"), Ok(()));
    case.uses("steps");
    assert_eq!(case.may_open("nico", "steps"), Err(NotOpened::OwnWish));
    case.row = PersonAccess::new_person();
    case.wish.joined = [person("nico")].into();
    assert_eq!(case.may_open("nico", "steps"), Err(NotOpened::OwnWish));

    for close in [
        (|case| case.open().offered = None) as fn(&mut Case),
        |case| is_taken_back(case),
    ] {
        let mut case = Case::new();
        case.open().approved = None;
        close(&mut case);
        assert_eq!(case.may_open("olga", "steps"), Err(NotOpened::NotWaiting));
    }
}
