//! The router's passes come from the access check.

use crate::router::{Ended, OpenPage, PassError, Passes, Saves};
use yours_access::{Access, ActivePage, PageEnd};
use yours_core::ids::RequestId;
use yours_core::secret::Secret;
use yours_core::serves::World;

#[cfg(test)]
mod tests;

impl Passes for Access {
    fn open(&self, page: &OpenPage) -> Result<Secret<String>, PassError> {
        let page = ActivePage {
            pass: page.pass.clone(),
            world: World::Live,
            may_write: page.may_write,
            form: page.form.clone(),
            fixed_time: None,
        };
        Access::open(self, page).map_err(|error| PassError {
            why: error.to_string(),
        })
    }

    fn close(&self, request: &RequestId) -> Ended {
        let data_took_too_long = self.data_took_too_long(request);
        let too_many_saves = self.too_many_saves(request);
        let trial_did_not_save = self.trial_did_not_save(request);
        // The router doesn't say how the page ended, and Access uses it for the log alone.
        let saves = match self.end(request, PageEnd::Finished) {
            Err(_) => Saves::Uncertain,
            Ok(()) if too_many_saves => Saves::TooMany,
            Ok(()) if trial_did_not_save => Saves::NotInATrial,
            Ok(()) => Saves::Known,
        };
        Ended {
            saves,
            data_took_too_long,
        }
    }
}
