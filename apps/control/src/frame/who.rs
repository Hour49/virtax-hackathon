//! Who somebody is: the sign-in page, the session and its end.

use super::answers::{Page, hidden, see, set_cookie};
use super::html::escape;
use super::{Answer, BROWSER_COOKIE, FORM_ID, Frame, Or, SESSION_COOKIE, SIGN_IN};
use crate::router::{cookie, field, single};
use http::{Request, StatusCode};
use yours_core::access::Role;
use yours_core::ids::{Hash, PersonId};
use yours_core::ports::live::Session;
use yours_core::secret::Secret;

impl Frame {
    /// The session of this key, if it still runs.
    pub(super) async fn known(&self, key: Option<&str>) -> Or<Option<Session>> {
        let Some(key) = key else { return Ok(None) };
        let (key, now) = (Secret::new(key.to_owned()), self.outside.clock.now());
        let session = self.outside.live.session(&key, now).await;
        session.map_err(|error| self.failed(&error))
    }

    /// The name of a test person. Anybody else is shown by their ID.
    pub(super) fn name_of<'a>(&'a self, person: &'a PersonId) -> &'a str {
        let mut people = self.settings.people.iter();
        let known = people.find(|one| one.id == *person);
        known.map_or(person.as_str(), |one| &one.name)
    }

    /// Is this a form, and from our own page on this address (`app` or `manage`)?
    pub(super) fn is_form_from(&self, request: &Request<Vec<u8>>, label: &str) -> bool {
        let headers = request.headers();
        let kind = single(headers, "content-type").unwrap_or_default();
        let kind = kind.split(';').next().unwrap_or_default().trim();
        single(headers, "origin").is_ok_and(|origin| origin == self.origin(label))
            && kind.eq_ignore_ascii_case("application/x-www-form-urlencoded")
    }

    /// Only our own page on this address can press a button of ours there, and only with the ID that
    /// this browser got.
    pub(super) fn is_our_form(&self, request: &Request<Vec<u8>>, label: &str, id: &str) -> bool {
        self.is_form_from(request, label)
            && field(request.body(), FORM_ID).is_some_and(|sent| sent == id)
    }

    pub(super) fn wrong_form(&self) -> Box<Answer> {
        self.says(
            StatusCode::FORBIDDEN,
            "That did not work",
            "Nothing was changed. Please open the page again and try once more.",
        )
    }

    /// It keeps nothing about a stranger: the ID in the form follows from the browser's own cookie.
    pub(super) fn sign_in_page(&self, request: &Request<Vec<u8>>) -> Answer {
        let known = cookie(request.headers(), BROWSER_COOKIE).filter(|known| known.len() == 32);
        let browser = known.map_or_else(|| self.random(), str::to_owned);
        let groups = [
            (Role::Pupil, "Pupils"),
            (Role::Teacher, "Teachers"),
            (Role::Parent, "Parents"),
        ];
        let groups = groups.map(|(role, title)| self.group(role, title));
        let body = format!(
            "<main><h1>Who do you want to be?</h1>\
             <p>You are not signed in yet. This is a school app to try out. All people in it are invented, so there is no password. \
             Everybody can choose the same person as you.</p>\
             <form method=\"post\" action=\"{SIGN_IN}\" class=\"people\">{}{}</form></main>",
            hidden(&sign_in_form(&browser)),
            groups.concat()
        );
        let mut answer = self.page(&Page {
            status: StatusCode::OK,
            title: "Sign in",
            body,
            frames: None,
        });
        if known.is_none() {
            set_cookie(&mut answer, BROWSER_COOKIE, &browser, None);
        }
        if cookie(request.headers(), SESSION_COOKIE).is_some() {
            set_cookie(&mut answer, SESSION_COOKIE, "", Some(0));
        }
        answer
    }

    /// Nothing, if there is nobody with this role.
    fn group(&self, role: Role, title: &str) -> String {
        let people = self.settings.people.iter().filter(|one| one.role == role);
        let buttons: String = people
            .map(|one| {
                let (id, name) = (escape(one.id.as_str()), escape(&one.name));
                format!("<button name=\"person\" value=\"{id}\">{name}</button>")
            })
            .collect();
        if buttons.is_empty() {
            return buttons;
        }
        format!("<fieldset><legend>{title}</legend>{buttons}</fieldset>")
    }

    pub(super) async fn sign_in(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        let browser = cookie(request.headers(), BROWSER_COOKIE);
        let browser = browser.ok_or_else(|| self.wrong_form())?;
        if !self.is_our_form(request, "app", &sign_in_form(browser)) {
            return Err(self.wrong_form());
        }
        let chosen = field(request.body(), "person");
        let mut people = self.settings.people.iter();
        let person = people.find(|one| chosen.as_deref() == Some(one.id.as_str()));
        let person = person.ok_or_else(|| self.wrong_form())?;
        self.end_session(request).await?;
        let life = self.settings.session_life.as_secs();
        let session = Session {
            key: Secret::new(self.random()),
            person: person.id.clone(),
            until: self.outside.clock.now().plus(life),
        };
        let added = self.outside.live.add_session(&session).await;
        added.map_err(|error| self.failed(&error))?;
        let mut answer = see("/");
        set_cookie(
            &mut answer,
            SESSION_COOKIE,
            session.key.expose(),
            Some(life),
        );
        Ok(answer)
    }

    pub(super) async fn sign_out(&self, request: &Request<Vec<u8>>) -> Or<Answer> {
        let key = cookie(request.headers(), SESSION_COOKIE);
        if !key.is_some_and(|key| self.is_our_form(request, "app", &sign_out_form(key))) {
            return Err(self.wrong_form());
        }
        self.end_session(request).await?;
        let mut answer = see("/");
        set_cookie(&mut answer, SESSION_COOKIE, "", Some(0));
        Ok(answer)
    }

    /// Everywhere, because `try` and `manage` have the same key. If the store fails, the cookie stays.
    async fn end_session(&self, request: &Request<Vec<u8>>) -> Or<()> {
        let Some(key) = cookie(request.headers(), SESSION_COOKIE) else {
            return Ok(());
        };
        let key = Secret::new(key.to_owned());
        let ended = self.outside.live.end_session(&key).await;
        ended.map_err(|error| self.failed(&error))
    }
}

/// The IDs follow from a cookie that only this browser has, and don't give it away.
fn sign_in_form(browser: &str) -> String {
    Hash::of(format!("sign-in {browser}").as_bytes()).to_string()
}

pub(super) fn sign_out_form(key: &str) -> String {
    Hash::of(format!("sign-out {key}").as_bytes()).to_string()
}
