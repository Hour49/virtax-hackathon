use super::support::*;

fn clock() -> CompareInput {
    let mut input = fixture(
        "<main><time id='clock'>10:00</time></main>",
        "<main><time id='clock'>10:02</time></main>",
        "<main><time id='clock'>10:03</time></main>",
        "<main><time id='clock'>10:04</time></main>",
    );
    html(&mut input.a2, "<main><time id='clock'>10:01</time></main>");
    input
}

#[test]
fn unapproved_control_noise_needs_person() {
    check(&clock(), Want::Review(ReasonKind::UnapprovedNoise));
}

#[test]
fn approved_noise_at_exact_place_is_ignored() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    check(&input, Want::Same);
}

#[test]
fn approval_without_control_difference_does_not_mask_candidate() {
    let mut input = clock();
    input.a2 = input.a.clone();
    input.a_plus = input.a.clone();
    input.b = input.a.clone();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    check(&input, Want::Fail(ReasonKind::UntouchedContent));
}

#[test]
fn noise_is_not_global_to_another_page() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    add_page(&mut input, "/messages");
    for run in [&mut input.a, &mut input.a2, &mut input.a_plus, &mut input.b] {
        run.pages[1].page.body = b"<main><time id='clock'>12:00</time></main>".to_vec();
    }
    input.b_plus.pages[1].page.body = b"<main><time id='clock'>13:00</time></main>".to_vec();
    check(&input, Want::Fail(ReasonKind::UntouchedContent));
}

#[test]
fn noise_is_not_global_to_another_element() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    first(&mut input.b_plus)
        .page
        .body
        .extend_from_slice(b"<time id='deadline'>13:00</time>");
    check(&input, Want::Fail(ReasonKind::UntouchedContent));
}

#[test]
fn noise_in_attribute_does_not_mask_text_or_other_attributes() {
    let mut input = fixture(
        "<main><input id='token' value='a' title='Private'></main>",
        "<main><input id='token' value='b' title='Private'></main>",
        "<main><input id='token' value='c' title='Private'></main>",
        "<main><input id='token' value='d' title='Public'></main>",
    );
    html(
        &mut input.a2,
        "<main><input id='token' value='z' title='Private'></main>",
    );
    approve(
        &mut input,
        "token",
        Field::Attribute("value".into()),
        Meaning::RandomId,
    );
    input.noise[0].kind = NoiseKind::RandomId;
    check(&input, Want::Fail(ReasonKind::UntouchedContent));
}

#[test]
fn masking_a_parent_does_not_erase_its_descendants() {
    let mut input = fixture(
        "<main><span id='clock'>10:00<b>Ana</b></span></main>",
        "<main><span id='clock'>10:00<b>Ana</b></span></main>",
        "<main><span id='clock'>10:00<b>Ana</b></span></main>",
        "<main><span id='clock'>10:02<b>Bob</b></span></main>",
    );
    html(
        &mut input.a2,
        "<main><span id='clock'>10:01<b>Ana</b></span></main>",
    );
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    check(&input, Want::Fail(ReasonKind::UntouchedContent));
}

macro_rules! protected {
    ($name:ident, $meaning:expr, $old:expr, $new:expr) => {
        #[test]
        fn $name() {
            for listed in [false, true] {
                let a = format!("<main><span id='value'>{}</span></main>", $old);
                let a2 = format!("<main><span id='value'>{}</span></main>", $new);
                let mut input = fixture(&a, &a, &a, &a);
                html(&mut input.a2, &a2);
                approve(&mut input, "value", Field::Text, $meaning);
                if !listed {
                    input.noise.clear();
                }
                check(&input, Want::Review(ReasonKind::ProtectedNoise));
            }
        }
    };
}
protected!(
    rights_are_never_control_noise,
    Meaning::Rights,
    "may hand in",
    "cannot hand in"
);
protected!(names_are_never_control_noise, Meaning::Name, "Ana", "Bob");
protected!(
    business_numbers_are_never_control_noise,
    Meaning::BusinessNumber,
    "1 day",
    "2 days"
);

#[test]
fn changing_save_count_in_controls_is_not_noise() {
    let mut input = plain();
    first(&mut input.a2).operations = vec![write("tick")];
    check(&input, Want::Review(ReasonKind::ProtectedNoise));
}

#[test]
fn listed_business_field_does_not_authorize_candidate_difference() {
    let mut input = plain();
    for run in [&mut input.a, &mut input.a2, &mut input.a_plus, &mut input.b] {
        html(run, "<main><time id='deadline'>12:00</time></main>");
    }
    html(
        &mut input.b_plus,
        "<main><time id='deadline'>13:00</time></main>",
    );
    approve(&mut input, "deadline", Field::Text, Meaning::BusinessNumber);
    check(&input, Want::Review(ReasonKind::InvalidNoiseRule));
}

#[test]
fn noise_kind_must_match_trusted_classification() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    input.noise[0].kind = NoiseKind::RandomId;
    check(&input, Want::Review(ReasonKind::InvalidNoiseRule));
}

#[test]
fn unclassified_field_cannot_be_authorized_by_page_markup() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    input.pages[0].fields.clear();
    check(&input, Want::Review(ReasonKind::InvalidNoiseRule));
}

#[test]
fn approved_place_must_be_unique() {
    let mut input = clock();
    approve(&mut input, "clock", Field::Text, Meaning::Timestamp);
    html(
        &mut input.b_plus,
        "<main><time id='clock'>10:04</time><b id='clock'>Bob</b></main>",
    );
    check(&input, Want::Review(ReasonKind::InvalidNoiseRule));
}
