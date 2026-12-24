//! The form IDs that the apps of test worlds got.

use crate::router::forms::{Issued, RepeatedId};
use std::collections::BTreeMap;
use std::time::Duration;
use yours_core::ids::{FormId, MachineId, PersonId};
use yours_core::ports::system::Ids;
use yours_core::time::Time;

/// By machine and person: nobody can send a form that another person got, or got from another machine.
#[derive(Default)]
pub(super) struct Forms(BTreeMap<(MachineId, PersonId), Issued>);

impl Forms {
    pub fn issue(
        &mut self,
        machine: &MachineId,
        person: &PersonId,
        ids: &dyn Ids,
        now: Time,
        life: Duration,
    ) -> Result<FormId, RepeatedId> {
        // Machines of test worlds come and go.
        self.0.retain(|_, issued| issued.is_used(now));
        let theirs = self.0.entry((machine.clone(), person.clone()));
        theirs.or_default().issue(ids, now, life)
    }

    pub fn knows(&self, machine: &MachineId, person: &PersonId, form: &FormId, now: Time) -> bool {
        let theirs = self.0.get(&(machine.clone(), person.clone()));
        theirs.is_some_and(|theirs| theirs.knows(form, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yours_testkit::build::{machine, person, school_time};
    use yours_testkit::system::FakeIds;

    #[test]
    fn a_machine_without_a_form_that_works_is_forgotten() {
        let (mut forms, ids, ana) = (Forms::default(), FakeIds::default(), person("pupil-1"));
        let life = Duration::from_secs(60);
        let mut issue = |name: &str, seconds: u64| {
            let now = school_time().plus(seconds);
            forms.issue(&machine(name), &ana, &ids, now, life).unwrap();
            forms.0.len()
        };
        assert_eq!(issue("first", 0), 1);
        assert_eq!(issue("second", 59), 2);
        assert_eq!(issue("third", 60), 2);
    }
}
