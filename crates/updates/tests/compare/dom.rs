use super::support::*;

// Each case names a normalization that must not erase a meaningful difference.
page_case!(
    attribute_order_is_not_a_change,
    "<main><input id='x' value='Ana'></main>",
    "<main><input id='x' value='Ana'></main>",
    "<main><input id='x' value='Ana'></main>",
    "<main><input value='Ana' id='x'></main>",
    Want::Same
);
page_case!(
    indentation_and_html_spaces_are_not_a_change,
    "<main><p>Ana has work</p><p>Today</p></main>",
    "<main><p>Ana has work</p><p>Today</p></main>",
    "<main><p>Ana has work</p><p>Today</p></main>",
    "<main>\n <p>Ana  has\twork</p>\n<p>Today</p> </main>",
    Want::Same
);
page_case!(
    entities_decode_without_folding_names,
    "<main>O'Neil</main>",
    "<main>O'Neil</main>",
    "<main>O'Neil</main>",
    "<main>O&#39;Neil</main>",
    Want::Same
);
page_case!(
    pre_whitespace_is_meaningful,
    "<main><pre>x  y</pre></main>",
    "<main><pre>x  y</pre></main>",
    "<main><pre>x  y</pre></main>",
    "<main><pre>x y</pre></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    textarea_whitespace_is_meaningful,
    "<main><textarea>x\ny</textarea></main>",
    "<main><textarea>x\ny</textarea></main>",
    "<main><textarea>x\ny</textarea></main>",
    "<main><textarea>x y</textarea></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    input_value_whitespace_is_meaningful,
    "<main><input value=' x '></main>",
    "<main><input value=' x '></main>",
    "<main><input value=' x '></main>",
    "<main><input value='x'></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    inline_word_boundary_is_meaningful,
    "<main>Ana <b>Maria</b></main>",
    "<main>Ana <b>Maria</b></main>",
    "<main>Ana <b>Maria</b></main>",
    "<main>Ana<b>Maria</b></main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    nonbreaking_space_is_not_html_whitespace,
    "<main>Ana Maria</main>",
    "<main>Ana Maria</main>",
    "<main>Ana Maria</main>",
    "<main>Ana&nbsp;Maria</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    untouched_uses_new_base_not_old_base,
    "<main>Old words</main>",
    "<main>Old words</main>",
    "<main>New words</main>",
    "<main>New words</main>",
    Want::Same
);
page_case!(
    untouched_content_change_fails,
    "<main>Handed in</main>",
    "<main>Handed in</main>",
    "<main>Handed in</main>",
    "<main>Missing</main>",
    Want::Fail(ReasonKind::UntouchedContent)
);
page_case!(
    identical_wish_delta_survives_release_change,
    "<main><p>Old</p></main>",
    "<main><p>Old</p><b>Steps</b></main>",
    "<main><p>New</p></main>",
    "<main><p>New</p><b>Steps</b></main>",
    Want::Same
);
page_case!(
    touched_redesign_needs_person_even_when_check_passes,
    "<main>Task</main>",
    "<main>Task<b>Steps</b></main>",
    "<main>Task</main>",
    "<main>Task<section>Steps</section></main>",
    Want::Review(ReasonKind::Redesign)
);
page_case!(
    old_page_cannot_erase_the_release_delta,
    "<main><p>Old</p></main>",
    "<main><p>Old</p><b>Steps</b></main>",
    "<main><p>New</p></main>",
    "<main><p>Old</p><b>Steps</b></main>",
    Want::Review(ReasonKind::Redesign)
);

#[test]
fn menu_touch_does_not_exempt_main_content() {
    let mut input = fixture(
        "<nav id='menu'>Tasks</nav><main>Handed in</main>",
        "<nav id='menu'>Tasks Week</nav><main>Handed in</main>",
        "<nav id='menu'>Tasks New</nav><main>Handed in</main>",
        "<nav id='menu'>Tasks New Week</nav><main>Missing</main>",
    );
    input.pages[0].shared_parts = vec!["menu".into()];
    let result = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    let page = &result.pages[&key("/tasks")];
    assert_eq!(page.classification, Classification::Untouched);
    assert_verdict(&page.main, Want::Fail(ReasonKind::UntouchedContent));
    assert!(page.shared.contains_key("menu"));
}

#[test]
fn unchanged_shared_footer_is_strict_on_a_touched_page() {
    let mut input = fixture(
        "<main>Task</main><footer id='footer'>Private</footer>",
        "<main>Steps</main><footer id='footer'>Private</footer>",
        "<main>Task</main><footer id='footer'>Private</footer>",
        "<main>Steps</main><footer id='footer'>Public</footer>",
    );
    input.pages[0].shared_parts = vec!["footer".into()];
    let result = check(&input, Want::Fail(ReasonKind::UntouchedContent));
    assert_verdict(
        &result.pages[&key("/tasks")].shared["footer"],
        Want::Fail(ReasonKind::UntouchedContent),
    );
}

#[test]
fn shared_part_wish_delta_is_compared_separately() {
    let mut input = fixture(
        "<nav id='menu'><a>A</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>Week</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>New</a></nav><main>Task</main>",
        "<nav id='menu'><a>A</a><a>New</a><a>Week</a></nav><main>Task</main>",
    );
    input.pages[0].shared_parts = vec!["menu".into()];
    let result = check(&input, Want::Same);
    assert_eq!(
        result.pages[&key("/tasks")].classification,
        Classification::Untouched
    );
    assert_eq!(result.pages[&key("/tasks")].shared["menu"], Verdict::Same);
}

#[test]
fn duplicate_shared_part_cannot_hide_main_content() {
    let mut input = plain();
    input.pages[0].shared_parts = vec!["menu".into()];
    html(
        &mut input.b_plus,
        "<nav id='menu'>A</nav><main id='menu'>Leak</main>",
    );
    check(&input, Want::Review(ReasonKind::InvalidHtml));
}

#[test]
fn style_only_wish_is_touched_and_keeps_its_delta() {
    let mut input = plain();
    for run in [&mut input.a, &mut input.a2, &mut input.b] {
        first(run)
            .styles
            .insert("/app.css".into(), b"p{font-size:16px}".to_vec());
    }
    for run in [&mut input.a_plus, &mut input.b_plus] {
        first(run)
            .styles
            .insert("/app.css".into(), b"p{font-size:20px}".to_vec());
    }
    let result = check(&input, Want::Same);
    assert_eq!(result.pages[&key("/tasks")].styles, Verdict::Same);
}

#[test]
fn untouched_style_change_fails() {
    let mut input = plain();
    first(&mut input.b_plus)
        .styles
        .insert("/app.css".into(), b"body{display:none}".to_vec());
    let result = check(&input, Want::Fail(ReasonKind::StylesChanged));
    assert_verdict(
        &result.pages[&key("/tasks")].styles,
        Want::Fail(ReasonKind::StylesChanged),
    );
}

#[test]
fn lost_style_wish_needs_person_with_passing_check() {
    let mut input = plain();
    first(&mut input.a_plus)
        .styles
        .insert("/wish.css".into(), b"p{font-size:20px}".to_vec());
    check(&input, Want::Review(ReasonKind::Redesign));
}
