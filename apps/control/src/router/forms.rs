//! Form identity is issued here, never trusted from the guest. Hashing keeps the original bytes.

use super::{GivenBack, OurPage, Typed};
use yours_core::ids::{ActionId, FormId, Hash};

const FORM_ID: &str = "_form_id";
/// More than any form of ours or of an app has. A megabyte of `a&a&a` would become half a million
/// fields, and 64 MB of memory.
const MOST_FIELDS: usize = 1000;

/// Only what the router needs while a request waits or runs. What was typed stays in the body, and is
/// read again when it has to be given back.
pub(super) struct Form {
    pub id: Result<FormId, InvalidForm>,
}

#[derive(Debug, thiserror::Error)]
#[error("the form ID is missing, repeated or malformed")]
pub(super) struct InvalidForm;

#[derive(Debug, thiserror::Error)]
#[error("the form has more than {MOST_FIELDS} fields")]
pub(super) struct TooManyFields;

fn pairs(body: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let pairs = body.split(|byte| *byte == b'&');
    pairs.filter(|pair| !pair.is_empty()).map(|pair| {
        let mut parts = pair.splitn(2, |byte| *byte == b'=');
        let name = parts.next().unwrap_or_default();
        (name, parts.next().unwrap_or_default())
    })
}

/// Counts the fields before anything is decoded or copied.
pub(super) fn parse(body: &[u8]) -> Result<Form, TooManyFields> {
    if pairs(body).nth(MOST_FIELDS).is_some() {
        return Err(TooManyFields);
    }
    let mut ids = pairs(body).filter(|(name, _)| decode(name) == FORM_ID);
    let id = match (ids.next(), ids.next()) {
        (Some((_, id)), None) => FormId::new(decode(id)).map_err(|_| InvalidForm),
        (Some(_), Some(_)) | (None, _) => Err(InvalidForm),
    };
    Ok(Form { id })
}

/// The value of this field, if it is there once. A query has the same form as a body.
pub(crate) fn field(body: &[u8], name: &str) -> Option<String> {
    let mut found = pairs(body).filter(|(known, _)| decode(known) == name);
    match (found.next(), found.next()) {
        (Some((_, value)), None) => Some(decode(value)),
        (Some(_), Some(_)) | (None, _) => None,
    }
}

/// Call it only for a body that `parse` took.
pub(super) fn typed(body: &[u8]) -> Typed {
    let fields = pairs(body).map(|(name, value)| (decode(name), decode(value)));
    Typed(fields.filter(|(name, _)| name != FORM_ID).collect())
}

pub(super) fn give_back(why: GivenBack, body: &[u8]) -> OurPage {
    OurPage::GivenBack {
        why,
        typed: typed(body),
    }
}

fn decode(bytes: &[u8]) -> String {
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut bytes = bytes.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'+' => decoded.push(b' '),
            b'%' => {
                let mut next = bytes.clone();
                let high = next.next().and_then(|b| char::from(b).to_digit(16));
                let low = next.next().and_then(|b| char::from(b).to_digit(16));
                if let (Some(high), Some(low)) = (high, low) {
                    decoded.push((high * 16 + low) as u8);
                    bytes = next;
                } else {
                    decoded.push(byte);
                }
            }
            _ => decoded.push(byte),
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub(super) fn action(
    form: &FormId,
    path: &str,
    body: &[u8],
) -> Result<ActionId, serde_json::Error> {
    let encoded = base64_url(body);
    let bytes = serde_json::to_vec(&[form.as_str(), "POST", path, &encoded])?;
    Ok(ActionId(Hash::of(&bytes)))
}

fn base64_url(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().saturating_mul(4).div_ceil(3));
    let (mut bits, mut count) = (0_u32, 0);
    for byte in bytes {
        bits = (bits << 8) | u32::from(*byte);
        count += 8;
        while count >= 6 {
            count -= 6;
            text.push(base64_digit(((bits >> count) & 63) as u8));
        }
    }
    if count > 0 {
        text.push(base64_digit(((bits << (6 - count)) & 63) as u8));
    }
    text
}

fn base64_digit(digit: u8) -> char {
    char::from(match digit {
        0..=25 => b'A' + digit,
        26..=51 => b'a' + (digit - 26),
        52..=61 => b'0' + (digit - 52),
        62 => b'-',
        _ => b'_',
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_keeps_duplicate_fields_and_treats_encoded_names_as_names() {
        let body = b"x=caf%C3%A9+%26&x=two&%5fform_id=bad&_form_id=bad&empty=&raw=%xy";
        assert!(parse(body).unwrap().id.is_err());
        assert_eq!(
            typed(body).0,
            vec![
                ("x".into(), "café &".into()),
                ("x".into(), "two".into()),
                ("empty".into(), "".into()),
                ("raw".into(), "%xy".into()),
            ]
        );
    }

    #[test]
    fn a_thousand_fields_are_counted_before_they_are_read() {
        let fields = |count: usize| vec!["a"; count].join("&");
        assert!(parse(fields(1000).as_bytes()).is_ok());
        assert!(parse(fields(1001).as_bytes()).is_err());
        // Empty ones cost nothing.
        assert!(parse("&".repeat(1 << 20).as_bytes()).is_ok());
    }

    #[test]
    fn base64_uses_the_url_alphabet_without_padding() {
        for (bytes, expected) in [
            (b"".as_slice(), ""),
            (b"f", "Zg"),
            (b"fo", "Zm8"),
            (b"foo", "Zm9v"),
            (&[251, 255, 255], "-___"),
        ] {
            assert_eq!(base64_url(bytes), expected);
        }
    }

    #[test]
    fn action_keeps_encoding_and_target_distinct() {
        let id = FormId::new("00000000000000000000000000000001").unwrap();
        let first = action(&id, "/save", b"x=a+b").unwrap();
        assert_ne!(first, action(&id, "/save", b"x=a%20b").unwrap());
        assert_ne!(first, action(&id, "/other", b"x=a+b").unwrap());
        assert_eq!(first, action(&id, "/save", b"x=a+b").unwrap());
    }
}
