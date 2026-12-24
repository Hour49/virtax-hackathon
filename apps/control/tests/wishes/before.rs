//! Without the pages. If this fails, the town is wrong, and no other test here says anything about a page.

use crate::stage::play;
use crate::town::{CLOCK, SCRIPTS, STEPS, Town};
use yours_core::access::Role;
use yours_core::ports::system::Clock;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_testkit::build::{family, person, version};
use yours_wishes::accept::Stands;
use yours_wishes::build::{End, NewWish, No};

#[test]
fn the_town_can_build_its_wishes() {
    play(async {
        let town = Town::new().await;
        let (builder, trials) =
            town.program(|program| (program.builder.clone(), program.trials.clone()));
        let start = |words: &str, author: &str| {
            let id = format!("{author}-wish");
            let (builder, author) = (builder.clone(), person(author));
            let wish = NewWish {
                version: version(&id),
                family: family(&id),
                author,
                role: Role::Pupil,
                words: Text::new(words).unwrap(),
                parent: AppVersion::Main,
                at: town.stage().clock.now(),
            };
            let model = town.model.clone();
            async move {
                builder.start(wish).await.unwrap_or_else(|error| {
                    // The next question to the AI has what was wrong with its last answer.
                    let asked = model.asked();
                    let last = asked
                        .last()
                        .map(|question| question.input.rsplit(" ===\n").next());
                    panic!("{error:?}, because: {last:?}")
                })
            }
        };
        let End::Checked(steps) = start(STEPS, "pupil-2").await else {
            panic!("the test of STEPS does not pass")
        };
        let missed: Vec<_> = steps.not_noticed.iter().map(|part| part.block).collect();
        assert_eq!(missed, [2]);
        let (ben, wish) = (person("pupil-2"), version("pupil-2-wish"));
        let stands = trials.start(&ben, &wish).await;
        assert!(matches!(stands, Ok(Stands::Trying(_))), "{stands:?}");
        assert!(matches!(start(CLOCK, "pupil-3").await, End::Checked(_)));
        assert_eq!(start(SCRIPTS, "parent-1").await, End::No(No::Scripts));
    });
}
