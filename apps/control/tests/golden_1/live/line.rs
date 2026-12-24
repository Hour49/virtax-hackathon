//! What the ledger says, as one line of JSON, for the scripts in `evidence/golden-1`.

use control::updates::OwnersUpdate;
use serde_json::json;
use yours_core::ports::ledger::{Ledger, LedgerError};

/// `update`: the owner's one, if this program has updates. `standing` is what the owner's page knows of it.
pub async fn of(ledger: &dyn Ledger, update: Option<&OwnersUpdate>) -> Result<String, LedgerError> {
    let standing = update.map(|one| format!("{:?}", one.standing()));
    let line = json!({
        "versions": ledger.versions().await?,
        "machines": ledger.machines_there().await?,
        "operations": ledger.open_operations().await?,
        "updates": ledger.updates().await?,
        "standing": standing,
    });
    Ok(line.to_string())
}
