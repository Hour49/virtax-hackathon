//! The files of the app in this checkout.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

/// Each of these names is a file or a whole folder. The paths are seen from `app`.
pub(crate) fn below(app: &Path, names: &[&str]) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut names: Vec<_> = names.iter().map(|name| (*name).to_owned()).collect();
    while let Some(name) = names.pop() {
        let path = app.join(&name);
        if path.is_dir() {
            for entry in std::fs::read_dir(path)? {
                let last = entry?.file_name();
                names.push(format!("{name}/{}", last.to_string_lossy()));
            }
        } else {
            files.insert(name, std::fs::read(path)?);
        }
    }
    Ok(files)
}
