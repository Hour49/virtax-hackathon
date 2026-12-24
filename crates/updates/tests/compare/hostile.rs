use super::support::*;

page_case!(
    comments_are_not_a_hiding_place,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana<!--Bob: grade 2--></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    templates_are_not_a_hiding_place,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana<template>Bob: grade 2</template></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    script_text_is_part_of_the_source_comparison,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana<script>steal()</script></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    hidden_attribute_is_not_a_hiding_place,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main data-private='Bob: grade 2'>Ana</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    cyrillic_lookalike_does_not_equal_latin_name,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Аna</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    zero_width_character_is_not_removed,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>An\u{200b}a</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    guest_noise_annotation_has_no_authority,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main data-noise='true'>Bob</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    literal_mask_marker_is_not_an_internal_sentinel,
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>Ana</main>",
    "<main>__NOISE__</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    recoverable_omitted_end_tags_are_parsed_as_html,
    "<main><ul><li>A</li><li>B</li></ul></main>",
    "<main><ul><li>A</li><li>B</li></ul></main>",
    "<main><ul><li>A</li><li>B</li></ul></main>",
    "<main><ul><li>A<li>B</ul></main>",
    Want::Same
);

#[test]
fn malformed_markup_cannot_hide_a_difference() {
    let mut input = plain();
    html(&mut input.b_plus, "<main><table><p>Bob</table></main>");
    let result = compare(&input);
    assert!(matches!(
        result.overall,
        Verdict::Failed(_) | Verdict::NeedsPerson(_)
    ));
    if let Verdict::NeedsPerson(why) = result.overall {
        assert_eq!(why.kind, ReasonKind::InvalidHtml);
    }
}

#[test]
fn invalid_utf8_is_not_lossily_compared() {
    let mut input = plain();
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        first(run).page.body = vec![b'<', b'p', b'>', 0xff];
    }
    check(&input, Want::Review(ReasonKind::InvalidHtml));
}

#[test]
fn large_identical_html_is_never_same() {
    let mut input = plain();
    input.limits.html_bytes = 128;
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        html(run, &format!("<main>{}</main>", "x".repeat(129)));
    }
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn html_byte_limit_is_inclusive() {
    let mut input = plain();
    input.limits.html_bytes = input.a.pages[0].page.body.len();
    check(&input, Want::Same);
}

#[test]
fn deep_identical_html_is_never_same() {
    let page = format!("{}x{}", "<div>".repeat(1024), "</div>".repeat(1024));
    let mut input = fixture(&page, &page, &page, &page);
    input.limits.dom_depth = 16;
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn wide_identical_html_is_never_same() {
    let page = format!("<main>{}</main>", "<span>x</span>".repeat(100));
    let mut input = fixture(&page, &page, &page, &page);
    input.limits.dom_nodes = 32;
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn oversized_style_files_are_never_same() {
    let mut input = plain();
    input.limits.style_bytes = 64;
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        first(run).styles.insert("/app.css".into(), vec![b' '; 65]);
    }
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn style_budget_applies_to_total_bytes_not_each_file() {
    let mut input = plain();
    input.limits.style_bytes = 64;
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        first(run).styles.insert("/a.css".into(), vec![b' '; 40]);
        first(run).styles.insert("/b.css".into(), vec![b' '; 40]);
    }
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn too_many_pages_are_never_same() {
    let mut input = plain();
    add_page(&mut input, "/messages");
    input.limits.pages_per_run = 1;
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}

#[test]
fn too_many_operations_are_never_same() {
    let mut input = plain();
    input.limits.operations_per_page = 1;
    for run in [
        &mut input.a,
        &mut input.a2,
        &mut input.a_plus,
        &mut input.b,
        &mut input.b_plus,
    ] {
        first(run).operations = vec![read("assignments.list", "pupil-1"); 2];
    }
    check(&input, Want::Review(ReasonKind::LimitExceeded));
}
