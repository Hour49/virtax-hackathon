//! The data endpoint: `contracts/class-app-v1` over HTTP, for the doorman alone.

use super::site::{Answered, Site, not_built};
use http::Request;
use std::sync::Arc;
use yours_access::Access;
use yours_core::secret::Secret;

/// The key that the doorman and `control` share.
pub const KEY_HEADER: &str = "x-doorman-key";
/// The machine that virtax named to the doorman.
pub const MACHINE_HEADER: &str = "x-vm-id";

/// Checks the doorman's key first, then reads the operation and asks `Access`. Everything that is not
/// a success gets `yours_access::Error::guest`, also a save whose outcome we don't know: the router
/// hears of that from `Access::end` and tells the person.
pub struct DataEndpoint {
    _key: Secret<String>,
    _access: Arc<Access>,
}

impl DataEndpoint {
    pub fn new(key: Secret<String>, access: Arc<Access>) -> Self {
        Self {
            _key: key,
            _access: access,
        }
    }
}

impl Site for DataEndpoint {
    fn answer<'a>(&'a self, _: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async { not_built() })
    }
}
