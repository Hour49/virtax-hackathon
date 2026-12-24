use super::Visit;
use crate::policy::clicks::{Clicks, ClicksError, Origin};

const HEAD: &str = r#"{"format":1,"origin":"invented","about":"two people","ends":100}"#;

fn read(lines: &[&str]) -> Result<Clicks, ClicksError> {
    Clicks::read(&lines.join("\n"))
}

#[test]
fn a_file_is_read() {
    let visit = |at, until, who: &str| Visit {
        at,
        until,
        who: who.to_owned(),
    };
    let lines = [
        HEAD,
        r#"{"at":0,"who":"ana"}"#,
        r#"{"at":5,"who":"ben","until":70}"#,
        r#"{"at":5,"who":"ana"}"#,
        r#"{"at":100,"who":"ben"}"#,
    ];
    let expected = Clicks {
        origin: Origin::Invented,
        about: "two people".to_owned(),
        ends: 100,
        visits: vec![
            visit(0, 0, "ana"),
            visit(5, 70, "ben"),
            visit(5, 5, "ana"),
            visit(100, 100, "ben"),
        ],
    };
    assert_eq!(read(&lines), Ok(expected.clone()));
    // With the last line ended or not.
    assert_eq!(Clicks::read(&(lines.join("\n") + "\n")), Ok(expected));
    let recorded = HEAD.replace("invented", "recorded");
    assert_eq!(read(&[&recorded]).unwrap().origin, Origin::Recorded);
}

/// A file that is half wrong would give numbers that look right.
#[test]
fn a_wrong_file_is_refused_with_the_line() {
    let without_origin = HEAD.replace(r#""origin":"invented","#, "");
    let other_origin = HEAD.replace("invented", "real");
    let other_format = HEAD.replace("\"format\":1", "\"format\":2");
    let good = r#"{"at":50,"who":"ana"}"#;
    for (line, lines) in [
        (1, vec![""]),
        (1, vec![good]),
        (1, vec![without_origin.as_str(), good]),
        (1, vec![other_origin.as_str(), good]),
        (1, vec![other_format.as_str(), good]),
        (3, vec![HEAD, good, r#"{"at":49,"who":"ana"}"#]),
        (3, vec![HEAD, good, r#"{"at":101,"who":"ana"}"#]),
        (3, vec![HEAD, good, r#"{"at":60,"who":"ana","until":59}"#]),
        (3, vec![HEAD, good, r#"{"at":60,"who":"ana","until":101}"#]),
        (3, vec![HEAD, good, r#"{"at":60,"who":""}"#]),
        (3, vec![HEAD, good, r#"{"at":60}"#]),
        (3, vec![HEAD, good, r#"{"at":60,"who":"ana","untill":70}"#]),
        (3, vec![HEAD, good, r#"{"at":60,"who":"an"#]),
        (3, vec![HEAD, good, "", good]),
    ] {
        match read(&lines) {
            Err(ClicksError::Line { line: said, .. }) => assert_eq!(said, line, "{lines:?}"),
            other => panic!("{lines:?} gave {other:?}"),
        }
    }
}
