//! The pass as text (`contracts/pass`): `v1.<claims>.<tag>`.

use crate::Error;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use yours_core::access::Refusal;
use yours_core::formats::pass::Pass;
use yours_core::ports::system::Clock;
use yours_core::secret::Secret;

pub(crate) type Key = Secret<[u8; 32]>;

const PREFIX: &str = "v1.";
const MAX_LENGTH: usize = 4096;

pub fn sign(key: &Key, pass: &Pass) -> Result<Secret<String>, Error> {
    let claims = serde_json::to_vec(pass).map_err(|_| Error::NotSigned)?;
    let message = format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(claims));
    let mac = mac(key, &message).ok_or(Error::NotSigned)?;
    let tag = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(Secret::new(format!("{message}.{tag}")))
}

/// Checks the text, the signature, the claims and the time. Whether the page request still runs is
/// known only to `Access`.
pub fn verify(key: &Key, wire: &Secret<String>, clock: &dyn Clock) -> Result<Pass, Error> {
    let pass = authentic(key, wire).ok_or(Refusal::PassInvalid)?;
    if pass.is_valid_at(clock.now()) {
        Ok(pass)
    } else {
        Err(Refusal::PassExpired.into())
    }
}

/// The pass, if we signed exactly this text. `None` does not say what is wrong, so nobody can log
/// it. The time is not checked here, because the decision does that in its own order.
pub(crate) fn authentic(key: &Key, wire: &Secret<String>) -> Option<Pass> {
    let wire = wire.expose();
    if wire.len() > MAX_LENGTH {
        return None;
    }
    let (message, tag) = wire.rsplit_once('.')?;
    let tag = URL_SAFE_NO_PAD.decode(tag).ok()?;
    // Compares in constant time, and before anything in the message is read.
    mac(key, message)?.verify_slice(&tag).ok()?;
    let claims = URL_SAFE_NO_PAD.decode(message.strip_prefix(PREFIX)?).ok()?;
    serde_json::from_slice(&claims).ok()
}

/// HMAC takes a key of any length, so this is never `None` in practice.
fn mac(key: &Key, message: &str) -> Option<Hmac<Sha256>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.expose()).ok()?;
    mac.update(message.as_bytes());
    Some(mac)
}
