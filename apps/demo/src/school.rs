//! The school of the demo.

use yours_core::text::Text;
use yours_testkit::school::School;

/// The invented school with other texts, so that it can be shown. The text of Ana's task 5 stays: it has six
/// sentences, and she still has time for it.
pub fn school() -> School {
    let mut school = School::invented();
    for task in &mut school.assignments {
        if u64::from(task.id) == 5 {
            says(&mut task.title, "Keep a field notebook");
        }
    }
    for message in &mut school.messages {
        if u64::from(message.id) == 1 {
            says(
                &mut message.text,
                "Please bring a ruler tomorrow. We measure leaves in the garden.",
            );
        }
    }
    school
}

/// The words above fit. A test looks at the school, so nothing gets lost here without a word.
fn says<const MAX: usize>(text: &mut Text<MAX>, words: &str) {
    if let Ok(words) = Text::new(words) {
        *text = words;
    }
}
