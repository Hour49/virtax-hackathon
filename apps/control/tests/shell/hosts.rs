use crate::stage::Named;
use control::shell::site::{Public, Site, Sites};
use http::{Request, Response};
use std::sync::Arc;
use yours_testkit::run;

struct Town {
    sites: Vec<Arc<Named>>,
    public: Public,
}

fn town() -> Town {
    let sites: Vec<_> = ["app", "trial", "manage", "views"]
        .into_iter()
        .map(Named::new)
        .collect();
    let mounted = Sites {
        app: sites[0].clone(),
        trial: sites[1].clone(),
        manage: sites[2].clone(),
        views: sites[3].clone(),
    };
    let public = Public::new("v.localhost", mounted);
    Town { sites, public }
}

impl Town {
    fn ask(&self, target: &str, hosts: &[&str]) -> Response<Vec<u8>> {
        let mut request = Request::builder().uri(target);
        for host in hosts {
            request = request.header("host", *host);
        }
        run(self.public.answer(request.body(Vec::new()).unwrap()))
    }

    /// The names of the sites that were asked, each as often as it was.
    fn asked(&self) -> Vec<&'static str> {
        let times = |site: &Arc<Named>| std::iter::repeat_n(site.name, site.count());
        self.sites.iter().flat_map(times).collect()
    }
}

#[test]
fn each_address_reaches_its_own_site_and_no_other() {
    let cases = [
        ("app.v.localhost", "app"),
        ("try.v.localhost", "trial"),
        ("manage.v.localhost", "manage"),
        ("0123456789abcdef.v.localhost", "views"),
        // Names are the same in any case, and a port says nothing.
        ("MANAGE.V.LocalHost:8080", "manage"),
        // Close to ours, but not ours: the router says that there is no such view.
        ("manage2.v.localhost", "views"),
        // Without a label, as somebody types it who doesn't know better. `app` shows the way.
        ("v.localhost", "app"),
        ("V.LocalHost:8080", "app"),
    ];
    for (host, site) in cases {
        let town = town();
        let answer = town.ask("/wishes?a=1", &[host]);
        assert_eq!(answer.body(), site.as_bytes(), "{host}");
        assert_eq!(town.asked(), [site], "{host}");
        let index = town.sites.iter().position(|one| one.name == site).unwrap();
        let seen = town.sites[index].seen.lock().unwrap();
        assert_eq!(seen[0].uri(), "/wishes?a=1");
    }
}

#[test]
fn a_host_that_is_not_ours_gets_an_empty_404() {
    let hosts: [&[&str]; 16] = [
        &[],
        &[""],
        &["localhost"],
        &["user@v.localhost"],
        &["v.localhost.example.test"],
        &["v.localhost", "app.v.localhost"],
        &["127.0.0.1:8080"],
        &["example.test"],
        &["app.example.test"],
        &["manage.v.localhost.example.test"],
        &["managev.localhost"],
        &[".v.localhost"],
        &["a.manage.v.localhost"],
        &["user@manage.v.localhost"],
        // Two hosts: the router and a proxy could each believe another one.
        &["app.v.localhost", "manage.v.localhost"],
        &["app.v.localhost", "app.v.localhost"],
    ];
    for hosts in hosts {
        let town = town();
        let answer = town.ask("/", hosts);
        assert_eq!(answer.status(), 404, "{hosts:?}");
        assert!(answer.body().is_empty(), "{hosts:?}");
        assert!(town.asked().is_empty(), "{hosts:?}");
    }
}

/// `GET http://manage.../ HTTP/1.1` names a host too, and HTTP says that it wins.
#[test]
fn a_target_that_names_another_host_is_refused() {
    let town = town();
    let answer = town.ask("http://manage.v.localhost/", &["app.v.localhost"]);
    assert_eq!(answer.status(), 404);
    assert!(town.asked().is_empty());
}
