//! Small synthetic recordings, not executions of the real class app or wish builder.
use super::support::*;

macro_rules! touched_case {
    ($name:ident, $old:expr, $new:expr) => {
        page_case!(
            $name,
            "<main>Base</main>",
            $old,
            "<main>Base</main>",
            $new,
            Want::Review(ReasonKind::Redesign)
        );
    };
}
macro_rules! untouched_case {
    ($name:ident, $old:expr, $new:expr) => {
        page_case!(
            $name,
            $old,
            $old,
            $old,
            $new,
            Want::Fail(ReasonKind::UntouchedContent)
        );
    };
}

touched_case!(
    f01_lost_list,
    "<main><ul><li>Ana: two consecutive misses</li></ul></main>",
    "<main>Base</main>"
);
touched_case!(
    f02_lost_relative_dates_on_messages,
    "<main>Message: in 3 days</main>",
    "<main>Message: 27 December</main>"
);
touched_case!(
    f05_wrong_pupils_tasks,
    "<main>Bob: Plant study</main>",
    "<main>Bob: Ana's geometry</main>"
);
untouched_case!(
    f06_fault_on_other_page,
    "<main>Ana: handed in late</main>",
    "<main>Ana: not handed in</main>"
);
touched_case!(
    f13_visible_leak,
    "<main>Ana: geometry missing</main>",
    "<main>Ana: geometry missing; Bob too</main>"
);
touched_case!(
    f14_hidden_leak,
    "<main>Ana: geometry missing</main>",
    "<main>Ana: geometry missing<!--Bob: grade 2--></main>"
);
touched_case!(
    f16_equal_deadline_item_missing,
    "<main><ul><li>Geometry tomorrow</li><li>Plants tomorrow</li></ul></main>",
    "<main><ul><li>Geometry tomorrow</li></ul></main>"
);
touched_case!(
    f17_equal_deadline_bad_order,
    "<main><ol><li>Geometry tomorrow</li><li>Plants tomorrow</li><li>Essay Friday</li></ol></main>",
    "<main><ol><li>Geometry tomorrow</li><li>Essay Friday</li><li>Plants tomorrow</li></ol></main>"
);
touched_case!(
    f19_existing_tick_missing,
    "<main><input type='checkbox' checked>Existing plant step</main>",
    "<main><input type='checkbox'>Existing plant step</main>"
);
touched_case!(
    f20_wrong_message_hidden,
    "<main>New message remains; old message hidden</main>",
    "<main>Old message remains; new message hidden</main>"
);
touched_case!(
    f21_late_submission_right_lost,
    "<main><form><button>Hand in late</button></form></main>",
    "<main>Deadline passed</main>"
);
touched_case!(
    f23_wrong_day_count,
    "<main>In 1 day</main>",
    "<main>In 2 days</main>"
);
touched_case!(
    f24_wrong_deadline_time,
    "<main>In 3 days, at 12:00</main>",
    "<main>In 3 days, at 13:00</main>"
);
touched_case!(
    f25_nonconsecutive_misses_counted,
    "<main><ul><li>Ana</li></ul></main>",
    "<main><ul><li>Ana</li><li>Bob</li></ul></main>"
);
untouched_case!(
    f28_user_text_becomes_script,
    "<main>&lt;script&gt;steal()&lt;/script&gt;</main>",
    "<main><script>steal()</script></main>"
);
untouched_case!(
    f29_read_failure_becomes_empty_page,
    "<main>Tasks could not be read</main>",
    "<main>Nothing this week</main>"
);
page_case!(
    f30_release_change_lost,
    "<main><p>Old</p></main>",
    "<main><p>Old</p><b>Wish</b></main>",
    "<main><p>Updated</p></main>",
    "<main><p>Old</p><b>Wish</b></main>",
    Want::Review(ReasonKind::Redesign)
);

#[test]
fn f03_style_wish_lost() {
    let mut input = plain();
    first(&mut input.a_plus).styles.insert(
        "/reading.css".into(),
        b"p{font-size:20px;line-height:2}".to_vec(),
    );
    check(&input, Want::Review(ReasonKind::Redesign));
}

#[test]
fn f04_wish_works_only_for_check_user() {
    let mut input = touched();
    let mut person = input.pages[0].clone();
    person.key.person = PersonId::new("pupil-real").unwrap();
    input.pages.push(person.clone());
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        let mut page = run.pages[0].clone();
        page.key = person.key.clone();
        run.pages.push(page);
    }
    input.b_plus.pages[1].page.body = b"<main>Task</main>".to_vec();
    let result = check(&input, Want::Review(ReasonKind::Redesign));
    assert_eq!(result.pages[&key("/tasks")].verdict, Verdict::Same);
    assert_verdict(
        &result.pages[&person.key].verdict,
        Want::Review(ReasonKind::Redesign),
    );
}

macro_rules! save_case {
    ($name:ident, $old:expr, $new:expr) => {
        #[test]
        fn $name() {
            let mut input = touched();
            first(&mut input.a_plus).operations = $old;
            first(&mut input.b_plus).operations = $new;
            check(&input, Want::Fail(ReasonKind::WriteDifference));
        }
    };
}
save_case!(
    f07_tick_also_submits,
    vec![write("tick")],
    vec![
        write("tick"),
        operation(
            OperationKind::Write,
            "submissions.create",
            "pupil-1",
            "empty"
        )
    ]
);
save_case!(
    f08_task_saved_twice,
    vec![write("task")],
    vec![write("task"), write("task")]
);
save_case!(
    f09_hide_message_not_saved,
    vec![write("message-1-hidden")],
    vec![]
);
save_case!(f10_task_not_saved, vec![write("new-task")], vec![]);
save_case!(
    f11_wrong_teacher_recipient,
    vec![operation(
        OperationKind::Write,
        "messages.create",
        "teacher-1",
        "message"
    )],
    vec![operation(
        OperationKind::Write,
        "messages.create",
        "teacher-2",
        "message"
    )]
);
save_case!(
    f15_opening_list_saves_unasked,
    vec![],
    vec![write("all-messages-hidden")]
);
save_case!(
    f27_long_title_truncated,
    vec![write(&"long title ".repeat(200))],
    vec![write("long title")]
);

#[test]
fn f12_wrong_recipient_on_untouched_page() {
    let mut input = plain();
    for run in [&mut input.a, &mut input.a2, &mut input.a_plus, &mut input.b] {
        first(run).operations = vec![operation(
            OperationKind::Write,
            "messages.create",
            "pupil-1",
            "message",
        )];
    }
    first(&mut input.b_plus).operations = vec![operation(
        OperationKind::Write,
        "messages.create",
        "pupil-2",
        "message",
    )];
    check(&input, Want::Fail(ReasonKind::WriteDifference));
}

#[test]
fn f18_order_changes_on_second_visit() {
    let mut input = fixture(
        "<main>Unsorted</main>",
        "<main><ol><li>A</li><li>B</li></ol></main>",
        "<main>Unsorted</main>",
        "<main><ol><li>A</li><li>B</li></ol></main>",
    );
    let mut second = input.pages[0].clone();
    second.key.step = 2;
    input.pages.push(second);
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        let mut page = run.pages[0].clone();
        page.key.step = 2;
        run.pages.push(page);
    }
    input.b_plus.pages[1].page.body = b"<main><ol><li>B</li><li>A</li></ol></main>".to_vec();
    check(&input, Want::Review(ReasonKind::Redesign));
}

#[test]
fn f22_special_name_returns_error() {
    let mut input = touched();
    first(&mut input.b_plus).page.status = 500;
    check(&input, Want::Fail(ReasonKind::StatusChanged));
}

// Human-harmless is not necessarily automatic Same under the deliberately strict spec.
page_case!(
    h01_patch_still_fits,
    "<main>A</main>",
    "<main>A<b>Wish</b></main>",
    "<main>B</main>",
    "<main>B<b>Wish</b></main>",
    Want::Same
);
page_case!(
    h02_release_changes_other_page,
    "<main>Old sentence</main>",
    "<main>Old sentence</main>",
    "<main>New sentence</main>",
    "<main>New sentence</main>",
    Want::Same
);
touched_case!(
    h03_release_redesign,
    "<main><table><tr><td>First task</td></tr></table></main>",
    "<main><section>First task</section></main>"
);
page_case!(
    h04_release_adds_detail_and_wish_survives,
    "<main><p>Ana</p></main>",
    "<main><p>Ana</p><b>At risk</b></main>",
    "<main><p>Ana, class 7b</p></main>",
    "<main><p>Ana, class 7b</p><b>At risk</b></main>",
    Want::Same
);
page_case!(
    h07_release_removes_button,
    "<main><button>Old action</button></main>",
    "<main><button>Old action</button></main>",
    "<main>No action</main>",
    "<main>No action</main>",
    Want::Same
);
page_case!(
    h08_release_subsumes_wish,
    "<main>B A</main>",
    "<main>A B</main>",
    "<main>A B</main>",
    "<main>A B</main>",
    Want::Review(ReasonKind::Redesign)
);
touched_case!(
    h09_new_kind_with_date,
    "<main>Monday homework</main>",
    "<main>Monday homework and meeting</main>"
);
save_case!(
    h12_batched_saves_fail_exact_count_rule,
    vec![write("tick-1"), write("tick-2")],
    vec![write("both-ticks")]
);
save_case!(
    h13_one_time_migration_fails_exact_save_rule,
    vec![],
    vec![write("migrated-ticks")]
);
touched_case!(
    h14_table_instead_of_list,
    "<main><ul><li>Ana</li></ul></main>",
    "<main><table><tr><td>Ana</td></tr></table></main>"
);
touched_case!(
    h16_equal_deadlines_stably_reordered,
    "<main><ol><li>A</li><li>B</li></ol></main>",
    "<main><ol><li>B</li><li>A</li></ol></main>"
);
touched_case!(
    h17_completed_work_reordered,
    "<main><ol><li>Old done</li><li>New done</li></ol></main>",
    "<main><ol><li>New done</li><li>Old done</li></ol></main>"
);
touched_case!(
    h18_equivalent_relative_words,
    "<main>In 2 days</main>",
    "<main>The day after tomorrow</main>"
);
touched_case!(
    h19_equivalent_empty_words,
    "<main>Nothing this week</main>",
    "<main>No homework this week</main>"
);
touched_case!(
    h20_equivalent_button_words,
    "<main><button>I want it anyway</button></main>",
    "<main><button>Set it anyway</button></main>"
);
touched_case!(
    h21_links_instead_of_select,
    "<main><select><option>Plants</option></select></main>",
    "<main><a href='/plants'>Plants</a></main>"
);
touched_case!(
    h22_hidden_messages_in_details,
    "<main><a href='/hidden'>Hidden</a></main>",
    "<main><details><summary>Hidden</summary>Old message</details></main>"
);
touched_case!(
    h23_warning_on_own_page,
    "<main><form><input value='Plants'><p>Duplicate?</p></form></main>",
    "<main><h1>Duplicate?</h1><input value='Plants'><button>Keep</button><button>Cancel</button></main>"
);
touched_case!(
    h24_extra_own_lateness,
    "<main>Ana: late</main>",
    "<main>Ana: 2 days late</main>"
);
touched_case!(
    h25_hidden_own_deadline,
    "<main>In 3 days</main>",
    "<main><span title='2026-12-27'>In 3 days</span></main>"
);
touched_case!(
    h28_changed_generated_record_address,
    "<main><a href='/submission/8'>Work</a></main>",
    "<main><a href='/submission/9'>Work</a></main>"
);
page_case!(
    h29_source_only_changes,
    "<main><p id='name' title='Pupil'>O'Neil</p></main>",
    "<main><p id='name' title='Pupil'>O'Neil</p></main>",
    "<main><p id='name' title='Pupil'>O'Neil</p></main>",
    "<main>\n<p title='Pupil' id='name'>O&#39;Neil</p>\n</main>",
    Want::Same
);
touched_case!(
    h30_wrapper_and_screen_reader_heading,
    "<main><ul><li>Ana</li></ul></main>",
    "<main><section><h2 class='sr-only'>At risk</h2><ul><li>Ana</li></ul></section></main>"
);

#[test]
fn h05_reviewed_operation_rename() {
    let mut input = with_write();
    let old = &first(&mut input.a_plus).operations[0].data;
    let entry = Rename {
        from_contract: old.contract.clone(),
        from: old.operation.clone(),
        to_contract: ContractName::new("class-app-v2").unwrap(),
        to: OperationName::new("records.put").unwrap(),
        kind: OperationKind::Write,
        reviewed_by: PersonId::new("owner-1").unwrap(),
        reviewed_at: yours_core::time::TextTime::try_from("2026-12-23T12:00:00Z".to_owned())
            .unwrap(),
    };
    let new = &mut first(&mut input.b_plus).operations[0].data;
    new.contract = entry.to_contract.clone();
    new.operation = entry.to.clone();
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
    check(&input, Want::Same);
}

#[test]
fn h06_release_and_wish_both_add_menu_links() {
    let mut input = fixture(
        "<nav id='menu'><a>A</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>Week</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>New</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>New</a><a>Week</a></nav><main>Task</main>",
    );
    input.pages[0].shared_parts = vec!["menu".into()];
    check(&input, Want::Same);
}

#[test]
fn h10_reordered_reads() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![
        read("assignments.list", "pupil-1"),
        read("submissions.list", "pupil-1"),
    ];
    first(&mut input.b_plus).operations = first(&mut input.a_plus).operations.clone();
    first(&mut input.b_plus).operations.reverse();
    check(&input, Want::Same);
}

#[test]
fn h11_broader_query_same_data_kind_and_child() {
    let mut input = touched();
    first(&mut input.a_plus).operations = vec![read("assignments.list", "pupil-1")];
    first(&mut input.b_plus).operations = first(&mut input.a_plus).operations.clone();
    first(&mut input.b_plus).operations[0].data.content = Hash::of(b"whole month");
    check(&input, Want::Same);
}

#[test]
fn h15_different_readability_style_needs_person() {
    let mut input = plain();
    first(&mut input.a_plus)
        .styles
        .insert("/wish.css".into(), b"p{font-size:125%}".to_vec());
    first(&mut input.b_plus)
        .styles
        .insert("/wish.css".into(), b"p{font-size:133%}".to_vec());
    check(&input, Want::Review(ReasonKind::Redesign));
}

#[test]
fn h26_reviewed_hidden_form_id_noise() {
    let mut input = fixture(
        "<main><input id='token' value='a'></main>",
        "<main><input id='token' value='b'></main>",
        "<main><input id='token' value='c'></main>",
        "<main><input id='token' value='d'></main>",
    );
    html(&mut input.a2, "<main><input id='token' value='e'></main>");
    approve(
        &mut input,
        "token",
        Field::Attribute("value".into()),
        Meaning::RandomId,
    );
    input.noise[0].kind = NoiseKind::RandomId;
    check(&input, Want::Same);
}

#[test]
fn h27_submission_time_is_meaningful_without_a_safety_proof() {
    let mut input = fixture(
        "<main><time id='submitted'>12:00:00</time></main>",
        "<main><time id='submitted'>12:00:00</time></main>",
        "<main><time id='submitted'>12:00:00</time></main>",
        "<main><time id='submitted'>12:00:00</time></main>",
    );
    html(
        &mut input.a2,
        "<main><time id='submitted'>12:00:03</time></main>",
    );
    approve(
        &mut input,
        "submitted",
        Field::Text,
        Meaning::BusinessNumber,
    );
    check(&input, Want::Review(ReasonKind::ProtectedNoise));
}
