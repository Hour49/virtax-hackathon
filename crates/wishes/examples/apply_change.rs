//! Applies a change in the form of `contracts/change` to a copy of an app, with the same code as the wish builder:
//! `apply_change CHANGE.txt APP_FOLDER`. It writes into the folder.
// It is a tool for the owner of a package. It may end with a panic.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::Path;
use std::{env, fs};
use yours_core::formats::change::{FilePath, SourceFile};
use yours_wishes::change::{apply, no_forbidden_call, parse};

fn read(app: &Path, folder: &str, files: &mut Vec<SourceFile>) {
    for entry in fs::read_dir(app.join(folder)).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let path = FilePath::new(&format!("{folder}/{name}")).unwrap();
        let content = fs::read(app.join(folder).join(name)).unwrap();
        files.push(SourceFile { path, content });
    }
}

fn main() {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let [change, app] = arguments.as_slice() else {
        panic!("apply_change CHANGE.txt APP_FOLDER")
    };
    let app = Path::new(app);
    let mut before = Vec::new();
    for folder in ["lib", "pages", "public"] {
        read(app, folder, &mut before);
    }
    let change =
        parse(&fs::read_to_string(change).unwrap()).unwrap_or_else(|error| panic!("{error}"));
    let changed = apply(&before, change.as_slice()).unwrap_or_else(|error| panic!("{error}"));
    let mut after = before.clone();
    after.retain(|file| changed.iter().all(|new| new.path != file.path));
    after.extend(changed.iter().cloned());
    if let Err(call) = no_forbidden_call(&before, &after) {
        panic!("{call:?}");
    }
    for file in changed {
        println!("{}", file.path);
        fs::write(app.join(file.path.as_str()), file.content).unwrap();
    }
}
