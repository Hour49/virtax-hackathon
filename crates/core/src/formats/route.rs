//! The same local-route rules as `contracts/rules.py`, after one strict percent decoding.

pub(super) fn valid(text: &str) -> bool {
    if text.len() > 512
        || !text.starts_with('/')
        || !text.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'_' | b'/' | b'?' | b'=' | b'&' | b'.' | b'-' | b'%')
        })
    {
        return false;
    }
    let Some(decoded) = decode(text) else {
        return false;
    };
    if decoded.starts_with("//")
        || decoded.contains(['\\', '%', '#'])
        || decoded.bytes().any(|byte| byte < 32 || byte == 127)
    {
        return false;
    }
    // Cut before decoding: an encoded question mark belongs to the path.
    let path = text.split('?').next().and_then(decode);
    path.is_some_and(|path| !path.split('/').any(|part| matches!(part, "." | "..")))
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let mut decoded = Vec::with_capacity(text.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
        } else {
            decoded.push(byte);
        }
    }
    String::from_utf8(decoded).ok()
}
