//! Who somebody is: the sign-in page, the session and its end.

use super::answers::{Page, hidden, see, set_cookie};
use super::html::{escape, name};
use super::{
    Answer, BROWSER_COOKIE, FORM_ID, Frame, Or, SESSION_COOKIE, SIGN_IN, SIGN_OUT, TestPerson,
};
use crate::router::{cookie, field, single};
use http::{Request, StatusCode};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use tokio::time::timeout;
use yours_core::access::{PersonAccess, Role, RoleWords};
use yours_core::ids::{Hash, PersonId};
use yours_core::ports::live::Session;
use yours_core::secret::Secret;
use yours_core::serves::{AppVersion, World};

/// The longest that a stranger waits until we know who has a version of their own. Starting value.
const LONGEST: Duration = Duration::from_secs(1);

/// What the sign-in page adds to the style of all our pages.
const PEOPLE: &str = "\
.people button{flex-direction:column;align-items:flex-start;justify-content:flex-start;padding:.5rem 1rem}\
.people b{font-weight:600}\
.people small{font-size:.875rem;color:var(--quiet)}\
.people .has{color:var(--strong);font-weight:600}";

/// Who uses what now. `None`: the database doesn't say, which is not the same as "nobody has a version".
type Everyone = Option<BTreeMap<PersonId, PersonAccess>>;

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
    pub(super) async fn sign_in_page(&self, request: &Request<Vec<u8>>) -> Answer {
        let known = cookie(request.headers(), BROWSER_COOKIE).filter(|known| known.len() == 32);
        let browser = known.map_or_else(|| self.random(), str::to_owned);
        let groups = self.groups();
        let mut in_order = groups.iter().flat_map(|(role, _)| self.with_role(*role));
        let example = in_order.next().map_or_else(String::new, |first| {
            format!(" Choose anybody, for example {}.", escape(&first.name))
        });
        let everyone = self.everyone().await;
        let groups = groups.iter();
        let groups: String = groups
            .map(|(role, title)| self.group(*role, title, &everyone))
            .collect();
        let what = if self.is_school() {
            "a school app"
        } else {
            "an app"
        };
        let unknown = match everyone {
            Some(_) => "",
            None => "<p class=\"quiet\">We can't say right now who has a version of their own.</p>",
        };
        let body = format!(
            "<main>{}<h1>Who do you want to be?</h1>\
             <p>This is {what} to try out. All people in it are invented, so there is no password. \
             Everybody can choose the same person as you.{example}</p>{unknown}\
             <form method=\"post\" action=\"{SIGN_IN}\" class=\"people\">{}{}</form></main>",
            name(),
            hidden(&sign_in_form(&browser)),
            groups
        );
        let page = Page {
            status: StatusCode::OK,
            title: "Sign in",
            body,
            frames: None,
            script: None,
        };
        let mut answer = self.page_with(&page, PEOPLE);
        if known.is_none() {
            set_cookie(&mut answer, BROWSER_COOKIE, &browser, None);
        }
        if cookie(request.headers(), SESSION_COOKIE).is_some() {
            set_cookie(&mut answer, SESSION_COOKIE, "", Some(0));
        }
        answer
    }

    /// One question for everybody. The page has to come also without an answer.
    async fn everyone(&self) -> Everyone {
        let asked = timeout(LONGEST, self.outside.live.everyone(&World::Live));
        let why = match asked.await {
            Ok(Ok(everyone)) => return Some(everyone.into_iter().collect()),
            Ok(Err(error)) => error.to_string(),
            Err(late) => late.to_string(),
        };
        tracing::warn!(%why, "the sign-in page can't say who has a version of their own");
        None
    }

    /// Everybody in an app package has a role in the words of its contract.
    pub(crate) fn is_school(&self) -> bool {
        let mut people = self.settings.people.iter();
        !people.any(|one| matches!(one.role, Role::Of(_)))
    }

    /// The groups of the sign-in page: those of the school, and those of an app package by the alphabet.
    fn groups(&self) -> Vec<(Role, String)> {
        let of_the_school = [
            (Role::Pupil, "Pupils"),
            (Role::Teacher, "Teachers"),
            (Role::Parent, "Parents"),
        ];
        let people = self.settings.people.iter();
        let of_the_package: BTreeSet<RoleWords> = people
            .filter_map(|one| match one.role {
                Role::Of(words) => Some(words),
                Role::Pupil | Role::Teacher | Role::Parent => None,
            })
            .collect();
        let of_the_school = of_the_school.map(|(role, title)| (role, title.to_owned()));
        let of_the_package = of_the_package.into_iter().map(|words| {
            let mut letters = words.as_str().chars();
            let title = letters.next().map_or_else(
                || "In no group".to_owned(),
                |first| first.to_uppercase().chain(letters).collect(),
            );
            (Role::Of(words), title)
        });
        of_the_school.into_iter().chain(of_the_package).collect()
    }

    fn with_role(&self, role: Role) -> impl Iterator<Item = &TestPerson> {
        let people = self.settings.people.iter();
        people.filter(move |one| one.role == role)
    }

    /// Nothing, if there is nobody with this role.
    fn group(&self, role: Role, title: &str, everyone: &Everyone) -> String {
        let buttons: String = self
            .with_role(role)
            .map(|one| {
                let (id, name) = (escape(one.id.as_str()), escape(&one.name));
                let about = one.about.as_deref();
                let about = about.map(|about| format!(" <small>{}</small>", escape(about)));
                let access = everyone.as_ref().and_then(|everyone| everyone.get(&one.id));
                format!(
                    "<button name=\"person\" value=\"{id}\"><b>{name}</b>{}{}</button>",
                    about.unwrap_or_default(),
                    access.map_or_else(String::new, |access| self.has(access))
                )
            })
            .collect();
        if buttons.is_empty() {
            return buttons;
        }
        format!("<fieldset><legend>{title}</legend>{buttons}</fieldset>")
    }

    /// Never what their wish is about: everybody can open this page.
    fn has(&self, access: &PersonAccess) -> String {
        let uses = matches!(access.version(), AppVersion::Wish(_));
        let tries = access.trial_at(self.outside.clock.now()).is_some();
        let words = [
            (uses, " <small class=\"has\">Uses their own version</small>"),
            (
                tries,
                " <small class=\"has\">Is trying a new version</small>",
            ),
        ];
        let true_ones = words.into_iter().filter(|(is_true, _)| *is_true);
        true_ones.map(|(_, words)| words).collect()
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

    /// "Sign out" on `manage`. The answer is a page there: our own `form-action 'self'` stops a form that goes on to
    /// `app`, and the browser says nothing about it.
    pub async fn manage_signs_out(
        &self,
        request: &Request<Vec<u8>>,
        session: &Session,
    ) -> Or<Answer> {
        self.is_deed(request, session, SIGN_OUT)?;
        self.end_session(request).await?;
        let body = format!(
            "<main><h1>You are signed out</h1>\
             <p><a class=\"button main\" href=\"{}\">Sign in</a></p></main>",
            escape(&self.app_address())
        );
        let mut answer = self.page(&Page {
            status: StatusCode::OK,
            title: "You are signed out",
            body,
            frames: None,
            script: None,
        });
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
