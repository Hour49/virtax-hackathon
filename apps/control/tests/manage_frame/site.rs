//! A page on `manage` with one button. It counts how often the button worked.

use crate::browser::Ours;
use control::frame::{Frame, ManagePage, Says, escape};
use control::shell::site::{Answered, Site};
use http::{Method, Request};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

pub const PAGE: &str = "/wish";
pub const YES: &str = "/wish/yes";

pub struct Wish {
    frame: Arc<Frame>,
    /// What the button is about now.
    pub deed: Mutex<String>,
    pub done: AtomicUsize,
}

impl Site for Wish {
    fn answer<'a>(&'a self, request: Request<Vec<u8>>) -> Answered<'a> {
        Box::pin(async move {
            let session = match self.frame.session(&request).await {
                Ok(session) => session,
                Err(answer) => return *answer,
            };
            let deed = self.deed.lock().unwrap().clone();
            match (request.method(), request.uri().path()) {
                (&Method::GET, PAGE) => self.frame.manage_page(&ManagePage {
                    says: Says::Fine,
                    title: "Your wish",
                    body: format!(
                        "<main><h1>For {}</h1><form method=\"post\" action=\"{YES}\">{}\
                         <button>Yes</button></form></main>",
                        escape(session.person.as_str()),
                        self.frame.deed_field(&session, &deed)
                    ),
                    again_after: None,
                }),
                (&Method::POST, YES) => {
                    if let Err(answer) = self.frame.is_deed(&request, &session, &deed) {
                        return *answer;
                    }
                    self.done.fetch_add(1, Ordering::Relaxed);
                    self.frame.manage_goes_to(PAGE)
                }
                _ => self.frame.manage_has_no_such_page(),
            }
        })
    }
}

pub struct Stand {
    pub ours: Arc<Ours>,
    pub wish: Arc<Wish>,
}

impl Stand {
    pub async fn new() -> Self {
        let mut wish = None;
        let ours = Ours::with_pages(
            |_| {},
            |_, frame| {
                let site = Arc::new(Wish {
                    frame: frame.clone(),
                    deed: Mutex::new("yes steps-1".to_owned()),
                    done: AtomicUsize::new(0),
                });
                wish = Some(site.clone());
                Some(site)
            },
        )
        .await;
        let wish = wish.unwrap();
        Self { ours, wish }
    }

    pub fn is_about(&self, deed: &str) {
        *self.wish.deed.lock().unwrap() = deed.to_owned();
    }

    /// How often the button worked since the last look.
    pub fn done(&self) -> usize {
        self.wish.done.swap(0, Ordering::Relaxed)
    }
}
