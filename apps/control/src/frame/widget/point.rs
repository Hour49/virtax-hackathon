//! What the panel needs from the router when somebody points at a place (spec 12, part 2b). All of it only for a view of this
//! session.

use crate::frame::Frame;
use crate::router::PointedAt;
use yours_core::ports::live::Session;
use yours_core::secret::Secret;
use yours_pages::point::Pointed;

impl Frame {
    /// A style file of the page in that frame, by its path. `None`: the copy looks plainer without it.
    pub async fn style_again(&self, session: &Session, label: &str, path: &str) -> Option<String> {
        let router = &self.outside.router;
        router
            .style_again(&session.key, &self.host(label), path)
            .await
    }

    /// The code with which our script opens the copy in the second frame.
    pub fn points(
        &self,
        session: &Session,
        label: &str,
        page: Pointed,
        styles: Vec<String>,
    ) -> Option<Secret<String>> {
        let router = &self.outside.router;
        router.points(&session.key, &self.host(label), page, styles)
    }

    pub fn pointed(&self, session: &Session, label: &str) -> Option<PointedAt> {
        let router = &self.outside.router;
        router.pointed(&session.key, &self.host(label))
    }

    pub fn ends_pointing(&self, session: &Session, label: &str) {
        let router = &self.outside.router;
        router.ends_pointing(&session.key, &self.host(label));
    }
}
