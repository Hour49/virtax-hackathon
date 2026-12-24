use super::support::*;

#[test]
fn missing_run_is_never_same() {
    for index in 0..5 {
        let mut input = plain();
        [
            &mut input.a,
            &mut input.a2,
            &mut input.a_plus,
            &mut input.b,
            &mut input.b_plus,
        ][index]
            .state = RunState::Missing;
        check(&input, Want::Review(ReasonKind::MissingRun));
    }
}

#[test]
fn cut_off_run_is_never_same() {
    for index in 0..5 {
        let mut input = plain();
        [
            &mut input.a,
            &mut input.a2,
            &mut input.a_plus,
            &mut input.b,
            &mut input.b_plus,
        ][index]
            .state = RunState::CutOff;
        check(&input, Want::Review(ReasonKind::IncompleteRun));
    }
}

#[test]
fn missing_page_is_never_an_empty_success() {
    for index in 0..5 {
        let mut input = plain();
        [
            &mut input.a,
            &mut input.a2,
            &mut input.a_plus,
            &mut input.b,
            &mut input.b_plus,
        ][index]
            .pages
            .clear();
        check(&input, Want::Review(ReasonKind::MissingPage));
    }
}

#[test]
fn duplicate_page_key_is_not_last_write_wins() {
    let mut input = plain();
    input.b_plus.pages.push(input.b_plus.pages[0].clone());
    html(&mut input.b_plus, "<main>Leak</main>");
    check(&input, Want::Review(ReasonKind::DuplicatePage));
}

#[test]
fn different_person_cannot_supply_a_missing_page() {
    let mut input = plain();
    first(&mut input.b_plus).key.person = PersonId::new("pupil-2").unwrap();
    check(&input, Want::Review(ReasonKind::MissingPage));
}

#[test]
fn empty_runs_prove_nothing() {
    let mut input = plain();
    input.pages.clear();
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        run.pages.clear();
    }
    check(&input, Want::Review(ReasonKind::MissingPage));
}

#[test]
fn unvisited_route_is_reported_and_requires_review() {
    let mut input = plain();
    input.known_routes.push("/never-opened".into());
    let result = check(&input, Want::Review(ReasonKind::UnreachedPages));
    assert_eq!(result.unreached_routes, vec!["/never-opened"]);
    assert_eq!(result.pages[&key("/tasks")].verdict, Verdict::Same);
}

#[test]
fn every_page_gets_its_own_result_and_failure_wins() {
    let mut input = touched();
    add_page(&mut input, "/messages");
    html(
        &mut input.b_plus,
        "<main>Task<section>Steps</section></main>",
    );
    input.b_plus.pages[1].page.body = b"<main>Broken</main>".to_vec();
    let result = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    assert_verdict(
        &result.pages[&key("/tasks")].verdict,
        Want::Review(ReasonKind::Redesign),
    );
    assert_verdict(
        &result.pages[&key("/messages")].verdict,
        Want::Fail(ReasonKind::UntouchedContent),
    );
}

#[test]
fn failure_reason_identifies_page_and_structural_location_without_content() {
    let mut input = plain();
    html(&mut input.b_plus, "<main>PRIVATE_ANSWER_4729</main>");
    let result = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    let Verdict::Failed(why) = &result.pages[&key("/tasks")].verdict else {
        panic!("expected failure")
    };
    assert_eq!(why.page, Some(key("/tasks")));
    assert!(why.location.as_ref().is_some_and(|s| !s.is_empty()));
    assert!(!format!("{result:?}").contains("PRIVATE_ANSWER_4729"));
}

#[test]
fn status_change_fails_even_with_identical_body() {
    let mut input = plain();
    first(&mut input.b_plus).page.status = 500;
    check(&input, Want::Fail(ReasonKind::StatusChanged));
}

#[test]
fn relevant_header_change_is_compared() {
    let mut input = plain();
    first(&mut input.b_plus).page.headers = vec![("content-type".into(), "text/plain".into())];
    check(&input, Want::Fail(ReasonKind::HeadersChanged));
}

#[test]
fn failed_locked_check_blocks_a_touched_page() {
    let mut input = touched();
    input.locked_check = LockedCheck::Failed;
    check(&input, Want::Fail(ReasonKind::CheckFailed));
}

#[test]
fn unknown_locked_check_needs_person() {
    let mut input = touched();
    input.locked_check = LockedCheck::Unknown;
    check(&input, Want::Review(ReasonKind::CheckUnknown));
}

#[test]
fn repeated_visit_cannot_hide_second_page_fault() {
    let mut input = plain();
    let mut spec = input.pages[0].clone();
    spec.key.step = 2;
    input.pages.push(spec);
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
    input.b_plus.pages[1].page.body = b"<main>Empty</main>".to_vec();
    let result = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    let mut second = key("/tasks");
    second.step = 2;
    assert_eq!(result.pages[&key("/tasks")].verdict, Verdict::Same);
    assert_verdict(
        &result.pages[&second].verdict,
        Want::Fail(ReasonKind::UntouchedContent),
    );
}
