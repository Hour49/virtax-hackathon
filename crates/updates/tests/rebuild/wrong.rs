//! Builds that do not make the files that they name. No honest one is like that, and no later try repairs it.

use crate::stage::HOME;
use yours_core::formats::change::{Block, FilePath};
use yours_core::ids::Hash;
use yours_core::ports::updates::TryOrder;
use yours_core::text::{Few, Text};
use yours_core::version::Build;

/// A line of somebody's code. No reason and no log may repeat it.
pub const SECRET: &str = "$secret = 'a line of the change';\n";

/// Breaks a build. The answer is the file that it is about.
pub type Breaks = fn(&mut Build) -> FilePath;

/// What is wrong, and what does it.
pub const WRONG: [(&str, Breaks); 2] = [
    ("a file has other bytes", |build| {
        let (file, hash) = build.files.iter_mut().next().unwrap();
        *hash = Hash::of(b"other bytes");
        file.clone()
    }),
    ("a block does not fit", |build| {
        let file = FilePath::new(HOME).unwrap();
        let block = Block::Edit {
            file: file.clone(),
            find: Text::new(SECRET).unwrap(),
            replace: String::new(),
        };
        build.change = Few::new(vec![block]).unwrap();
        file
    }),
];

/// The builds that the old version stands on, from the first one up, and then its own.
pub fn on_the_old_side(order: &mut TryOrder, place: usize) -> &mut Build {
    let below = &mut order.old_parent.as_mut().unwrap().builds;
    match below.get_mut(place) {
        Some(build) => build,
        None => order.old.build.as_mut().unwrap(),
    }
}
