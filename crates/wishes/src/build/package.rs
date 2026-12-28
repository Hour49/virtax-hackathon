//! What the questions to the AI say about the app of a package (spec 10).

use yours_core::access::Role;
use yours_core::ids::PersonId;

/// All of it comes from the owner's folder. The AI reads the four texts as they are.
#[derive(Debug, Clone)]
pub struct Package {
    /// `about.md`: what the app is, who sees what, and how its code is built.
    pub about: String,
    /// `contract.json`.
    pub contract: String,
    /// `data.json`.
    pub data: String,
    /// `names.json`, a document like `contracts/check/app-names.json`.
    pub names: String,
    pub people: Vec<Somebody>,
    /// What people have written as names and titles in the test data. None of them may stand in a name of a check.
    pub titles: Vec<String>,
}

/// One person of the test data.
#[derive(Debug, Clone)]
pub struct Somebody {
    pub id: PersonId,
    pub name: String,
    /// All that they are in their groups, taken together.
    pub role: Role,
}
