//! What a page runs, loads or opens by itself can show anything, and nobody has recorded it. So a page is never the same
//! if it has something like that and the new app doesn't have it there. Our policy lets a page have what comes from its
//! own address. It blocks frames and plug-ins.

use crate::support::Said::{Failed, Person, Same};
use crate::support::*;

const DIFFERENT: Said = Person(Look::LooksDifferent);

/// All the ways to bring a script. A `.php` file can answer with one too.
const SCRIPTS: &str = "
a script file of the wish | <script src='/more.php'></script>
a script that loads a page of the wish \
    | <b id=n></b><script>fetch('/more.php').then(r=>r.text()).then(t=>n.append(t))</script>
a script in a drawing | <svg><script href='/more.php'></script></svg>
a script in a template | <template><script>more()</script></template>
an attribute | <button onclick='more()'>More</button>
an attribute that nobody has to touch | <img src='/no.png' alt='' onerror='more()'>
an address | <a href='javascript:more()'>More</a>
an address that a browser tidies up | <a href=' Java&#10;Script:more()'>More</a>
the address of a form | <form action='javascript:more()'><button>More</button></form>
an address that a drawing changes | <svg><a><set attributeName=href to='javascript:more()'></set>More</a></svg>
a page in an attribute | <iframe srcdoc='&lt;script src=/more.php>&lt;/script>'></iframe>
";

/// What a browser asks for without a click. All but the one that says so were tried with Chrome 147 under our policy.
const LOADS: &str = "
a picture | <img src='/more.php' alt=''>
a picture with a whole address, because that can be our own | <img src='https://app.example/more.php' alt=''>
a picture for each kind of screen | <img srcset='data:,a 9x, /more.php 1x' alt=''>
one of several pictures | <picture><source srcset='/more.php'><img alt=''></picture>
a button | <input type=image src='/more.php' alt=More>
a film | <video src='/more.php'></video>
the picture before a film | <video poster='/more.php'></video>
the words of a film | <video><track default src='/more.php'></video>
a sound | <audio><source src='/more.php'></audio>
behind a table | <table background='/more.php'><tr><td>A</table>
in place of what our policy blocks | <object data='/a.php'><img src='/more.php' alt=''></object>
in a template that is shown | <div><template shadowrootmode=open><img src='/more.php' alt=''></template></div>
a picture in a drawing | <svg><image href='/more.php'></image></svg>
the same with the old name | <svg><image xlink:href='/more.php'></image></svg>
an animation with the old name, which only other browsers take \
    | <svg><image><set attributeName='xlink:href' to='/more.php'></set></image></svg>
the page itself as a picture, because the app hears that it should be one | <img src='#a' alt=''>
the same in a drawing | <svg><image href='#a'></image></svg>
the same in a style | <b style='background: url(#a)'>More</b>
a part of another drawing | <svg><use href='/more.php#a'></use></svg>
a filter in a drawing | <svg><filter><feImage href='/more.php'></feImage></filter></svg>
an address that a drawing changes | <svg><image><set attributeName=href to='/more.php'></set></image></svg>
a color from another drawing | <svg><rect fill='url(/more.php#a)'></rect></svg>
a style attribute | <b style='background: url(/more.php)'>More</b>
the same with capitals and blanks | <b style='background: URL( \"/more.php\" )'>More</b>
the same with the code of a letter | <b style='background: \\75 rl(/more.php)'>More</b>
the same without url | <b style='background: image-set(\"/more.php\" 1x)'>More</b>
one of several pictures in a style | <b style='background: image-set(\"data:,a\" 9x, \"/more.php\" 1x)'>More</b>
the same behind a text that looks like a picture in the page \
    | <b style='--a: \"url(data:\"; background: url(/more.php)'>More</b>
a style | <style>p { background: url(/more.php) }</style><p>More</p>
letters | <style>@font-face { font-family: a; src: url(/more.php) } p { font-family: a }</style><p>More</p>
a style in a drawing | <svg><style>rect { fill: u<!-- -->rl(/more.php#a) }</style><rect></rect></svg>
another page after some time | <meta http-equiv=refresh content='5;url=/more.php'>
the same with capitals, blanks and quotes | <meta http-equiv=REFRESH content=' 0 , Url = \"/more.php\" '>
the same without url | <meta http-equiv=refresh content='0 /more.php'>
the same page once more | <meta http-equiv=refresh content=1>
";

/// These only look like it.
const NOTHING: &str = "
a word | <p class=onclick title='on'>javascript: a language, src: a source, url: an address</p>
an address with that word in it | <a href='/search?q=javascript'>More</a>
a style | <style>b { color: red }</style>
a link | <a href='/more.php'>More</a>
a form | <form action='/more.php'><button formaction='/more.php'>More</button></form>
a link in a drawing | <svg><a href='/more.php'><text>More</text></a></svg>
a picture that stands in the page | <img src=' Data:image/gif;base64,R0lGODlh' alt=''>
the same in a style | <b style='background: url( \"data:image/gif;base64,R0lGODlh\")'>More</b>
a part of the same drawing | <svg><g class=a></g><use href=' #a'></use><rect fill='url( #a)'></rect></svg>
a picture that is only fetched in advance | <link rel=preload as=image href='/more.php'>
a style file, because it is compared itself | <link rel=stylesheet href='/more.css'><style>@import url(/b.css);</style>
what our policy blocks | <iframe src='/more.php'></iframe><embed src='/more.php'><object data='/more.php'></object>
a word about the page | <meta name=refresh content='5;url=/more.php'>
";

/// The page has this in the old app, in the old version, in the new app, and in the version that is tested.
fn with(four: [&str; 4], around: fn(&str) -> String) -> Said {
    let [a, a_plus, b, b_plus] = four.map(around);
    said(&mains(&a, &a_plus, &b, &b_plus))
}

#[test]
fn what_nobody_has_recorded_is_never_the_same() {
    let places: [fn(&str) -> String; 3] = [
        |new| format!("<p>A</p>{new}"),
        |new| format!("<p>A</p><nav><a href='/'>Home</a>{new}</nav>"),
        |new| format!("<ul><li>Map{new}</li><li>Poem</li></ul>"),
    ];
    for around in places {
        for [name, new] in [SCRIPTS, LOADS].into_iter().flat_map(rows) {
            assert_eq!(with(["", new, "", new], around), DIFFERENT, "{name}");
            // The new app has it once, and the version once more.
            let twice = new.repeat(2);
            let found = with([new, &twice, new, &twice], around);
            assert_eq!(found, DIFFERENT, "{name}, twice");
        }
        for [name, other] in rows(NOTHING) {
            assert_eq!(with(["", other, "", other], around), Same, "{name}");
        }
    }
}

/// Then the wish brings nothing that the new app wouldn't do anyway.
#[test]
fn what_the_new_app_does_by_itself_is_no_question() {
    let of = |wish: &str, own: &str| format!("{wish}<p>A</p>{own}");
    let wish = "<b>Steps</b>";
    for [name, own] in [SCRIPTS, LOADS].into_iter().flat_map(rows) {
        for (old, new) in [(own, own), ("", own), (own, "")] {
            let (a, a_plus) = (of("", old), of(wish, old));
            let found = said(&mains(&a, &a_plus, &of("", new), &of(wish, new)));
            assert_eq!(found, Same, "{name}, from {old:?}");
        }
    }
}

/// A style file is compared line by line. That finds a line that the old version didn't have. But if it always had one that
/// loads something, that is no better known than a picture on the page.
#[test]
fn what_a_style_file_loads_is_never_the_same_either() {
    let plain = "b { color: red }\n";
    let loads = "b { background: url(/more.php) }\n";
    let imports = "@import url(/b.css);\n";
    let of = |lines: &[&str]| Some(CSS.to_owned() + &lines.concat());
    let own = |line: &str| Some(line.to_owned());
    for (name, files, verdict) in [
        (
            "always there",
            [of(&[]), of(&[loads]), of(&[]), of(&[loads])],
            DIFFERENT,
        ),
        (
            "in a file of its own",
            [None, own(loads), None, own(loads)],
            DIFFERENT,
        ),
        (
            "new",
            [of(&[]), of(&[plain]), of(&[]), of(&[loads])],
            DIFFERENT,
        ),
        (
            "new in a file of the app",
            [of(&[]), of(&[]), of(&[]), of(&[loads])],
            Failed(Fault::Styles),
        ),
        (
            "the app's",
            [
                of(&[loads]),
                of(&[loads, plain]),
                of(&[loads]),
                of(&[loads, plain]),
            ],
            Same,
        ),
        (
            "the new app's",
            [of(&[]), of(&[plain]), of(&[loads]), of(&[loads, plain])],
            Same,
        ),
        ("none", [of(&[]), of(&[plain]), of(&[]), of(&[plain])], Same),
        (
            "another style file",
            [of(&[]), of(&[imports]), of(&[]), of(&[imports])],
            Same,
        ),
    ] {
        let input = set(untouched(), files, |step, css| {
            step.styles.remove("/app.css");
            let file = css.map(|css| ("/app.css".to_owned(), css.into()));
            step.styles.extend(file);
        });
        assert_eq!(said(&input), verdict, "{name}");
    }
}
