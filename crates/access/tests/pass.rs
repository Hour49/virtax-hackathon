#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod support;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use support::*;
use yours_access::{Error, sign, verify};
use yours_core::access::Refusal;
use yours_core::formats::pass::Pass;
use yours_core::secret::Secret;
use yours_testkit::build::at;
use yours_testkit::system::FakeClock;

fn check(wire: &Secret<String>) -> Result<Pass, Error> {
    verify(&key(), wire, &FakeClock::new(at(1_798_027_200)))
}

fn good() -> Value {
    example("valid-current")
}

fn assert_invalid_and_control(wire: Secret<String>) {
    let bad = check(&wire);
    let control = check(&signed(&good()));
    assert_eq!(bad, Err(invalid()));
    assert_eq!(control, Ok(serde_json::from_value(good()).unwrap()));
}

#[test]
fn signer_matches_independent_wire_verifier() {
    let pass: Pass = serde_json::from_value(good()).unwrap();
    let result = sign(&key(), &pass);
    assert!(result.is_ok(), "signer must exist: {result:?}");
    let wire = result.unwrap();
    let parts: Vec<_> = wire.expose().split('.').collect();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], "v1");
    assert!(!wire.expose().contains('='));
    assert!(wire.expose().len() <= 4096);
    let payload: Value =
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(payload, good());
    let bytes = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
    assert_eq!(bytes.len(), 32);
    let mut tag = Hmac::<Sha256>::new_from_slice(key().expose()).unwrap();
    tag.update(format!("v1.{}", parts[1]).as_bytes());
    assert!(tag.verify_slice(&bytes).is_ok());
    assert_eq!(format!("{wire:?} {wire}"), "[hidden] [hidden]");
}

macro_rules! example_test {
    ($name:ident, $file:literal, valid) => {
        #[test]
        fn $name() {
            let value = example($file);
            assert_eq!(
                check(&signed(&value)),
                Ok(serde_json::from_value(value).unwrap())
            );
        }
    };
    ($name:ident, $file:literal, invalid) => {
        #[test]
        fn $name() {
            assert_invalid_and_control(signed(&example($file)));
        }
    };
}
example_test!(contract_current, "valid-current", valid);
example_test!(contract_trial, "valid-trial", valid);
example_test!(contract_main, "valid-main", valid);
example_test!(contract_zero_epoch, "invalid-zero-epoch", invalid);
example_test!(contract_missing_machine, "invalid-missing-machine", invalid);
example_test!(
    contract_reversed_lifetime,
    "invalid-expires-before-issued",
    invalid
);
example_test!(
    contract_lifetime_over_sixty,
    "invalid-lifetime-over-60",
    invalid
);

fn tampered(field: &str, replacement: Value) -> Secret<String> {
    let original = signed(&good());
    let tag = original.expose().rsplit('.').next().unwrap();
    let mut value = good();
    value[field] = replacement;
    Secret::new(format!(
        "v1.{}.{tag}",
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&value).unwrap())
    ))
}

macro_rules! changed {
    ($($name:ident, $field:literal, $value:expr);+ $(;)?) => {$ (
        #[test]
        fn $name() { assert_invalid_and_control(tampered($field, json!($value))); }
    )+ };
}
changed! {
    changed_format_version, "version", 2;
    changed_person, "person", "pupil-2";
    changed_app_version, "app_version", "another-version";
    changed_epoch, "epoch", 3;
    changed_release, "release", "release-2";
    changed_machine, "machine", "machine-2";
    changed_action, "action", "b".repeat(64);
    changed_page_request, "request", "request-2";
    changed_issued_at, "issued_at", 1_798_027_199_u64;
    changed_expires, "expires", 1_798_027_259_u64;
}

#[test]
fn every_signature_byte_is_checked() {
    let original = signed(&good());
    let (body, tag) = original.expose().rsplit_once('.').unwrap();
    let tag = URL_SAFE_NO_PAD.decode(tag).unwrap();
    let results: Vec<_> = (0..32)
        .map(|i| {
            let mut changed = tag.clone();
            changed[i] ^= 1;
            check(&Secret::new(format!(
                "{body}.{}",
                URL_SAFE_NO_PAD.encode(changed)
            )))
        })
        .collect();
    assert_eq!(results, vec![Err(invalid()); 32]);
    assert_eq!(
        check(&original),
        Ok(serde_json::from_value(good()).unwrap())
    );
}

#[test]
fn every_truncation_is_refused() {
    let original = signed(&good());
    let results: Vec<_> = (0..original.expose().len())
        .map(|len| check(&Secret::new(original.expose()[..len].to_owned())))
        .collect();
    assert_eq!(results, vec![Err(invalid()); original.expose().len()]);
    assert_eq!(
        check(&original),
        Ok(serde_json::from_value(good()).unwrap())
    );
}

#[test]
fn another_process_key_does_not_verify() {
    let bytes = serde_json::to_vec(&good()).unwrap();
    assert_invalid_and_control(signed_bytes(&bytes, &Secret::new([91; 32])));
}

#[test]
fn unknown_wire_prefix_is_refused_even_when_signed() {
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&good()).unwrap());
    assert_invalid_and_control(tagged(&format!("v2.{payload}"), &key()));
}

#[test]
fn unknown_claim_format_is_refused_even_when_signed() {
    let mut value = good();
    value["version"] = json!(2);
    assert_invalid_and_control(signed(&value));
}

#[test]
fn signed_unknown_world_and_trial_claims_are_refused() {
    for (field, value) in [("world", json!("live")), ("trial", json!(true))] {
        let mut claims = good();
        claims[field] = value;
        assert_invalid_and_control(signed(&claims));
    }
}

#[test]
fn every_required_claim_must_be_present_even_when_signed() {
    let fields = good();
    let results: Vec<_> = fields
        .as_object()
        .unwrap()
        .keys()
        .map(|field| {
            let mut value = good();
            value.as_object_mut().unwrap().remove(field);
            check(&signed(&value))
        })
        .collect();
    assert_eq!(results, vec![Err(invalid()); 10]);
}

#[test]
fn duplicate_claims_are_refused_even_when_equal_and_signed() {
    let value = good();
    let results: Vec<_> = value
        .as_object()
        .unwrap()
        .iter()
        .map(|(field, content)| {
            let mut text = serde_json::to_string(&value).unwrap();
            text.pop();
            text.push_str(&format!(",{field:?}:{content}}}"));
            check(&signed_bytes(text.as_bytes(), &key()))
        })
        .collect();
    assert_eq!(results, vec![Err(invalid()); 10]);
}

#[test]
fn raw_received_json_bytes_are_verified_without_reserialization() {
    let value = good();
    let pretty = serde_json::to_string_pretty(&value).unwrap();
    let wire = signed_bytes(pretty.as_bytes(), &key());
    assert_eq!(check(&wire), Ok(serde_json::from_value(value).unwrap()));
}

#[test]
fn equivalent_json_cannot_borrow_the_compact_payload_tag() {
    let original = signed(&good());
    let (_, tag) = original.expose().rsplit_once('.').unwrap();
    let pretty = serde_json::to_string_pretty(&good()).unwrap();
    assert_invalid_and_control(Secret::new(format!(
        "v1.{}.{tag}",
        URL_SAFE_NO_PAD.encode(pretty)
    )));
}

#[test]
fn largest_canonical_header_below_limit_is_accepted() {
    // v1. + 4,048 payload characters + . + 43 tag characters = 4,095 bytes.
    // 4,096 cannot be a canonical v1 header: payload length would be 1 mod 4.
    let mut bytes = serde_json::to_vec(&good()).unwrap();
    bytes.resize(3036, b' ');
    let wire = signed_bytes(&bytes, &key());
    assert_eq!(wire.expose().len(), 4095);
    assert_eq!(check(&wire), Ok(serde_json::from_value(good()).unwrap()));
}

#[test]
fn first_canonical_header_above_limit_is_refused() {
    let mut bytes = serde_json::to_vec(&good()).unwrap();
    bytes.resize(3037, b' ');
    let wire = signed_bytes(&bytes, &key());
    assert_eq!(wire.expose().len(), 4097);
    assert_invalid_and_control(wire);
}

#[test]
fn malformed_wire_encodings_are_refused() {
    let original = signed(&good());
    let parts: Vec<_> = original.expose().split('.').collect();
    let cases = [
        String::new(),
        "v1..".to_owned(),
        format!("{}.extra", original.expose()),
        format!("v1.{}=.{}", parts[1], parts[2]),
        format!("{}=", original.expose()),
        format!("v1.+{}.{}", parts[1], parts[2]),
        format!("v1.{}.short", parts[1]),
        format!("v1.{}.{}A", parts[1], parts[2]),
        format!(" {}", original.expose()),
        format!("{}\n", original.expose()),
        "x".repeat(4096),
    ];
    let results: Vec<_> = cases
        .into_iter()
        .map(|text| check(&Secret::new(text)))
        .collect();
    assert_eq!(results, vec![Err(invalid()); 11]);
}

#[test]
fn noncanonical_base64_trailing_bits_are_refused() {
    let original = signed(&good());
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bytes = original.expose().as_bytes().to_vec();
    let last = bytes.last_mut().unwrap();
    let index = alphabet.iter().position(|byte| byte == last).unwrap();
    *last = alphabet[index + 1]; // Changes only the unused low bits of a 32-byte tag.
    assert_invalid_and_control(Secret::new(String::from_utf8(bytes).unwrap()));
}

#[test]
fn signed_invalid_json_and_utf8_are_refused() {
    let results: Vec<_> = [b"null".as_slice(), b"[]", b"{", b"\xff", b"{} trailing"]
        .into_iter()
        .map(|bytes| check(&signed_bytes(bytes, &key())))
        .collect();
    assert_eq!(results, vec![Err(invalid()); 5]);
}

#[test]
fn signed_invalid_claim_types_and_bounds_are_refused() {
    let cases = [
        ("person", json!("")),
        ("person", json!("p".repeat(65))),
        ("person", json!("Pupil")),
        ("epoch", json!(0)),
        ("epoch", json!(9_007_199_254_740_992_u64)),
        ("epoch", json!(2.5)),
        ("issued_at", json!(-1)),
        ("expires", json!(1_798_027_200_u64)),
        ("expires", json!(1_798_027_261_u64)),
        ("action", json!("a".repeat(63))),
        ("action", json!("A".repeat(64))),
        ("machine", Value::Null),
        ("version", json!("1")),
    ];
    let results: Vec<_> = cases
        .into_iter()
        .map(|(field, replacement)| {
            let mut value = good();
            value[field] = replacement;
            check(&signed(&value))
        })
        .collect();
    assert_eq!(results, vec![Err(invalid()); 13]);
}

#[test]
fn exact_time_boundaries_use_the_clock_port() {
    let wire = signed(&good());
    let clock = FakeClock::new(at(1_798_027_199));
    let before = verify(&key(), &wire, &clock);
    clock.pass(1);
    let issued = verify(&key(), &wire, &clock);
    clock.pass(59);
    let last = verify(&key(), &wire, &clock);
    clock.pass(1);
    let expired = verify(&key(), &wire, &clock);
    let pass: Pass = serde_json::from_value(good()).unwrap();
    assert_eq!(
        (before, issued, last, expired),
        (
            Err(Error::Refused(Refusal::PassExpired)),
            Ok(pass.clone()),
            Ok(pass),
            Err(Error::Refused(Refusal::PassExpired)),
        )
    );
}
