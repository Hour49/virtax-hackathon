//! The places on a page that somebody can point at, and a copy of the page in which each of them is a link of ours (spec 12,
//! part 2). The page comes from a version, so nothing of it is in the copy that isn't on a list of ours.

use crate::TooMuch;

/// A page as somebody points at it.
pub struct Pointed {
    page: Option<String>,
    places: Vec<String>,
    styles: Vec<String>,
}

/// `known` are the names of the app. Nothing else can come out as a name.
pub fn point(_html: &[u8], _known: &[&str]) -> Result<Pointed, TooMuch> {
    // Spec 12, part 2, is not built yet.
    Err(TooMuch)
}

impl Pointed {
    /// The first heading, if it is a known name.
    pub fn page(&self) -> Option<&str> {
        self.page.as_deref()
    }

    /// The name of each place, in the order of the page. Its number is its place in this list, and in the link
    /// `/place/<number>` of the copy.
    pub fn places(&self) -> &[String] {
        &self.places
    }

    /// The style files that the page names, as paths of its own address.
    pub fn styles(&self) -> &[String] {
        &self.styles
    }

    /// The whole copy, with what stands in these style files. `here`: the place with the ring around it.
    pub fn copy(&self, _styles: &[&str], _here: Option<usize>) -> String {
        String::new()
    }
}
