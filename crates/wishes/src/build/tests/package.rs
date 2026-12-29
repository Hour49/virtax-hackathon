//! A wish in the app of a package (spec 10): the AI hears about that app, and nothing of the class app.

use super::code::CODE;
use super::labels_of_today::plain_release;
use super::runs::{CHECK, Setup, honest, wish};
use super::support::{app, as_part, part, parts, settings};
use crate::build::{Builder, Cards, End, NewWish, No, NotYet, Package, Somebody};
use serde_json::{Value, json};
use std::sync::Arc;
use yours_core::access::Role;
use yours_core::app::{Contract, Data};
use yours_core::formats::release::ContractVersion;
use yours_core::operation::NoHook;
use yours_core::ports::model::Question;
use yours_core::ports::updates::NewRelease;
use yours_testkit::build::person;
use yours_testkit::model::Recording;
use yours_testkit::{club, run};

const NAMES: &str = r#"{"links":["Boards"],"headings":["Boards"],"labels":["Start"]}"#;

pub fn package() -> Package {
    let somebody = |id: &str, name: &str, role| Somebody {
        id: person(id),
        name: name.to_owned(),
        role,
    };
    Package {
        number: ContractVersion::try_from(1).unwrap(),
        about: "A workspace for teams.".to_owned(),
        contract: r#"{"app":"team-app"}"#.to_owned(),
        data: r#"{"tables":{}}"#.to_owned(),
        names: NAMES.to_owned(),
        people: vec![
            somebody("teacher-1", "Emeka Strand", Role::Teacher),
            somebody("teacher-2", "Linnea Croft", Role::Teacher),
        ],
        titles: vec!["Harbour plan".to_owned()],
    }
}

/// The people have their roles from the data, taken together. Long texts are no titles.
#[test]
fn the_people_and_titles_come_from_the_folder() {
    let texts = [club::CONTRACT, club::DATA, NAMES].map(str::to_owned);
    let contract = Contract::read(club::CONTRACT).unwrap();
    let data = Data::read(club::DATA, &contract).unwrap();
    let package = Package::new("A club.".to_owned(), texts, &contract, &data);
    let role = |id: &str| {
        let mut people = package.people.iter();
        people.find(|one| one.id.as_str() == id).unwrap().role
    };
    let of = |words: &[&str]| Role::of(&words.iter().map(|&word| word.to_owned()).collect());
    assert_eq!(role("cy"), of(&["fan", "player"]));
    assert_eq!(role("nobody"), of(&[]));
    let titles = &package.titles;
    assert!(titles.contains(&"North Club".to_owned()), "{titles:?}");
    assert!(!titles.contains(&"Cy Mără".to_owned()), "{titles:?}");
    assert!(titles.iter().all(|title| title.len() <= 200));
}

/// A wish in the app of this package.
pub fn start_package(
    setup: &Setup,
    package: Package,
    next: Vec<Package>,
    wish: NewWish,
) -> Result<End, NotYet> {
    let ports = setup.fakes.ports(setup.checks(), Arc::new(NoHook));
    let builder = Builder::for_package(ports, settings(), package, next).unwrap();
    run(builder.start(wish))
}

/// How the wish ends, and every question but "Is it okay?".
fn asked(setup: &Setup) -> (End, Vec<Question>) {
    let end = start_package(setup, package(), vec![], wish()).unwrap();
    (end, setup.questions())
}

fn names(question: &Question) -> Vec<String> {
    let parts = parts(question).into_iter().map(|(name, _)| name);
    parts
        .filter(|name| !name.starts_with("THE APP: "))
        .collect()
}

#[test]
fn a_wish_goes_from_the_sentence_to_a_checked_version() {
    let answers = vec![
        Recording::new("app-wish-check", CHECK),
        Recording::new("app-wish-code", CODE),
    ];
    let setup = Setup::new(app(), answers, honest);
    let (end, questions) = asked(&setup);
    let End::Checked(made) = end else {
        panic!("{end:?}")
    };
    // Nobody asks for cards, so none is missing either.
    assert_eq!(made.cards, Cards::default());
    let [check, code] = questions.as_slice() else {
        panic!("{} questions", questions.len())
    };
    let about = ["ABOUT THE APP", "THE CONTRACT", "THE TEST DATA"];
    let more = ["KNOWN NAMES", "WHO ASKS", "THE WISH"];
    assert_eq!(names(check), [about, more].concat());
    let more = ["NAMES", "FAMILY ID", "WHO ASKS", "THE WISH"];
    assert_eq!(names(code), [&about[..], &more].concat());
    for question in [check, code] {
        let Package {
            about,
            contract,
            data,
            ..
        } = package();
        assert_eq!(part(question, "ABOUT THE APP"), as_part(&about));
        assert_eq!(part(question, "THE CONTRACT"), as_part(&contract));
        assert_eq!(part(question, "THE TEST DATA"), as_part(&data));
        for word in ["school", "pupil", "assignment"] {
            assert!(!question.instructions.contains(word), "{word}");
        }
    }
    assert_eq!(part(check, "KNOWN NAMES"), as_part(NAMES));
}

/// The writer of the code gets the names of the check. They may not show whom or what it expects.
#[test]
fn the_people_and_titles_of_the_package_stay_out_of_the_names() {
    for (heading, is_fine) in [
        ("Tasks of Linnea", false),
        ("About the harbour plan", false),
        // Someone of the test school, and nobody here.
        ("Mira Lumen", true),
    ] {
        let mut check: Value = serde_json::from_str(CHECK).unwrap();
        check["check"]["names"]["headings"] = json!([heading]);
        let answers = vec![
            Recording::new("app-wish-check", &check.to_string()),
            Recording::new("app-wish-check", r#"{"no":"scripts"}"#).on_try(2),
        ];
        let setup = Setup::new(app(), answers, |_, _| Ok(vec![]));
        let (end, questions) = asked(&setup);
        assert_eq!(end, End::No(No::Scripts));
        let why = part(&questions[1], "WHY IT CANNOT BE USED").unwrap();
        assert_eq!(
            why.contains("titles from the test data"),
            !is_fine,
            "{heading}: {why}"
        );
    }
}

/// After an update the app speaks its next contract, and the test data have its names.
#[test]
fn a_wish_hears_about_the_contract_of_the_live_release() {
    let next = || Package {
        number: ContractVersion::try_from(2).unwrap(),
        about: "A workspace with owners.".to_owned(),
        contract: r#"{"app":"team-app","contract":2}"#.to_owned(),
        ..package()
    };
    for (contract, about) in [(1, package().about), (2, next().about)] {
        let answers = vec![
            Recording::new("app-wish-check", CHECK),
            Recording::new("app-wish-code", CODE),
        ];
        let setup = Setup::new(app(), answers, honest);
        setup.fakes.releases.add(NewRelease {
            contract: ContractVersion::try_from(contract).unwrap(),
            ..plain_release("release-1")
        });
        start_package(&setup, package(), vec![next()], wish()).unwrap();
        let questions = setup.all_questions();
        // If it is okay, the test and the code.
        assert_eq!(questions.len(), 3);
        for question in &questions {
            assert_eq!(part(question, "ABOUT THE APP"), as_part(&about));
        }
    }
}

/// The image of a first release can come from the settings, and nobody has written it down then. With the next contract
/// beside the first one, a wish still has to find its words.
#[test]
fn a_wish_goes_on_if_nobody_has_written_the_first_release_down() {
    let next = Package {
        number: ContractVersion::try_from(2).unwrap(),
        ..package()
    };
    let answers = vec![
        Recording::new("app-wish-check", CHECK),
        Recording::new("app-wish-code", CODE),
    ];
    let setup = Setup::new(app(), answers, honest);
    let end = start_package(&setup, package(), vec![next], wish());
    assert!(matches!(end, Ok(End::Checked(_))), "{end:?}");
}
