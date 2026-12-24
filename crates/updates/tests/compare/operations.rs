use super::support::*;

#[test]
fn matching_extra_writes_are_a_valid_wish_delta() {
    check(&with_write(), Want::Same);
}

#[test]
fn operation_only_wish_is_still_compared_as_a_delta() {
    let mut input = plain();
    first(&mut input.a_plus).operations = vec![write("tick")];
    first(&mut input.b_plus).operations = vec![write("tick")];
    check(&input, Want::Same);
}

macro_rules! bad_write {
    ($name:ident, $change:expr) => {
        #[test]
        fn $name() {
            let mut input = with_write();
            ($change)(&mut first(&mut input.b_plus).operations);
            check(&input, Want::Fail(ReasonKind::WriteDifference));
        }
    };
}
bad_write!(changed_write_payload_fails, |ops: &mut Vec<
    RecordedOperation,
>| ops[0].data.content =
    Hash::of(b"wrong"));
bad_write!(changed_write_recipient_fails, |ops: &mut Vec<
    RecordedOperation,
>| ops[0].data.about =
    vec![PersonId::new("pupil-2").unwrap()]);
bad_write!(extra_write_fails, |ops: &mut Vec<RecordedOperation>| ops
    .push(write("extra")));
bad_write!(duplicate_write_fails, |ops: &mut Vec<RecordedOperation>| {
    ops.push(ops[0].clone())
});
bad_write!(missing_write_fails, |ops: &mut Vec<RecordedOperation>| ops
    .clear());
bad_write!(refused_write_is_not_a_successful_save, |ops: &mut Vec<
    RecordedOperation,
>| ops[0]
    .data
    .allowed =
    false);
bad_write!(changed_write_name_fails_without_rename, |ops: &mut Vec<
    RecordedOperation,
>| ops[0]
    .data
    .operation =
    OperationName::new("extras.delete").unwrap());
bad_write!(changed_write_class_fails, |ops: &mut Vec<
    RecordedOperation,
>| ops[0].classes =
    vec![ClassId::new("class-2").unwrap()]);

#[test]
fn writes_keep_their_order() {
    let mut input = with_write();
    first(&mut input.a_plus)
        .operations
        .push(write("step-2=true"));
    first(&mut input.b_plus)
        .operations
        .insert(0, write("step-2=true"));
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

#[test]
fn interleaved_reads_do_not_change_write_order() {
    let mut input = with_write();
    for run in [&mut input.a_plus, &mut input.b_plus] {
        first(run)
            .operations
            .extend([write("step-2=true"), read("assignments.list", "pupil-1")]);
    }
    first(&mut input.b_plus).operations.rotate_right(1);
    check(&input, Want::Same);
}

#[test]
fn baseline_write_reordering_cannot_cancel_out_in_a_set_delta() {
    let mut input = plain();
    for run in [&mut input.a, &mut input.a2, &mut input.a_plus, &mut input.b] {
        first(run).operations = vec![write("one"), write("two")];
    }
    first(&mut input.b_plus).operations = vec![write("two"), write("one")];
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

#[test]
fn release_extra_save_in_both_new_runs_is_not_a_wish_fault() {
    let mut input = with_write();
    first(&mut input.b).operations.push(write("release"));
    first(&mut input.b_plus)
        .operations
        .insert(0, write("release"));
    check(&input, Want::Same);
}

#[test]
fn reads_allow_reordering_repetition_and_query_content_changes() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![
        read("assignments.list", "pupil-1"),
        read("messages.list", "pupil-1"),
    ];
    first(&mut input.b_plus).operations = vec![
        read("messages.list", "pupil-1"),
        read("assignments.list", "pupil-1"),
        read("assignments.list", "pupil-1"),
    ];
    first(&mut input.b_plus).operations[1].data.content = Hash::of(b"whole month");
    check(&input, Want::Same);
}

#[test]
fn read_other_person_fails() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![read("assignments.list", "pupil-1")];
    first(&mut input.b_plus).operations = vec![read("assignments.list", "pupil-2")];
    check(&input, Want::Fail(ReasonKind::ReadDifference));
}

#[test]
fn read_other_kind_fails() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![read("assignments.list", "pupil-1")];
    first(&mut input.b_plus).operations = vec![read("messages.list", "pupil-1")];
    check(&input, Want::Fail(ReasonKind::ReadDifference));
}

#[test]
fn read_other_class_fails_even_with_same_people() {
    let mut input = touched();
    let mut old = read("assignments.list", "pupil-1");
    old.classes = vec![ClassId::new("class-1").unwrap()];
    let mut new = old.clone();
    new.classes = vec![ClassId::new("class-2").unwrap()];
    first(&mut input.a_plus).operations = vec![old];
    first(&mut input.b_plus).operations = vec![new];
    check(&input, Want::Fail(ReasonKind::ReadDifference));
}

#[test]
fn allowed_and_refused_reads_are_not_equivalent() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![read("assignments.list", "pupil-1")];
    let mut refused = read("assignments.list", "pupil-1");
    refused.data.allowed = false;
    first(&mut input.b_plus).operations = vec![refused];
    check(&input, Want::Fail(ReasonKind::ReadDifference));
}

#[test]
fn extra_baseline_reads_are_not_a_wish_fault() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![read("assignments.list", "pupil-1")];
    first(&mut input.b).operations = vec![read("messages.list", "pupil-1")];
    first(&mut input.b_plus).operations = vec![
        read("messages.list", "pupil-1"),
        read("assignments.list", "pupil-1"),
    ];
    check(&input, Want::Same);
}

#[test]
fn untouched_page_operations_are_strict_too() {
    let mut input = plain();
    first(&mut input.b_plus).operations = vec![write("surprise")];
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

fn renamed() -> CompareInput {
    let mut input = with_write();
    let entry = Rename {
        from_contract: ContractName::new("class-app-v1").unwrap(),
        to_contract: ContractName::new("class-app-v2").unwrap(),
        from: OperationName::new("extras.put").unwrap(),
        to: OperationName::new("records.put").unwrap(),
        kind: OperationKind::Write,
        reviewed_by: PersonId::new("owner-1").unwrap(),
        reviewed_at: yours_core::time::TextTime::try_from("2026-12-23T12:00:00Z".to_owned())
            .unwrap(),
    };
    let op = &mut first(&mut input.b_plus).operations[0].data;
    op.contract = entry.to_contract.clone();
    op.operation = entry.to.clone();
    input.catalogs = vec![
        CatalogEntry {
            contract: entry.from_contract.clone(),
            operation: entry.from.clone(),
            kind: entry.kind,
        },
        CatalogEntry {
            contract: entry.to_contract.clone(),
            operation: entry.to.clone(),
            kind: entry.kind,
        },
    ];
    input.renames = vec![entry];
    input
}

#[test]
fn reviewed_rename_preserves_the_write_delta() {
    check(&renamed(), Want::Same);
}

#[test]
fn rename_is_not_guessed_without_the_list() {
    let mut input = renamed();
    input.renames.clear();
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

#[test]
fn rename_does_not_hide_payload_or_subject_changes() {
    for change_person in [false, true] {
        let mut input = renamed();
        let op = &mut first(&mut input.b_plus).operations[0].data;
        if change_person {
            op.about = vec![PersonId::new("pupil-2").unwrap()];
        } else {
            op.content = Hash::of(b"different");
        }
        check(&input, Want::Fail(ReasonKind::WriteDifference));
    }
}

#[test]
fn wrong_contract_cannot_use_another_contracts_rename() {
    let mut input = renamed();
    first(&mut input.b_plus).operations[0].data.contract =
        ContractName::new("class-app-v3").unwrap();
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

#[test]
fn rename_requires_both_trusted_catalogs() {
    for remove in [0, 1] {
        let mut input = renamed();
        input.catalogs.remove(remove);
        check(&input, Want::Review(ReasonKind::InvalidRename));
    }
}

#[test]
fn rename_cannot_turn_a_write_into_a_read() {
    let mut input = renamed();
    input.renames[0].kind = OperationKind::Read;
    input.catalogs[1].kind = OperationKind::Read;
    first(&mut input.b_plus).operations[0].data.kind = OperationKind::Read;
    check(&input, Want::Review(ReasonKind::InvalidRename));
}

#[test]
fn rename_cannot_be_many_to_one() {
    let mut input = renamed();
    let mut second = input.renames[0].clone();
    second.from = OperationName::new("extras.delete").unwrap();
    input.catalogs.push(CatalogEntry {
        contract: second.from_contract.clone(),
        operation: second.from.clone(),
        kind: second.kind,
    });
    input.renames.push(second);
    check(&input, Want::Review(ReasonKind::InvalidRename));
}

#[test]
fn rename_cannot_have_duplicate_sources() {
    let mut input = renamed();
    let mut second = input.renames[0].clone();
    second.to = OperationName::new("records.delete").unwrap();
    input.catalogs.push(CatalogEntry {
        contract: second.to_contract.clone(),
        operation: second.to.clone(),
        kind: second.kind,
    });
    input.renames.push(second);
    check(&input, Want::Review(ReasonKind::InvalidRename));
}

#[test]
fn rename_chains_and_cycles_are_refused() {
    for cycle in [false, true] {
        let mut input = renamed();
        let first = input.renames[0].clone();
        let mut second = first.clone();
        second.from_contract = first.to_contract;
        second.from = first.to;
        second.to_contract = if cycle {
            first.from_contract
        } else {
            ContractName::new("class-app-v3").unwrap()
        };
        second.to = first.from;
        input.catalogs.push(CatalogEntry {
            contract: second.to_contract.clone(),
            operation: second.to.clone(),
            kind: second.kind,
        });
        input.renames.push(second);
        check(&input, Want::Review(ReasonKind::InvalidRename));
    }
}
