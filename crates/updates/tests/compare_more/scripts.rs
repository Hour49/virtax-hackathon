//! A script can show anything or send it away, and nobody has recorded what it does. So a page with a script that the new
//! app doesn't have there is never the same. Our policy lets a page run its own scripts and those of its own address.

use crate::support::Said::{Person, Same};
use crate::support::*;

const DIFFERENT: Said = Person(Look::LooksDifferent);

/// All the ways to bring one. A `.php` file can answer with a script too.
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

/// These only look like it.
const NO_SCRIPTS: &str = "
a word | <p class=onclick title='on'>javascript: a language</p>
an address with that word in it | <a href='/search?q=javascript'>More</a>
a style | <style>b { color: red }</style>
";

/// The page has this in the old app, in the old version, in the new app, and in the version that is tested.
fn with(four: [&str; 4], around: fn(&str) -> String) -> Said {
    let [a, a_plus, b, b_plus] = four.map(around);
    said(&mains(&a, &a_plus, &b, &b_plus))
}

#[test]
fn a_script_that_the_new_app_does_not_have_there_is_never_the_same() {
    let places: [fn(&str) -> String; 3] = [
        |new| format!("<p>A</p>{new}"),
        |new| format!("<p>A</p><nav><a href='/'>Home</a>{new}</nav>"),
        |new| format!("<ul><li>Map{new}</li><li>Poem</li></ul>"),
    ];
    for around in places {
        for [name, script] in rows(SCRIPTS) {
            assert_eq!(with(["", script, "", script], around), DIFFERENT, "{name}");
            // The new app has it once, and the version once more.
            let twice = script.repeat(2);
            let found = with([script, &twice, script, &twice], around);
            assert_eq!(found, DIFFERENT, "{name}, twice");
        }
        for [name, other] in rows(NO_SCRIPTS) {
            assert_eq!(with(["", other, "", other], around), Same, "{name}");
        }
    }
}

/// Then the wish brings nothing that the new app wouldn't do anyway.
#[test]
fn a_script_of_the_new_app_is_no_question() {
    let of = |wish: &str, script: &str| format!("{wish}<p>A</p>{script}");
    let wish = "<b>Steps</b>";
    for [name, script] in rows(SCRIPTS) {
        for (old, new) in [(script, script), ("", script), (script, "")] {
            let (a, a_plus) = (of("", old), of(wish, old));
            let found = said(&mains(&a, &a_plus, &of("", new), &of(wish, new)));
            assert_eq!(found, Same, "{name}, from {old:?}");
        }
    }
}
