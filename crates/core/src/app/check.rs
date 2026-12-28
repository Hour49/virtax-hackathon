//! Does a contract fit together? Everything here is said at the start, so that no request can find a hole in it.

use super::contract::{Also, Contract, Does, List, Must, Right, Source, Table, Word, Write};
use super::field::{Field, IdKind, Kind};
use super::{ID, PEOPLE};
use crate::formats::class_app_v1::{MOST_ITEMS, MOST_SENT_TEXT};
use std::collections::{BTreeMap, BTreeSet};

const MOST_TABLES: usize = 30;
const MOST_FIELDS: usize = 40;
const MOST_OPERATIONS: usize = 80;
/// The longest text in `with`. It comes on top of what a list may have.
const MOST_WITH: usize = 512;
/// `from` is the value that a person saw, in the body of an update.
const OURS: [&str; 2] = [ID, "from"];

/// Which rule of the format is broken, and where. It names only what the owner of the app wrote.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{place}: {why}")]
pub struct BadContract {
    pub place: String,
    pub why: String,
}

type Checked<T = ()> = Result<T, BadContract>;

/// One place in the contract, for its errors.
struct At<'a> {
    contract: &'a Contract,
    place: String,
}

impl<'a> At<'a> {
    fn new(contract: &'a Contract, place: impl ToString) -> Self {
        let place = place.to_string();
        Self { contract, place }
    }

    fn no<T>(&self, why: impl Into<String>) -> Checked<T> {
        Err(BadContract {
            place: self.place.clone(),
            why: why.into(),
        })
    }

    fn rule(&self, holds: bool, why: &str) -> Checked {
        if holds { Ok(()) } else { self.no(why) }
    }

    fn table(&self, name: &Word) -> Checked<&'a Table> {
        let table = self.contract.table(name);
        table.map_or_else(|| self.no(format!("there is no table {name}")), Ok)
    }

    fn field(&self, table: &Word, name: &Word) -> Checked<&'a Field> {
        let field = self.table(table)?.fields.get(name);
        field.map_or_else(|| self.no(format!("{table} has no field {name}")), Ok)
    }

    /// The type of a field, also of `id`.
    fn kind_of(&self, table: &Word, name: &Word) -> Checked<Field> {
        if name.as_str() == ID {
            return Ok(leads_to(table));
        }
        self.field(table, name).cloned()
    }
}

fn leads_to(table: &Word) -> Field {
    Field {
        kind: Kind::Ref(table.clone()),
        optional: false,
        was: None,
    }
}

pub(super) fn check(contract: &Contract) -> Checked {
    let at = At::new(contract, "contract");
    let operations = contract.reads.len() + contract.writes.len();
    at.rule(contract.tables.len() <= MOST_TABLES, "too many tables")?;
    at.rule(operations <= MOST_OPERATIONS, "too many operations")?;
    for (name, table) in &contract.tables {
        check_table(&At::new(contract, name), table)?;
    }
    check_people(&at)?;
    check_scope(&At::new(contract, "scope"))?;
    let names = contract.reads.keys().chain(contract.writes.keys());
    for name in names {
        let is_ours = name.as_str() == "me.get" || name.as_str().starts_with("extras.");
        at.rule(!is_ours, "`me.get` and `extras` are there for every app")?;
    }
    for (name, list) in &contract.reads {
        let at = At::new(contract, name);
        at.rule(
            !contract.writes.contains_key(name),
            "a read has the name of a save",
        )?;
        check_list(&at, list)?;
    }
    for (name, write) in &contract.writes {
        check_write(&At::new(contract, name), write)?;
    }
    Ok(())
}

fn check_table(at: &At<'_>, table: &Table) -> Checked {
    at.rule(!table.fields.is_empty(), "it has no field")?;
    at.rule(table.fields.len() <= MOST_FIELDS, "too many fields")?;
    // Only the right to one of them would be checked. A group is its own, so it has none.
    let is_the_group = at.contract.groups().map(Word::as_str) == Some(at.place.as_str());
    let groups = table.fields.values().filter(|field| at.is_a_group(field));
    at.rule(
        groups.count() + usize::from(is_the_group) <= 1,
        "two fields lead to a group",
    )?;
    let mut text = 0;
    for (name, field) in &table.fields {
        at.rule(
            !OURS.contains(&name.as_str()),
            "`id` and `from` are no names of a field",
        )?;
        match &field.kind {
            Kind::Ref(to) => drop(at.table(to)?),
            // One row has to fit into a list, and into what one person may save in a day.
            Kind::Text { max, .. } => text += max,
            Kind::Whole { .. } | Kind::YesNo | Kind::Day | Kind::Time | Kind::OneOf(_) => {}
        }
    }
    at.rule(
        text <= MOST_SENT_TEXT,
        "the texts of one row can be too long together",
    )?;
    for together in &table.unique {
        at.rule(
            !together.is_empty() && differ(together),
            "`unique` is empty or names a field twice",
        )?;
        for name in together {
            let field = table.fields.get(name);
            let field = field.map_or_else(|| at.no(format!("it has no field {name}")), Ok)?;
            // Two empty places are not equal in a database, and they would be in our fake.
            at.rule(!field.optional, "a field in `unique` is optional")?;
        }
    }
    Ok(())
}

fn check_people(at: &At<'_>) -> Checked {
    let people = at
        .contract
        .tables
        .iter()
        .find(|(name, _)| name.as_str() == PEOPLE);
    let Some((name, people)) = people else {
        return at.no("there is no table people");
    };
    at.rule(people.id == IdKind::Word, "the id of people is no word")?;
    let is_name = |(field, of): (&Word, &Field)| {
        field.as_str() == "name" && !of.optional && matches!(of.kind, Kind::Text { .. })
    };
    at.rule(people.fields.iter().any(is_name), "people have no name")?;
    for field in &at.contract.me.person {
        at.field(name, field)?;
    }
    Ok(())
}

fn check_scope(at: &At<'_>) -> Checked {
    let scope = &at.contract.scope;
    let person = at.field(&scope.table, &scope.person)?;
    at.rule(
        is_a_person(person) && !person.optional,
        "`person` doesn't lead to people",
    )?;
    let role = at.field(&scope.table, &scope.role)?;
    at.rule(
        matches!(role.kind, Kind::OneOf(_)) && !role.optional,
        "`role` is no `one_of`",
    )?;
    at.rule(
        !at.field(&scope.table, &scope.group)?.optional,
        "`group` is optional",
    )?;
    let Some(groups) = at.contract.groups() else {
        return at.no("`group` leads to no table");
    };
    at.rule(groups.as_str() != PEOPLE, "`group` leads to people")?;
    at.rule(
        at.table(groups)?.id == IdKind::Word,
        "the id of the groups is no word",
    )?;
    for field in &at.contract.me.group {
        at.rule(
            field.as_str() != "role",
            "`role` in `me` is the one of the person",
        )?;
        at.field(groups, field)?;
    }
    // Otherwise somebody could have two roles in one group, and which one counts would be chance.
    let both = BTreeSet::from([&scope.person, &scope.group]);
    let unique = &at.table(&scope.table)?.unique;
    let is_once = unique
        .iter()
        .any(|fields| fields.iter().collect::<BTreeSet<_>>() == both);
    at.rule(
        is_once,
        "its table needs `unique` with the person and the group",
    )
}

fn is_a_person(field: &Field) -> bool {
    matches!(&field.kind, Kind::Ref(to) if to.as_str() == PEOPLE)
}

fn differ<T: Ord>(all: &[T]) -> bool {
    all.iter().collect::<BTreeSet<_>>().len() == all.len()
}

impl At<'_> {
    /// The words of `scope` that these are.
    fn check_roles(&self, roles: &BTreeSet<String>) -> Checked {
        let scope = &self.contract.scope;
        let kind = &self.field(&scope.table, &scope.role)?.kind;
        let all_known =
            matches!(kind, Kind::OneOf(all) if roles.iter().all(|role| all.contains(role)));
        self.rule(
            !roles.is_empty() && all_known,
            "`roles` is empty or has a role that nobody can have",
        )
    }

    fn check_group(&self, field: &Field) -> Checked {
        self.rule(self.is_a_group(field), "this value is no group")
    }

    fn is_a_group(&self, field: &Field) -> bool {
        self.contract.is_a_group(field)
    }
}

fn check_list(at: &At<'_>, list: &List) -> Checked {
    let table = at.table(&list.from)?;
    at.rule(
        !list.show.is_empty() && differ(&list.show),
        "`show` is empty or names a field twice",
    )?;
    for field in &list.show {
        at.field(&list.from, field)?;
    }
    for (field, shown) in &list.with {
        at.rule(
            list.show.contains(field),
            "`with` has a field that isn't in `show`",
        )?;
        let Kind::Ref(to) = &at.field(&list.from, field)?.kind else {
            return at.no("`with` has a field that is no `ref`");
        };
        for name in shown {
            let is_short =
                matches!(at.field(to, name)?.kind, Kind::Text { max, .. } if max <= MOST_WITH);
            at.rule(is_short, "`with` shows only texts of at most 512 bytes")?;
        }
    }
    at.rule(!list.who.is_empty(), "nobody has a right to it")?;
    for right in &list.who {
        match right {
            Right::Group {
                group: Source::Row(field),
                roles,
            } => {
                at.check_group(&at.kind_of(&list.from, field)?)?;
                at.check_roles(roles)?;
            }
            Right::Group { .. } => return at.no("the group in a read is a `row.` field"),
            Right::Person(fields) => check_person_right(at, &list.from, fields)?,
        }
    }
    for field in &list.filters {
        let can = field.as_str() == ID || at.field(&list.from, field)?.can_be_asked_for();
        at.rule(can, "a text or a time can't be a filter")?;
    }
    at.rule(differ(&list.order), "`order` names a field twice")?;
    at.rule(
        list.order.last().is_some_and(|last| last.as_str() == ID),
        "`order` doesn't end with id",
    )?;
    for field in &list.order {
        // An order by something that isn't shown would say something about it.
        let is_shown = field.as_str() == ID || list.show.contains(field);
        at.rule(is_shown, "`order` has a field that isn't in `show`")?;
    }
    let rows = list.newest_rows.unwrap_or(MOST_ITEMS);
    at.rule(
        (1..=MOST_ITEMS).contains(&rows),
        "`newest_rows` is not from 1 to 1,000",
    )?;
    at.rule(
        table.id == IdKind::Number || list.too_long == super::TooLong::Refuse,
        "rows whose id is a word have no newest ones, so `too_long` has to be `refuse`",
    )
}

fn check_person_right(at: &At<'_>, table: &Word, fields: &[Word]) -> Checked {
    at.rule(!fields.is_empty(), "a right names no field")?;
    for field in fields {
        at.rule(
            is_a_person(&at.kind_of(table, field)?),
            "a right names a field that is no person",
        )?;
    }
    Ok(())
}

/// What a save can use where: `row` is the table of the row that is there, if there is one.
struct Values<'a> {
    at: &'a At<'a>,
    write: &'a Write,
    row: Option<&'a Word>,
}

impl Values<'_> {
    fn kind(&self, source: &Source) -> Checked<Field> {
        let (at, write) = (self.at, self.write);
        match source {
            Source::Person => Ok(leads_to(&Word::new(PEOPLE).or_else(|_| at.no("people"))?)),
            Source::Now => Ok(Field {
                kind: Kind::Time,
                optional: false,
                was: None,
            }),
            Source::Is(_) => at.no("a fixed value can't stand here"),
            Source::Input(field) => {
                at.rule(
                    write.input.contains(field),
                    "a value comes from a field that isn't in `input`",
                )?;
                at.field(&write.table, field).cloned()
            }
            Source::Row(field) => match self.row {
                Some(table) => at.kind_of(table, field),
                None => at.no("an insert has no `row.` here"),
            },
            Source::Along(field, next) => {
                let first = self.kind(&Source::Input(field.clone()))?;
                let Kind::Ref(to) = &first.kind else {
                    return at.no("a value goes along a field that is no `ref`");
                };
                let mut last = at.kind_of(to, next)?;
                last.optional |= first.optional;
                Ok(last)
            }
        }
    }

    fn fits(&self, table: &Word, field: &Word, source: &Source) -> Checked {
        let own = self.at.field(table, field)?;
        let ids = |kind: &Kind| match kind {
            Kind::Ref(to) => self.at.contract.ids_of(to),
            Kind::Text { .. }
            | Kind::Whole { .. }
            | Kind::YesNo
            | Kind::Day
            | Kind::Time
            | Kind::OneOf(_) => IdKind::Number,
        };
        let fits = if let Source::Is(value) = source {
            // Whether such a row is there, nobody could promise.
            let leads = matches!(own.kind, Kind::Ref(_)) && !value.is_null();
            !leads && own.accepts(value, IdKind::Number)
        } else {
            let from = self.kind(source)?;
            own.takes(&from, ids(&from.kind) == IdKind::Word)
        };
        self.at
            .rule(fits, &format!("{table}.{field} can't take its value"))
    }

    fn all_fit(&self, table: &Word, set: &BTreeMap<Word, Source>) -> Checked {
        set.iter()
            .try_for_each(|(field, source)| self.fits(table, field, source))
    }
}

fn check_write(at: &At<'_>, write: &Write) -> Checked {
    let table = at.table(&write.table)?;
    let row = (write.does != Does::Insert).then_some(&write.table);
    let values = Values { at, write, row };
    let named: Vec<&Word> = write.input.iter().chain(write.set.keys()).collect();
    at.rule(differ(&named), "a field gets two values")?;
    for field in &write.input {
        at.field(&write.table, field)?;
    }
    values.all_fit(&write.table, &write.set)?;
    at.rule(!write.who.is_empty(), "nobody has a right to it")?;
    for right in &write.who {
        check_right(&values, right)?;
    }
    for must in &write.must {
        check_must(&values, must)?;
    }
    match &write.does {
        Does::Insert => check_insert(at, write, table)?,
        Does::Update { saw } => {
            if let Some(field) = saw {
                at.field(&write.table, field)?;
            }
            check_update(at, write, table)?;
        }
    }
    match &write.also {
        Some(also) => check_also(at, write, also),
        None => Ok(()),
    }
}

fn check_right(values: &Values<'_>, right: &Right) -> Checked {
    let at = values.at;
    match (right, values.row) {
        (Right::Group { group, roles }, row) => {
            // With a group from the input, somebody could change a row of another group with the role in their own.
            let is_of_the_row = matches!(group, Source::Row(_));
            at.rule(
                is_of_the_row == row.is_some(),
                "the group is one of the row in an update, and of the input in an insert",
            )?;
            at.check_group(&values.kind(group)?)?;
            at.check_roles(roles)
        }
        (Right::Person(fields), Some(table)) => check_person_right(at, table, fields),
        // Whoever makes a row of their own needs nobody's right. In a table with groups, `check_insert` refuses it.
        (Right::Person(fields), None) => {
            let is_own = |field| values.write.set.get(field) == Some(&Source::Person);
            let all_own = !fields.is_empty() && fields.iter().all(is_own);
            at.rule(
                all_own,
                "a right names a field that the insert doesn't set to `person`",
            )
        }
    }
}

fn check_must(values: &Values<'_>, must: &Must) -> Checked {
    let at = values.at;
    match must {
        Must::Member { person, of, roles } => {
            at.rule(
                matches!(person, Source::Input(_)),
                "`member` is an `input.` field",
            )?;
            at.rule(is_a_person(&values.kind(person)?), "`member` is no person")?;
            at.check_group(&values.kind(of)?)?;
            at.check_roles(roles)
        }
        Must::NotMe(source) => at.rule(is_a_person(&values.kind(source)?), "`not_me` is no person"),
        Must::Later(first, second) => {
            let (first, second) = (values.kind(first)?.kind, values.kind(second)?.kind);
            let is_time = matches!(first, Kind::Day | Kind::Time);
            at.rule(
                is_time && first == second,
                "`later` needs two times or two days",
            )
        }
    }
}

fn check_insert(at: &At<'_>, write: &Write, table: &Table) -> Checked {
    at.rule(
        table.id == IdKind::Number,
        "rows whose id is a word come only from the data",
    )?;
    let named = write.input.len() + write.set.len();
    at.rule(
        named == table.fields.len(),
        "`input` and `set` don't have every field",
    )?;
    let sets = |source: &Source| write.set.values().any(|one| one == source);
    at.rule(
        sets(&Source::Person) && sets(&Source::Now),
        "no field is set to `person`, or none to `now`",
    )?;
    let Some(field) = at.contract.group_field(table) else {
        return at.rule(
            leads_into_groups(at, write)?.is_none(),
            "it hangs on a row of a group and has none itself",
        );
    };
    let own = Source::Input(field.clone());
    let group = write.set.get(field).unwrap_or(&own);
    for right in &write.who {
        let is_the_same = matches!(right, Right::Group { group: checked, .. } if checked == group);
        at.rule(
            is_the_same,
            "the new row gets another group than the one of the right",
        )?;
    }
    let hangs_on = leads_into_groups(at, write)?;
    at.rule(
        hangs_on.is_none_or(|along| along == *group),
        "it hangs on a row that can be of another group",
    )
}

/// If a `ref` of the input leads to a row that belongs to a group: where this group comes from. Two of them can't be
/// held together, so they are refused.
fn leads_into_groups(at: &At<'_>, write: &Write) -> Checked<Option<Source>> {
    let mut found = None;
    for field in &write.input {
        let Kind::Ref(to) = &at.field(&write.table, field)?.kind else {
            continue;
        };
        if let Some(group) = at.contract.group_field(at.table(to)?) {
            at.rule(found.is_none(), "two fields of the input lead into groups")?;
            found = Some(Source::Along(field.clone(), group.clone()));
        }
    }
    Ok(found)
}

fn check_update(at: &At<'_>, write: &Write, table: &Table) -> Checked {
    let mut changed = write.input.iter().chain(write.set.keys()).peekable();
    at.rule(changed.peek().is_some(), "it changes nothing")?;
    for field in changed {
        at.rule(
            !at.is_a_group(at.field(&write.table, field)?),
            "it moves a row into another group",
        )?;
        let is_unique = table.unique.iter().flatten().any(|one| one == field);
        at.rule(!is_unique, "it changes a field in `unique`")?;
        let gives_the_right = write
            .who
            .iter()
            .any(|right| matches!(right, Right::Person(fields) if fields.contains(field)));
        at.rule(
            !gives_the_right,
            "it changes the field that gives the right to it, so the same save again would be refused",
        )?;
        check_role_change(at, write, field)?;
    }
    at.rule(
        leads_into_groups(at, write)?.is_none(),
        "it hangs the row on one that can be of another group",
    )
}

/// Whoever changes a role does it by the right of a group, and never their own.
fn check_role_change(at: &At<'_>, write: &Write, field: &Word) -> Checked {
    let scope = &at.contract.scope;
    if write.table != scope.table || *field != scope.role {
        return Ok(());
    }
    let not_me = Must::NotMe(Source::Row(scope.person.clone()));
    let by_a_group = |right: &Right| matches!(right, Right::Group { .. });
    at.rule(
        write.must.contains(&not_me) && write.who.iter().all(by_a_group),
        "somebody could change their own role",
    )
}

fn check_also(at: &At<'_>, write: &Write, also: &Also) -> Checked {
    let table = at.table(&also.table)?;
    at.rule(
        table.id == IdKind::Number,
        "rows whose id is a word come only from the data",
    )?;
    at.rule(
        table.unique.is_empty(),
        "`also` can't write into a table with `unique`",
    )?;
    at.rule(
        also.set.keys().eq(table.fields.keys()),
        "`also` doesn't have every field",
    )?;
    let sets = |source: &Source| also.set.values().any(|one| one == source);
    at.rule(
        sets(&Source::Person) && sets(&Source::Now),
        "no field of `also` is set to `person`, or none to `now`",
    )?;
    let row = Some(&write.table);
    Values { at, write, row }.all_fit(&also.table, &also.set)
}
