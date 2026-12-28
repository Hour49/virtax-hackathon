//! How a session gets from `app` to `try` and `manage`, which are other sites for a browser.

use super::answers::{see, set_cookie};
use super::codes::{Code, To};
use super::{ASK_COOKIE, Answer, Frame, HAND_OVER, LONGEST_PATH, Or, SESSION_COOKIE, TAKE_CODE};
use crate::router::{cookie, field};
use http::{Method, Request, StatusCode};
use yours_core::ids::Hash;
use yours_core::ports::live::Session;
use yours_core::secret::Secret;

/// The title and the reason. The frame with the app says the same when its session is over.
pub(super) const SIGNED_OUT: (&str, &str) = (
    "You are not signed in here any more",
    "This happens after signing out or choosing another person in this browser, or after a long time.",
);

impl Frame {
    /// The browser asks on `try` or `manage`. `Err` sends it on its way to `app`, or back from there. A form of
    /// ours can't go there, because `form-action 'self'` stops it without a word, so it gets a page that says
    /// it.
    pub(super) async fn arrives(&self, request: &Request<Vec<u8>>, to: To) -> Or<Session> {
        let is_page = request.method() == Method::GET;
        if is_page && request.uri().path() == TAKE_CODE {
            return Err(self.take_code(request, to));
        }
        let key = cookie(request.headers(), SESSION_COOKIE);
        if let Some(session) = self.known(key).await? {
            return Ok(session);
        }
        if !is_page && self.is_form_from(request, to.label()) {
            let (title, why) = SIGNED_OUT;
            let text = format!("Nothing was changed. {why}");
            return Err(self.says(StatusCode::FORBIDDEN, title, &text));
        }
        let path = request.uri().path_and_query().map(|path| path.as_str());
        let path = path.filter(|path| is_page && is_plain(path)).unwrap_or("/");
        let number = self.random();
        let mut answer = see(&format!(
            "{}{HAND_OVER}?to={}&ask={}",
            self.origin("app"),
            to.label(),
            Hash::of(number.as_bytes()).as_str()
        ));
        set_cookie(&mut answer, ASK_COOKIE, &format!("{number}{path}"), None);
        Err(Box::new(answer))
    }

    /// On `app`. A code that somebody else's link asked for works only with that one's cookie.
    pub(super) async fn hand_over(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        let query = request.uri().query().unwrap_or_default().as_bytes();
        let to = field(query, "to").and_then(|to| To::from_label(&to));
        let (Some(to), Some(asked)) = (to, field(query, "ask")) else {
            return Err(self.nothing_here());
        };
        let asked = Hash::new(asked).map_err(|_| self.nothing_here())?;
        let key = cookie(request.headers(), SESSION_COOKIE);
        let Some(session) = self.known(key).await? else {
            return Ok(see("/"));
        };
        let code = self.random();
        let answer = see(&format!(
            "{}{TAKE_CODE}?code={code}",
            self.origin(to.label())
        ));
        let now = self.outside.clock.now();
        let new = Code {
            code: Secret::new(code),
            to,
            asked,
            session,
            until: now.plus(self.settings.code_life.as_secs()),
        };
        self.codes.add(new, now);
        Ok(answer)
    }

    fn take_code(&self, request: &Request<Vec<u8>>, to: To) -> Box<Answer> {
        let now = self.outside.clock.now();
        let code = field(request.uri().query().unwrap_or_default().as_bytes(), "code");
        let ask = cookie(request.headers(), ASK_COOKIE).and_then(|ask| ask.split_at_checked(32));
        let taken = code.zip(ask).and_then(|(code, (number, path))| {
            let asked = Hash::of(number.as_bytes());
            let session = self.codes.take(&code, to, &asked, now)?;
            Some((session, path))
        });
        let Some((session, path)) = taken else {
            return self.says(
                StatusCode::FORBIDDEN,
                "This link does not work any more",
                "It works once, and only for a short time.",
            );
        };
        let mut answer = see(if is_plain(path) { path } else { "/" });
        let left = session.until.since(now);
        set_cookie(
            &mut answer,
            SESSION_COOKIE,
            session.key.expose(),
            Some(left),
        );
        set_cookie(&mut answer, ASK_COOKIE, "", Some(0));
        Box::new(answer)
    }
}

/// A path that can be put into a cookie and a redirect, and stays on the address.
fn is_plain(path: &str) -> bool {
    path.starts_with('/')
        && !path.starts_with("//")
        && path.len() <= LONGEST_PATH
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-.~?=&%".contains(&b))
}
