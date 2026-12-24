//! Form identity is issued here, never trusted from the guest. Hashing keeps the original bytes.

use super::{GivenBack, OurPage, Typed};
use yours_core::ids::{ActionId, FormId, Hash};

pub(super) struct Form {
    pub id: Result<FormId, InvalidForm>,
    pub typed: Typed,
}

#[derive(Debug, thiserror::Error)]
#[error("the form ID is missing, repeated or malformed")]
pub(super) struct InvalidForm;

pub(super) fn parse(body: &[u8]) -> Form {
    let mut typed = Vec::new();
    let mut ids = Vec::new();
    for pair in body
        .split(|byte| *byte == b'&')
        .filter(|pair| !pair.is_empty())
    {
        let mut parts = pair.splitn(2, |byte| *byte == b'=');
        let name = decode(parts.next().unwrap_or_default());
        let value = decode(parts.next().unwrap_or_default());
        if name == "_form_id" {
            ids.push(value);
        } else {
            typed.push((name, value));
        }
    }
    let id = match ids.as_slice() {
        [id] => FormId::new(id).map_err(|_| InvalidForm),
        _ => Err(InvalidForm),
    };
    Form {
        id,
        typed: Typed(typed),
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

impl Form {
    pub fn give_back(&self, why: GivenBack) -> OurPage {
        OurPage::GivenBack {
            why,
            typed: self.typed.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_keeps_duplicate_fields_and_treats_encoded_names_as_names() {
        let form = parse(b"x=caf%C3%A9+%26&x=two&%5fform_id=bad&_form_id=bad&empty=&raw=%xy");
        assert!(form.id.is_err());
        assert_eq!(
            form.typed.0,
            vec![
                ("x".into(), "café &".into()),
                ("x".into(), "two".into()),
                ("empty".into(), "".into()),
                ("raw".into(), "%xy".into()),
            ]
        );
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
