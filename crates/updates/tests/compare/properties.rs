use super::support::*;

// Deterministic generated properties: no RNG, wall clock, network or extra dependency.
#[test]
fn identical_complete_runs_are_same_for_generated_small_pages() {
    for count in 0..24 {
        for name in ["Ana", "O'Neil", "Ștefan", "A&amp;B"] {
            let items = (0..count)
                .map(|i| format!("<li>{name}: {i}</li>"))
                .collect::<String>();
            let html = format!("<main><ul>{items}</ul></main>");
            let mut input = fixture(&html, &html, &html, &html);
            for run in [
                &mut input.a,
                &mut input.a2,
                &mut input.a_plus,
                &mut input.b,
                &mut input.b_plus,
            ] {
                first(run).operations = vec![
                    read("assignments.list", "pupil-1"),
                    write(&count.to_string()),
                ];
            }
            check(&input, Want::Same);
        }
    }
}

#[test]
fn page_input_order_does_not_change_results() {
    let mut input = plain();
    add_page(&mut input, "/messages");
    add_page(&mut input, "/week");
    input.b_plus.pages[1].page.body = b"<main>Changed</main>".to_vec();
    let expected = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    for permutation in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        for world in 0..5 {
            let mut shuffled = input.clone();
            let run = &mut [
                &mut shuffled.a,
                &mut shuffled.a2,
                &mut shuffled.a_plus,
                &mut shuffled.b,
                &mut shuffled.b_plus,
            ][world];
            let pages = run.pages.clone();
            run.pages = permutation.iter().map(|&i| pages[i].clone()).collect();
            assert_eq!(compare(&shuffled), expected);
        }
    }
}

#[test]
fn meaningful_text_changes_are_never_normalized_to_same() {
    for before in ["Ana", "2", "Allowed", "late"] {
        for after in ["Bob", "3", "Denied", "missing"] {
            let old = format!("<main>{before}</main>");
            let new = format!("<main>{after}</main>");
            check(
                &fixture(&old, &old, &old, &new),
                Want::Fail(ReasonKind::UntouchedContent),
            );
        }
    }
}
