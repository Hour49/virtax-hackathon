//! Whom a visitor can choose at the sign-in, from the invented school.

use crate::frame::TestPerson;
use yours_core::access::Role;
use yours_core::ids::PersonId;
use yours_testkit::school::School;

/// Everybody in the invented school. The one of the demo has the same people.
pub(super) fn invented_people() -> Vec<TestPerson> {
    let school = School::invented();
    let people = school.people.iter().map(|one| TestPerson {
        id: one.id.clone(),
        name: one.name.clone(),
        role: one.role,
        about: about(&school, &one.id, one.role),
    });
    people.collect()
}

/// What the school says about them, in its order.
fn about(school: &School, id: &PersonId, role: Role) -> Option<String> {
    let classes = |is_theirs: &dyn Fn(&[PersonId], &[PersonId]) -> bool| {
        let all = school.classes.iter();
        let theirs = all.filter(|class| is_theirs(&class.teachers, &class.pupils));
        theirs.map(|class| class.name.as_str()).collect::<Vec<_>>()
    };
    let (what, names, and) = match role {
        Role::Pupil => ("Class", classes(&|_, pupils| pupils.contains(id)), " and "),
        Role::Teacher => (
            "Teaches",
            classes(&|teachers, _| teachers.contains(id)),
            " and ",
        ),
        Role::Parent => {
            let parent = school.parents.iter().find(|one| one.person == *id)?;
            let children = parent.children.iter().filter_map(|id| school.person(id));
            let names: Vec<_> = children.map(|child| child.name.as_str()).collect();
            let what = if names.len() == 1 {
                "Child:"
            } else {
                "Children:"
            };
            (what, names, ", ")
        }
    };
    (!names.is_empty()).then(|| format!("{what} {}", names.join(and)))
}
