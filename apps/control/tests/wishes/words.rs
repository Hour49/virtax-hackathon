//! Everything that these pages say, once. `reader.rs` says how links, buttons and fields are written.
//!
//! **No other test repeats a sentence of ours.** One that has to know a page asks `known_by`, with the
//! name that the page has here.

use crate::reader::{everything, names, read};
use control::frame::{ManagePage, Says};
use control::manage::wishes::places::Unsure;
use control::manage::wishes::stands::{App, At, Became, Choice, Earlier, NotHere, Now, Page};
use control::manage::wishes::words::{self, Around, NotSent, Shows};
use std::collections::BTreeSet;
use std::num::NonZeroU8;
use yours_core::access::Role;
use yours_core::formats::Label;
use yours_core::serves::AppVersion;
use yours_core::text::Text;
use yours_core::time::Time;
use yours_core::version::WishWords;
use yours_testkit::build::{school_time, version, wish};
use yours_wishes::accept::{Problem, Trying};
use yours_wishes::build::{Card, Misses, No, OwnerChecks};
use yours_wishes::owner::ForOwner;

/// These stand on several pages.
const PARTS: [(&str, &str); 10] = [
    (
        "{send}",
        "An AI service on the internet gets your words, exactly as you type them, and builds the change. So no names, and nothing private.
<*Send my wish*>(/wish; wish 0123; number=0123)",
    ),
    (
        "{no AI}",
        "## You can't make a wish right now
Wishes need an AI, and none is set up here. Everything else works.",
    ),
    (
        "{another's}",
        "## You can't change this app yet
Your app is made from the wish of somebody else, and we can't add to such an app yet.
[Choose another app](/?app)",
    ),
    (
        "{old}",
        "## You can't change this app yet
Your version is from before the last update of the app. The next update tries again to bring it along. In the normal app you can make a wish now.
[Choose another app](/?app)",
    ),
    (
        "{another}",
        "## Make another wish
It is added to the app that you use now.
What should your app do for you?
[]
{send}",
    ),
    (
        "{close}",
        "You can close this page. You find your wish under \"My wishes\".",
    ),
    (
        "{looks}",
        "This page reloads every 10 seconds. [Stop reloading](/?still)",
    ),
    (
        "{tried}",
        "## What the test tried
The AI that wrote the test says:
> It ticks two steps.",
    ),
    (
        "{decided}",
        "## What the AI decided for you
Your words left this open. The AI that built it says:
- The list is on a page of its own. | [Not like this](/trial/no?card=1)
- Work handed in late counts as \"missed\". | [Not like this](/trial/no?card=2)
+ How we know that
  For each sentence, the AI also wrote steps. We played them on your version in an invented school, and they passed. Nobody has checked if they fit the sentence.",
    ),
    (
        "{fails}",
        "## At the next update
The owner of the app tests every update. One of these tests doesn't fit this version. As a teacher, it looks for \"22 Jan 2027, 09:30 UTC\" on a page and doesn't find it.
So this version will probably not come along. We then try to build your wish again. If that doesn't work, you keep this version for as long as that is safe. Otherwise you get the normal app.",
    ),
];

/// The name of a page, how it is answered, and all that a person reads on it. The wish in it is always
/// `Tick off steps.`, and the version made of it is `steps`.
#[rustfmt::skip]
const PAGES: [(&str, Says, &str); 79] = [
    ("no wish, a pupil", Says::Fine, "
# Make a wish
What should your app do for you?
For example: \"Split long tasks into short steps and let me tick them off.\"
[]
{send}
Only your own app changes. You try it first, and you can always go back."),
    ("no wish, a teacher", Says::Fine, "
# Make a wish
What should your app do for you?
For example: \"Show me who has missed two deadlines in a row.\"
[]
{send}
Only your own app changes. You try it first, and you can always go back."),
    ("no wish, a parent", Says::Fine, "
# Make a wish
What should your app do for you?
For example: \"Show me one page with everything for this week.\"
[]
{send}
Only your own app changes. You try it first, and you can always go back."),
    ("no wish, no AI", Says::Fine, "
# You can't make a wish right now
Wishes need an AI, and none is set up here. Everything else works.
[*Open my app*](https://app.yours.test/)"),
    ("an earlier wish again", Says::Fine, "
# Make a wish
What should your app do for you?
[Tick off steps.]
{send}
Only your own app changes. You try it first, and you can always go back."),

    ("an earlier wish again, not like that", Says::Fine, "
# Make a wish
What should your app do for you?
[Tick off steps. Not like this: Work handed in late counts as \"missed\".]
{send}
Only your own app changes. You try it first, and you can always go back."),
    ("in line, it is next", Says::Fine, "
# Your wish is in line
> Tick off steps.
It is next.
{close}
{looks}"),
    ("in line, one before it", Says::Fine, "
# Your wish is in line
> Tick off steps.
1 wish of somebody else comes first.
{close}
{looks}"),
    ("in line, more before it", Says::Fine, "
# Your wish is in line
> Tick off steps.
3 wishes of other people come first.
{close}
{looks}"),
    ("in line, still", Says::Fine, "
# Your wish is in line
> Tick off steps.
It is next.
{close}
This page stays as it is. [Look again](/)"),

    ("the test is written", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ● | We are writing a test for it
- ○ | Then we build it
- ○ | Then we test it in an invented school
- ○ | Then you try it
You sent it 4 minutes ago. It can take a while.
{close}
{looks}"),
    ("the test is written again", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ● | We are writing the test again (try 2 of 3)
- ○ | Then we build it
- ○ | Then we test it in an invented school
- ○ | Then you try it
You sent it 4 minutes ago. It can take a while.
{close}
{looks}"),
    ("it is built", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ✓ | The test is written
- ● | We are building it
- ○ | Then we test it in an invented school
- ○ | Then you try it
You sent it 4 minutes ago. It can take a while.
{close}
{looks}"),
    ("it is built again", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ✓ | The test is written
- ● | We are building it again (try 3 of 3)
- ○ | Then we test it in an invented school
- ○ | Then you try it
You sent it 4 minutes ago. It can take a while.
{close}
{looks}"),
    ("it is tested", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ✓ | The test is written
- ✓ | It is built
- ● | We are testing it in an invented school
- ○ | Then you try it
You sent it 4 minutes ago. It can take a while.
{close}
{looks}"),
    ("it gets ready", Says::Fine, "
# We are working on your wish
> Tick off steps.
- ✓ | We checked what your wish is for
- ✓ | The test is written
- ✓ | It is built
- ✓ | It passed the test
- ● | We are getting it ready for you
It can take a while.
{close}
{looks}"),
    ("it waits", Says::Fine, "
# Your wish has to wait
> Tick off steps.
We can't go on with your wish right now. It is kept. We try again by ourselves.
{close}
{looks}"),

    ("ready", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 7 more days. Until you say yes, your app stays as it is.
## Look at this yourself
The test can't tell if this is right:
- the new page
- how it looks: colours, sizes and spaces
+ How we know that
  We take out one part of the change at a time and run the test again. It still passed without part 2. It still passed without part 4.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("ready, all noticed", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 7 more days. Until you say yes, your app stays as it is.
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("ready, with cards", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 7 more days. Until you say yes, your app stays as it is.
{decided}
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("yes, with cards?", Says::Fine, "
# Keep this version?
> Tick off steps.
{decided}
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("ready, but a check of the owner fails", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 7 more days. Until you say yes, your app stays as it is.
{fails}
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("ready, but nobody knows about the next update", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 7 more days. Until you say yes, your app stays as it is.
## At the next update
We couldn't find out if this version will come along.
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("yes, but a check of the owner fails?", Says::Fine, "
# Keep this version?
> Tick off steps.
{fails}
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("yes, but nobody knows about the next update?", Says::Fine, "
# Keep this version?
> Tick off steps.
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("yes?", Says::Fine, "
# Keep this version?
> Tick off steps.
## Look at this yourself
The test can't tell if this is right:
- the new page
- how it looks: colours, sizes and spaces
+ How we know that
  We take out one part of the change at a time and run the test again. It still passed without part 2. It still passed without part 4.
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("yes, all noticed?", Says::Fine, "
# Keep this version?
> Tick off steps.
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("yes, but too many records", Says::NotPossible, "
# Keep this version?
! You saved too much with this wish. Delete something, then say yes again.
> Tick off steps.
[*Open the trial*](https://try.yours.test/)
It becomes your app. You can go back at any time.
<Keep it>(/trial/yes; yes steps; version=steps)"),
    ("yes, but an update", Says::NotNow, "
# Keep this version?
! One moment, we are updating. Please try again.
> Tick off steps.
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("yes, but trouble", Says::Failed, "
# Keep this version?
! We can't do this right now. Please try again in a minute.
> Tick off steps.
It becomes your app. You can go back at any time.
<*Keep it*>(/trial/yes; yes steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("no?", Says::Fine, "
# Remove this version?
> Tick off steps.
What you saved while you tried it goes away too. Your own app stays as it is.
<Remove it>(/trial/no; no steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("no, but an update", Says::NotNow, "
# Remove this version?
! One moment, we are updating. Please try again.
> Tick off steps.
What you saved while you tried it goes away too. Your own app stays as it is.
<Remove it>(/trial/no; no steps; version=steps) [Try some more](https://try.yours.test/)"),
    ("no, but trouble", Says::Failed, "
# Remove this version?
! We can't do this right now. Please try again in a minute.
> Tick off steps.
What you saved while you tried it goes away too. Your own app stays as it is.
<Remove it>(/trial/no; no steps; version=steps) [Try some more](https://try.yours.test/)"),

    ("no to a card?", Says::Fine, "
# Remove this version?
> Tick off steps.
You want this to be different:
> Work handed in late counts as \"missed\".
What you saved while you tried it goes away too. Your own app stays as it is.
Then you write your wish again. Your words and this sentence are in the form already.
<Remove it and write my wish again>(/trial/no; no steps; version=steps; card=2) [Try some more](https://try.yours.test/)"),
    ("no to a card, but trouble", Says::Failed, "
# Remove this version?
! We can't do this right now. Please try again in a minute.
> Tick off steps.
You want this to be different:
> Work handed in late counts as \"missed\".
What you saved while you tried it goes away too. Your own app stays as it is.
Then you write your wish again. Your words and this sentence are in the form already.
<Remove it and write my wish again>(/trial/no; no steps; version=steps; card=2) [Try some more](https://try.yours.test/)"),
    ("their own app", Says::Fine, "
# This is your app now
> Tick off steps.
When you said yes, only your app changed. You can go back at any time.
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
- \"Tick off steps.\" | You use this
{another}"),
    ("their own app, trouble with a wish", Says::Fine, "
# This is your app now
> Tick off steps.
When you said yes, only your app changed. You can go back at any time.
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
- \"Tick off steps.\" | You use this
We can't say right now how your latest wish stands. [Look again](/)"),
    ("the normal app, trouble with a wish", Says::Fine, "
# You use the normal app
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | It doesn't work with the last update of the app.
We can't say right now how your latest wish stands. [Look again](/)
+ Earlier wishes
  - \"Tick off steps.\" | Not kept"),
    ("the app of somebody else", Says::Fine, "
# This is your app now
You can go back at any time.
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
{another's}"),
    ("the trial is over, on the app of somebody else", Says::Fine, "
# This trial is over
> Tick off steps.
The trial changed nothing in your own app.
{another's}
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
+ Earlier wishes
  - \"Tick off steps.\" | Not kept"),
    ("an earlier wish again, on the app of somebody else", Says::Fine, "
# You can't change this app yet
Your app is made from the wish of somebody else, and we can't add to such an app yet.
[Choose another app](/?app)
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)"),
    ("their own app, an old version", Says::Fine, "
# This is your app now
> Tick off steps.
When you said yes, only your app changed. You can go back at any time.
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
- \"Tick off steps.\" | You use this
{old}"),
    ("not built, on an old version", Says::Fine, "
# We didn't build this wish
> Tick off steps.
The app was updated before we could begin with your wish.
{old}
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
- \"Tick off steps.\" | You use this"),
    ("an earlier wish again, on an old version", Says::Fine, "
# You can't change this app yet
Your version is from before the last update of the app. The next update tries again to bring it along. In the normal app you can make a wish now.
[Choose another app](/?app)
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
- \"Tick off steps.\" | You use this"),
    ("the app of somebody else, no AI", Says::Fine, "
# This is your app now
You can go back at any time.
[*Open my app*](https://app.yours.test/)
## Which app do you use?
- The normal app | <Use this>(/use; use main; version=main)
{no AI}"),
    ("their own app, no AI", Says::Fine, "
# This is your app now
> Tick off steps.
When you said yes, only your app changed. You can go back at any time.
[*Open my app*](https://app.yours.test/)
{no AI}"),
    ("the normal app", Says::Fine, "
# You use the normal app
Your own app is kept.
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)
{another}"),
    ("the normal app, theirs is left behind", Says::Fine, "
# You use the normal app
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | It doesn't work with the last update of the app. | [Ask again](/?again=steps)
{another}"),
    ("the normal app, one of theirs is left behind", Says::Fine, "
# You use the normal app
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)
- \"Show a clock.\" | It doesn't work with the last update of the app. | [Ask again](/?again=clock)
{another}"),
    ("the normal app, during an update", Says::Fine, "
# You use the normal app
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | One moment, we are updating.
{another}"),
    ("another app, but an update", Says::NotNow, "
# You use the normal app
! One moment, we are updating. Please try again.
Your own app is kept.
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)
{another}"),
    ("another app, but trouble", Says::Failed, "
# You use the normal app
! We can't do this right now. Please try again in a minute.
Your own app is kept.
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)
{another}"),

    ("the trial is over", Says::Fine, "
# This trial is over
The trial changed nothing in your own app.
Say it another way
[Tick off steps.]
{send}"),
    ("the trial is over, no AI", Says::Fine, "
# This trial is over
> Tick off steps.
The trial changed nothing in your own app.
{no AI}"),
    ("not built", Says::Fine, "
# We didn't build this wish
A wish can only use what you may see in the app.
Say it another way
[Tick off steps.]
{send}"),
    ("not built, no AI", Says::Fine, "
# We didn't build this wish
> Tick off steps.
A wish can only use what you may see in the app.
{no AI}"),
    ("the app does it already", Says::Fine, "
# You don't need a wish for this
The app can do this now. Look at \"Messages\".
[*Open my app*](https://app.yours.test/)
Did you mean something else?
[Tick off steps.]
{send}"),
    ("the app does it already, no AI", Says::Fine, "
# You don't need a wish for this
> Tick off steps.
The app can do this now. Look at \"Messages\".
[*Open my app*](https://app.yours.test/)
{no AI}"),
    ("out of date", Says::Fine, "
# This wish is out of date
Your app has changed since you made this wish. Please ask again.
Your wish
[Tick off steps.]
{send}"),
    ("out of date, with an app and earlier wishes", Says::Fine, "
# This wish is out of date
Your app has changed since you made this wish. Please ask again.
Your wish
[Tick off steps.]
{send}
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)
+ Earlier wishes
  - \"Tick off steps.\" | Not kept | [Ask again](/?again=one)
  - \"Tick off steps.\" | Not built | [Ask again](/?again=two)
  - \"Tick off steps.\" | Out of date | [Ask again](/?again=three)"),
    ("out of date, with all of that and no AI", Says::Fine, "
# This wish is out of date
> Tick off steps.
Your app has changed since you made this wish. Please ask again.
{no AI}
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | It doesn't work with the last update of the app.
+ Earlier wishes
  - \"Tick off steps.\" | Not kept"),
    ("it waits, with an app", Says::Fine, "
# Your wish has to wait
> Tick off steps.
We can't go on with your wish right now. It is kept. We try again by ourselves.
{close}
{looks}
## Which app do you use?
- The normal app | You use this
- \"Tick off steps.\" | <Use this>(/use; use steps; version=steps)"),

    ("one at a time", Says::NotPossible, "
# One wish at a time
Your first wish is not done yet, so this one was not sent. You can copy it from here:
[to copy: And a clock.]
[*See my first wish*](/)"),
    ("on the wish of somebody else", Says::NotPossible, "
# You can't change this app yet
Your app is made from the wish of somebody else, and we can't add to such an app yet.
Your wish was not sent. You can copy it from here:
[to copy: And a clock.]
[*Choose another app*](/?app)"),
    ("on an old version", Says::NotPossible, "
# You can't change this app yet
Your version is from before the last update of the app. The next update tries again to bring it along. In the normal app you can make a wish now.
Your wish was not sent. You can copy it from here:
[to copy: And a clock.]
[*Choose another app*](/?app)"),
    ("nothing typed", Says::NotUnderstood, "
# Make a wish
! Write your wish first.
What should your app do for you?
[]
{send}"),
    ("too long", Says::NotUnderstood, "
# Make a wish
! That is too long. Use at most 4,096 characters.
What should your app do for you?
[And a clock.]
{send}"),
    ("something that nobody sees", Says::NotUnderstood, "
# Make a wish
! There were characters in your words that nobody can see. We took them out. Read your wish and send it again.
What should your app do for you?
[And a clock.]
{send}"),
    ("a form from another session", Says::NotPossible, "
# Make a wish
! This page was too old, so your wish was not sent. Send it again.
What should your app do for you?
[And a clock.]
{send}"),
    ("did it arrive?", Says::Failed, "
# Did your wish arrive?
! Something went wrong on our side, and we don't know if your wish arrived. Send it again: it counts only once.
What should your app do for you?
[And a clock.]
{send}"),
    ("signed out", Says::NotPossible, "
# You are not signed in any more
Your wish was not sent. You can copy it from here:
[to copy: And a clock.]
[*Sign in*](https://app.yours.test/)"),
    ("no answer about the session", Says::Failed, "
# Your wish was not sent
Something went wrong on our side. You can copy it from here:
[to copy: And a clock.]
[*Open this page again*](/)"),
    ("sent without an AI", Says::NotPossible, "
# You can't make a wish right now
Wishes need an AI, and none is set up here. Everything else works.
Your wish was not sent. You can copy it from here:
[to copy: And a clock.]
[*Open my app*](https://app.yours.test/)"),
    ("another app ends the wish", Says::NotPossible, "
# This ends your wish
> Tick off steps.
It is made for the app that you use now. If you change to the normal app, this wish ends.
<Change my app>(/use; use main and end steps; version=main) [Leave it as it is](/)"),
    ("another app of theirs ends the wish", Says::NotPossible, "
# This ends your wish
> Tick off steps.
It is made for the app that you use now. If you change to your other app, this wish ends.
<Change my app>(/use; use colours and end steps; version=colours) [Leave it as it is](/)"),
    ("another app ends what they try", Says::NotPossible, "
# This ends your wish
> Tick off steps.
It is made for the app that you use now. If you change to your other app, this wish ends. What you saved while you tried it goes away too.
<Change my app>(/use; use colours and end the trial of steps; version=colours) [Leave it as it is](/)"),
    ("no answer from the stores", Says::Failed, "
# We can't show this page right now
Something went wrong on our side. We try again by ourselves."),
    ("ready, one more day", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for 1 more day. Until you say yes, your app stays as it is.
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
    ("ready, less than an hour", Says::Fine, "
# Your wish is ready to try
> Tick off steps.
[*Try it*](https://try.yours.test/)
It is your own app with the change. While you try it, nothing is sent to others.
You can try it for less than an hour. Until you say yes, your app stays as it is.
## Look around yourself
A test can't see everything.
{tried}
## Did you try it?
[Keep it](/trial/yes) [Remove it](/trial/no)"),
];

/// The sentence of each end of a wish, below "We didn't build this wish".
fn sentences() -> Vec<(No, &'static str)> {
    let why = "secret: the wish of ana".to_owned();
    vec![
        (
            No::OtherPeople,
            "A wish can only use what you may see in the app.",
        ),
        (
            No::SharedData,
            "A wish can keep notes and ticks that only you see. It can't change what others see, or what is already saved.",
        ),
        (
            No::AtATime,
            "A wish can't do something by itself while the app is closed. It can show it when you open a page.",
        ),
        (
            No::Scripts,
            "A wish can't make something move or change by itself. Pages change only after a click.",
        ),
        (
            No::Outside,
            "A wish can't reach anything outside the app, such as payments, e-mail or other websites.",
        ),
        (
            No::OnlyLooks,
            "We only build what we can test, and we can't test how something looks yet.",
        ),
        (
            No::NoChange,
            "We found no change in your words. Write what you want to see or do.",
        ),
        (
            No::NoCheck,
            "We found no way to test this wish, so we didn't build it. Write what you want to see, and on which page.",
        ),
        (
            No::NoAnswer,
            "We asked the AI three times and got no answer that we could use. Please ask again.",
        ),
        (No::NoCode, "We tried three times and it didn't work."),
        (
            No::Updated,
            "The app was updated while we worked on your wish. Please ask again.",
        ),
        (
            No::WaitsForUpdate,
            "The app was updated before we could begin with your wish.",
        ),
        (
            No::Owner {
                reason: ForOwner::CheckNotUsable,
                why,
            },
            "We can't finish this wish. The owner of the app has to look at it.",
        ),
    ]
}

pub fn text(words: &str) -> WishWords {
    Text::new(words).unwrap()
}

fn steps() -> WishWords {
    text("Tick off steps.")
}

fn trying(days: u64) -> Trying {
    left(days * 86_400)
}

fn left(seconds: u64) -> Trying {
    Trying {
        wish: version("steps"),
        until: school_time().plus(seconds),
        says: "It ticks two steps.".to_owned(),
        not_noticed: vec![],
        not_looked_at: vec![],
        cards: vec![],
        owner_checks: OwnerChecks::Passed,
    }
}

const LATE: &str = "Work handed in late counts as \"missed\".";

fn card(says: &str) -> Card {
    Card::new(says).unwrap()
}

fn decided() -> Trying {
    Trying {
        cards: vec![card("The list is on a page of its own."), card(LATE)],
        ..trying(7)
    }
}

/// A check of the owner looks for a date, and the wish took it away.
fn no_date() -> Trying {
    let text = Text::new("22 Jan 2027, 09:30 UTC").unwrap();
    fails(Role::Teacher, Misses::Text(text))
}

fn fails(role: Role, misses: Misses) -> Trying {
    Trying {
        owner_checks: OwnerChecks::Fails { role, misses },
        ..trying(7)
    }
}

fn not_tried() -> Trying {
    Trying {
        owner_checks: OwnerChecks::NotTried,
        ..trying(7)
    }
}

fn some_parts() -> Unsure {
    let places = ["the new page", "how it looks: colours, sizes and spaces"];
    let parts = [
        "It still passed without part 2.",
        "It still passed without part 4.",
    ];
    Unsure {
        places: places.map(str::to_owned).into(),
        parts: parts.map(str::to_owned).into(),
    }
}

/// What the frame would give, with the deed in clear.
fn with(shows: &Shows<'_>, role: Role, has_ai: bool) -> ManagePage<'static> {
    let field = |deed: &str| {
        let name = control::frame::FORM_ID;
        format!("<input type=\"hidden\" name=\"{name}\" value=\"{deed}\">")
    };
    let around = Around {
        bar: "<header><p>You are <strong>Ana</strong></p></header>",
        app: "https://app.yours.test/",
        trial: "https://try.yours.test/",
        role: Some(role),
        now: school_time(),
        has_ai,
        note: None,
        number: "0123",
        field: &field,
    };
    words::page(shows, &around)
}

pub fn made(shows: &Shows<'_>) -> ManagePage<'static> {
    with(shows, Role::Pupil, true)
}

pub fn made_without_ai(shows: &Shows<'_>) -> ManagePage<'static> {
    with(shows, Role::Pupil, false)
}

pub fn alone(now: Now) -> Page {
    Page {
        now,
        apps: vec![],
        earlier: vec![],
        not_here: None,
    }
}

pub fn first(page: &Page) -> Shows<'_> {
    Shows::First {
        page,
        still: false,
        problem: None,
    }
}

/// The normal app and the one of the wish.
fn apps(main: Choice, own: Choice) -> Vec<App> {
    let normal = App {
        version: AppVersion::Main,
        words: None,
        is: main,
    };
    let own = App {
        version: wish("steps"),
        words: Some(steps()),
        is: own,
    };
    vec![normal, own]
}

/// For somebody who uses the app of somebody else. They can only go back to the normal one.
fn on_another(now: Now, wishes: &[(&str, Became)]) -> Page {
    let normal = apps(Choice::Possible, Choice::InUse).remove(0);
    Page {
        now,
        apps: vec![normal],
        earlier: earlier(wishes),
        not_here: Some(NotHere::AnothersWish),
    }
}

fn earlier(all: &[(&str, Became)]) -> Vec<Earlier> {
    let all = all.iter().map(|(id, became)| Earlier {
        wish: version(id),
        words: steps(),
        became: *became,
    });
    all.collect()
}

fn working(at: At, try_number: u8) -> Now {
    // Nobody says any more when it was sent, once it has passed.
    let since = Time::from_seconds(school_time().seconds() - 299).ok();
    let since = since.filter(|_| at != At::GetsReady);
    Now::Working {
        words: steps(),
        since,
        at,
        try_number,
        asks_if_okay: true,
    }
}

fn ready(trying: Trying, unsure: Unsure) -> Now {
    Now::Ready {
        words: steps(),
        trying,
        unsure,
    }
}

/// The page with this name. All that has a page `/` for a pupil, with an AI, is in `states`.
pub fn shown(name: &str) -> ManagePage<'static> {
    use Choice::{InUse, LeftBehind};
    let no_ai = |page: &Page| made_without_ai(&first(page));
    let page = |now, apps, earlier| Page {
        now,
        apps,
        earlier,
        not_here: None,
    };
    let own = Now::Own {
        words: Some(steps()),
    };
    match name {
        "no wish, a teacher" => with(&first(&alone(Now::NoWish)), Role::Teacher, true),
        "no wish, a parent" => with(&first(&alone(Now::NoWish)), Role::Parent, true),
        "no wish, no AI" => no_ai(&alone(Now::NoWish)),
        "their own app, no AI" => no_ai(&alone(own)),
        "out of date, with all of that and no AI" => no_ai(&page(
            Now::OutOfDate { words: steps() },
            apps(InUse, LeftBehind),
            earlier(&[("one", Became::NotKept)]),
        )),
        "in line, still" => made(&Shows::First {
            page: &alone(Now::InLine {
                words: steps(),
                before: 0,
            }),
            still: true,
            problem: None,
        }),
        name => match (state(name), name.strip_suffix(", no AI").and_then(state)) {
            (Some(now), _) => made(&first(&alone(now))),
            (None, Some(now)) => no_ai(&alone(now)),
            (None, None) => with_apps(name),
        },
    }
}

/// A page `/` with more than one app below it.
fn with_apps(name: &str) -> ManagePage<'static> {
    use Choice::{InUse, LeftBehind, Possible, Updating};
    let page = |now, apps, earlier| Page {
        now,
        apps,
        earlier,
        not_here: None,
    };
    let own = Now::Own {
        words: Some(steps()),
    };
    match name {
        "their own app" => made(&first(&page(own, apps(Possible, InUse), vec![]))),
        "their own app, trouble with a wish" => made(&Shows::OnlyTheApp {
            page: &page(own, apps(Possible, InUse), vec![]),
        }),
        "the normal app, trouble with a wish" => made(&Shows::OnlyTheApp {
            page: &page(
                Now::Normal,
                apps(InUse, LeftBehind),
                earlier(&[("one", Became::NotKept)]),
            ),
        }),
        "the normal app" => made(&first(&page(Now::Normal, apps(InUse, Possible), vec![]))),
        "the normal app, theirs is left behind" => {
            made(&first(&page(Now::Normal, apps(InUse, LeftBehind), vec![])))
        }
        "the normal app, one of theirs is left behind" => {
            let clock = App {
                version: wish("clock"),
                words: Some(text("Show a clock.")),
                is: LeftBehind,
            };
            let apps = [apps(InUse, Possible), vec![clock]].concat();
            made(&first(&page(Now::Normal, apps, vec![])))
        }
        "the normal app, during an update" => {
            made(&first(&page(Now::Normal, apps(InUse, Updating), vec![])))
        }
        "it waits, with an app" => {
            let waits = Now::Waits { words: steps() };
            made(&first(&page(waits, apps(InUse, Possible), vec![])))
        }
        "out of date, with an app and earlier wishes" => made(&first(&page(
            Now::OutOfDate { words: steps() },
            apps(InUse, Possible),
            earlier(&[
                ("one", Became::NotKept),
                ("two", Became::NotBuilt),
                ("three", Became::OutOfDate),
            ]),
        ))),
        name => for_another(name)
            .or_else(|| for_an_old_version(name))
            .unwrap_or_else(|| answer(name)),
    }
}

/// A page `/` for somebody who uses the app of somebody else.
fn for_another(name: &str) -> Option<ManagePage<'static>> {
    let own = || on_another(Now::Own { words: None }, &[]);
    Some(match name {
        "the app of somebody else" => made(&first(&own())),
        "the app of somebody else, no AI" => made_without_ai(&first(&own())),
        "the trial is over, on the app of somebody else" => made(&first(&on_another(
            Now::Over { words: steps() },
            &[("one", Became::NotKept)],
        ))),
        "an earlier wish again, on the app of somebody else" => made(&first(&on_another(
            Now::Again {
                words: steps(),
                card: None,
            },
            &[],
        ))),
        _ => return None,
    })
}

/// A page `/` for somebody who stayed on their version when the app was updated.
fn for_an_old_version(name: &str) -> Option<ManagePage<'static>> {
    let page = |now| Page {
        apps: apps(Choice::Possible, Choice::InUse),
        not_here: Some(NotHere::OldVersion),
        ..alone(now)
    };
    let words = steps();
    let now = match name {
        "their own app, an old version" => Now::Own { words: Some(words) },
        "not built, on an old version" => Now::NotBuilt {
            words,
            no: No::WaitsForUpdate,
        },
        "an earlier wish again, on an old version" => Now::Again { words, card: None },
        _ => return None,
    };
    Some(made(&first(&page(now))))
}

/// A page `/` with nothing below it.
fn state(name: &str) -> Option<Now> {
    let words = steps();
    let in_line = |before| Now::InLine {
        words: steps(),
        before,
    };
    let look_at = Label::new("Messages").unwrap();
    Some(match name {
        "no wish, a pupil" => Now::NoWish,
        "an earlier wish again" => Now::Again { words, card: None },
        "an earlier wish again, not like that" => Now::Again {
            words,
            card: Some(card(LATE)),
        },
        "in line, it is next" => in_line(0),
        "in line, one before it" => in_line(1),
        "in line, more before it" => in_line(3),
        "the test is written" => working(At::WritesTest, 1),
        "the test is written again" => working(At::WritesTest, 2),
        "it is built" => working(At::WritesCode, 1),
        "it is built again" => working(At::WritesCode, 3),
        "it is tested" => working(At::RunsTest, 2),
        "it gets ready" => working(At::GetsReady, 1),
        "it waits" => Now::Waits { words },
        "ready" => ready(trying(7), some_parts()),
        "ready, all noticed" => ready(trying(7), Unsure::default()),
        "ready, with cards" => ready(decided(), Unsure::default()),
        "ready, but a check of the owner fails" => ready(no_date(), Unsure::default()),
        "ready, but nobody knows about the next update" => ready(not_tried(), Unsure::default()),
        "ready, one more day" => ready(left(86_400 + 3_599), Unsure::default()),
        "ready, less than an hour" => ready(left(3_599), Unsure::default()),
        "the trial is over" => Now::Over { words },
        "not built" => Now::NotBuilt {
            words,
            no: No::OtherPeople,
        },
        "the app does it already" => Now::NotBuilt {
            words,
            no: No::Already { look_at },
        },
        "out of date" => Now::OutOfDate { words },
        _ => return None,
    })
}

fn later() -> Problem {
    Problem::Later {
        kind: "virtax: no answer",
        why: "secret: the wish of ana".to_owned(),
    }
}

/// What a form that did not work gets, and the question before a wish ends.
fn answer(name: &str) -> ManagePage<'static> {
    let (words, typed, id) = (&steps(), "And a clock.", &version("steps"));
    let not_sent = |typed, why| made(&Shows::NotSent { typed, why });
    let not_here = |why| made(&Shows::NotHere { typed, why });
    let ends = |to, is_tried| {
        made(&Shows::EndsTheWish {
            wish: id,
            is_tried,
            words,
            to,
        })
    };
    let normal = Page {
        now: Now::Normal,
        apps: apps(Choice::InUse, Choice::Possible),
        earlier: vec![],
        not_here: None,
    };
    let not_there = |problem| {
        made(&Shows::First {
            page: &normal,
            still: false,
            problem: Some(problem),
        })
    };
    match name {
        "another app, but an update" => not_there(&Problem::Updating),
        "another app, but trouble" => not_there(&later()),
        "one at a time" => made(&Shows::OneAtATime { typed }),
        "on the wish of somebody else" => not_here(NotHere::AnothersWish),
        "on an old version" => not_here(NotHere::OldVersion),
        "nothing typed" => not_sent("", NotSent::Empty),
        "too long" => not_sent(typed, NotSent::TooLong),
        "something that nobody sees" => not_sent(typed, NotSent::Unseen),
        "a form from another session" => not_sent(typed, NotSent::TooOld),
        "did it arrive?" => not_sent(typed, NotSent::NoAnswer),
        "signed out" => made(&Shows::SignedOut { typed }),
        "no answer about the session" => made(&Shows::NoAnswer { typed }),
        "sent without an AI" => made(&Shows::NoAi { typed }),
        "another app ends the wish" => ends(&AppVersion::Main, false),
        "another app of theirs ends the wish" => ends(&wish("colours"), false),
        "another app ends what they try" => ends(&wish("colours"), true),
        "no answer from the stores" => made(&Shows::CantShow),
        name => question(name),
    }
}

/// "Keep this version?" and "Remove this version?"
fn question(name: &str) -> ManagePage<'static> {
    let (words, wish, trying) = (&steps(), &version("steps"), &trying(7));
    let (unsure, parts) = (&Unsure::default(), &some_parts());
    let yes_to = |trying, unsure, problem| {
        made(&Shows::Yes {
            words,
            trying,
            unsure,
            problem,
        })
    };
    let yes = |unsure, problem| yes_to(trying, unsure, problem);
    let late = &card(LATE);
    let no_to = |card, problem| {
        made(&Shows::No {
            wish,
            words,
            card,
            problem,
        })
    };
    let no = |problem| no_to(None, problem);
    match name {
        "yes?" => yes(parts, None),
        "yes, all noticed?" => yes(unsure, None),
        "yes, but a check of the owner fails?" => yes_to(&no_date(), unsure, None),
        "yes, but nobody knows about the next update?" => yes_to(&not_tried(), unsure, None),
        "yes, but too many records" => yes(unsure, Some(&Problem::TooManyRecords)),
        "yes, but an update" => yes(unsure, Some(&Problem::Updating)),
        "yes, but trouble" => yes(unsure, Some(&later())),
        "no?" => no(None),
        "no, but an update" => no(Some(&Problem::Updating)),
        "no, but trouble" => no(Some(&later())),
        "yes, with cards?" => made(&Shows::Yes {
            words,
            trying: &decided(),
            unsure,
            problem: None,
        }),
        "no to a card?" => no_to(Some((2, late)), None),
        "no to a card, but trouble" => no_to(Some((2, late)), Some(&later())),
        _ => panic!("no page has the name {name:?}"),
    }
}

/// Some parts have others in them.
fn full(text: &str) -> String {
    let fill = |text: String, (name, part): &(&str, &str)| text.replace(name, part);
    let once = PARTS.iter().fold(text.trim().to_owned(), fill);
    PARTS.iter().fold(once, fill)
}

/// By this the other tests know a page.
#[derive(Debug, PartialEq)]
pub struct Known {
    status: u16,
    heading: String,
    /// What went wrong, above the rest.
    problem: Option<String>,
    /// How far a wish has come. The heading is the same at each step.
    steps: Vec<String>,
}

impl Known {
    /// `text` is a page as `reader.rs` gives it.
    pub fn read(status: u16, text: &str) -> Self {
        let line = |mark: &str| text.lines().find_map(|line| line.strip_prefix(mark));
        let marks = ["- ✓ ", "- ● ", "- ○ "];
        let is_step = |line: &&str| marks.iter().any(|mark| line.starts_with(mark));
        Self {
            status,
            heading: line("# ").unwrap_or_default().to_owned(),
            problem: line("! ").map(str::to_owned),
            steps: text.lines().filter(is_step).map(str::to_owned).collect(),
        }
    }
}

fn page(name: &str) -> (Says, &'static str) {
    let found = PAGES.iter().find(|(known, _, _)| *known == name);
    let (_, says, text) = found.unwrap_or_else(|| panic!("no page has the name {name:?}"));
    (*says, text)
}

/// All that this page says, as `reader.rs` gives it.
pub fn whole(name: &str) -> String {
    full(page(name).1)
}

pub fn known_by(name: &str) -> Known {
    let (says, text) = page(name);
    let status = match says {
        Says::Fine => 200,
        Says::NotUnderstood => 400,
        Says::NotThere => 404,
        Says::NotPossible => 409,
        Says::Failed => 502,
        Says::NotNow => 503,
    };
    Known::read(status, text)
}

#[test]
fn every_state_says_what_it_is() {
    let mut wrong = Vec::new();
    for (name, says, text) in PAGES {
        let page = shown(name);
        let (reads, expected) = (read(&page.body), full(text));
        if reads != expected {
            wrong.push(format!(
                "--- {name}: expected\n{expected}\n--- but it says\n{reads}\n"
            ));
        }
        if page.says != says {
            wrong.push(format!(
                "--- {name}: {says:?} expected, but it is {:?}\n",
                page.says
            ));
        }
        // Whoever has many tabs open sees only the title, and a screen reader says it first.
        let heading = expected.lines().next().unwrap().trim_start_matches("# ");
        if page.title != heading {
            wrong.push(format!("--- {name}: the title is {:?}\n", page.title));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// What the owner's check looked for, in plain words. A long text is cut: the person has to know which one it is, and
/// not all of it.
#[test]
fn every_failed_check_of_the_owner_has_its_sentence() {
    let label = |text: &str| Label::new(text).unwrap();
    let text = |text: &str| Text::new(text).unwrap();
    let long = "x".repeat(81);
    let cut = format!(
        "As a pupil, it looks for \"{}…\" on a page and doesn't find it.",
        "x".repeat(80)
    );
    for (role, misses, sentence) in [
        (Role::Pupil, Misses::Text(text(&long)), cut.as_str()),
        (
            Role::Teacher,
            Misses::Text(text("22 Jan")),
            "As a teacher, it looks for \"22 Jan\" on a page and doesn't find it.",
        ),
        (
            Role::Parent,
            Misses::NotAbsent(text("Ben")),
            "As a parent, it finds \"Ben\" on a page where it shouldn't be.",
        ),
        (
            Role::Pupil,
            Misses::Link(label("Tasks")),
            "As a pupil, it looks for the link \"Tasks\" and can't follow it.",
        ),
        (
            Role::Pupil,
            Misses::Form(label("Hand in")),
            "As a pupil, it can't send the form \"Hand in\".",
        ),
        (
            Role::Teacher,
            Misses::Else,
            "As a teacher, it finds a page that isn't as it should be.",
        ),
    ] {
        let page = alone(ready(fails(role, misses), Unsure::default()));
        let text = read(&made(&first(&page)).body);
        assert!(text.contains(sentence), "{sentence} expected:\n{text}");
    }
}

/// It is about the whole version, and the cards are about parts of it.
#[test]
fn the_warning_stands_above_what_the_ai_decided() {
    let both = || Trying {
        cards: decided().cards,
        ..no_date()
    };
    let unsure = &Unsure::default();
    let question = made(&Shows::Yes {
        words: &steps(),
        trying: &both(),
        unsure,
        problem: None,
    });
    for page in [
        made(&first(&alone(ready(both(), unsure.clone())))),
        question,
    ] {
        let text = read(&page.body);
        let at = |heading: &str| text.find(heading).unwrap_or_else(|| panic!("{text}"));
        let warning = at("## At the next update");
        assert!(warning < at("## What the AI decided for you"), "{text}");
    }
}

#[test]
fn every_no_has_its_sentence() {
    let send = full("{send}");
    for (no, sentence) in sentences() {
        let page = shown_no(no.clone());
        // Nobody has to look for other words if theirs were not the reason.
        let label = if matches!(
            no,
            No::NoAnswer | No::Updated | No::WaitsForUpdate | No::Owner { .. }
        ) {
            "Your wish"
        } else {
            "Say it another way"
        };
        let expected =
            format!("# We didn't build this wish\n{sentence}\n{label}\n[Tick off steps.]\n{send}");
        assert_eq!(read(&page.body), expected, "{no:?}");
    }
}

fn shown_no(no: No) -> ManagePage<'static> {
    let page = alone(Now::NotBuilt { words: steps(), no });
    made(&first(&page))
}

/// Rounded down, so that no page promises more time than there is.
#[test]
fn times_are_told_in_whole_numbers() {
    let line = |now, starts: &str| {
        let text = read(&made(&first(&alone(now))).body);
        let line = text.lines().find(|line| line.starts_with(starts));
        line.unwrap_or_else(|| panic!("{text}")).to_owned()
    };
    for (seconds, says) in [
        (0, "just now"),
        (59, "just now"),
        (60, "1 minute ago"),
        (119, "1 minute ago"),
        (120, "2 minutes ago"),
        (3_599, "59 minutes ago"),
        (3_600, "1 hour ago"),
        (7_200, "2 hours ago"),
        (86_399, "23 hours ago"),
        (86_400, "1 day ago"),
        (172_800, "2 days ago"),
    ] {
        let since = Time::from_seconds(school_time().seconds() - seconds).ok();
        let now = Now::Working {
            words: steps(),
            since,
            at: At::WritesCode,
            try_number: 1,
            asks_if_okay: true,
        };
        let expected = format!("You sent it {says}. It can take a while.");
        assert_eq!(line(now, "You sent it"), expected, "{seconds} s");
    }
    for (seconds, says) in [
        (604_800, "7 more days"),
        (604_799, "6 more days and 23 hours"),
        (176_399, "2 more days"),
        (172_800, "2 more days"),
        (172_799, "1 more day and 23 hours"),
        (93_600, "1 more day and 2 hours"),
        (90_000, "1 more day and 1 hour"),
        (89_999, "1 more day"),
        (86_400, "1 more day"),
        (86_399, "23 more hours"),
        (18_000, "5 more hours"),
        (7_199, "1 more hour"),
        (3_600, "1 more hour"),
        (3_599, "less than an hour"),
        (0, "less than an hour"),
    ] {
        let now = ready(left(seconds), Unsure::default());
        let expected =
            format!("You can try it for {says}. Until you say yes, your app stays as it is.");
        assert_eq!(line(now, "You can try it for"), expected, "{seconds} s");
    }
}

/// Whoever follows a wish sees what happens without a click. Whoever types loses nothing.
#[test]
fn only_a_page_that_changes_by_itself_loads_again() {
    let every_ten_seconds = NonZeroU8::new(10);
    for (name, _, text) in PAGES {
        let page = shown(name);
        let changes = text.contains("{looks}") || name == "no answer from the stores";
        let again = every_ten_seconds.filter(|_| changes);
        assert_eq!(page.again_after, again, "{name}");
        // The frame looks for exactly these letters, and otherwise the page would stay as it is.
        for (at, _) in page.body.match_indices("<input").filter(|_| changes) {
            let input = &page.body[at..];
            assert!(
                input.starts_with("<input type=\"hidden\" "),
                "{name}: {input}"
            );
        }
    }
}

/// Whoever can't see the page hears a list of buttons, links and fields. "Use this" twice helps nobody.
#[test]
fn every_button_and_every_field_has_a_name_of_its_own() {
    for (name, _, _) in PAGES {
        let names = names(&shown(name).body);
        assert!(names.iter().all(|one| !one.is_empty()), "{name}: {names:?}");
    }
    let ideas = [("steps", "Tick off steps."), ("clock", "Show a clock.")];
    let apps = ideas.map(|(id, words)| App {
        version: wish(id),
        words: Some(text(words)),
        is: Choice::Possible,
    });
    let earlier = ideas.map(|(id, words)| Earlier {
        wish: version(id),
        words: text(words),
        became: Became::NotKept,
    });
    let page = Page {
        now: Now::Normal,
        apps: apps.into(),
        earlier: earlier.into(),
        not_here: None,
    };
    let names = names(&made(&first(&page)).body);
    let different: BTreeSet<_> = names.iter().collect();
    // Two buttons, two links, the field for a wish and its button.
    assert_eq!((names.len(), different.len()), (6, 6), "{names:?}");
}

/// Two links with the text "Not like this" are two for whoever sees the page. For everybody else each has to name its card.
#[test]
fn every_card_has_a_link_with_its_sentence_as_the_name() {
    let names = names(&shown("ready, with cards").body);
    for says in ["The list is on a page of its own.", LATE] {
        let its = names.iter().filter(|name| name.contains(says));
        assert_eq!(its.count(), 1, "{says}: {names:?}");
    }
}

/// Nobody checked whether something was decided. The page without a card has no word about it.
#[test]
fn without_a_card_the_page_says_nothing_about_decisions() {
    for name in ["ready", "ready, all noticed", "yes?", "yes, all noticed?"] {
        let text = read(&shown(name).body);
        assert!(!text.contains("decided"), "{name}: {text}");
    }
}

/// To the letter: their words, an empty line, and the sentence. They change it before they send it.
#[test]
fn the_form_has_their_words_and_the_card_below_them() {
    let again = Now::Again {
        words: text("Show me who missed two deadlines.\nIn a list."),
        card: Some(card(LATE)),
    };
    let typed = format!("Show me who missed two deadlines.\nIn a list.\n\nNot like this: {LATE}");
    let page = made(&first(&alone(again)));
    let all = everything(&page.body);
    assert!(all.contains(&typed), "{}", page.body);
}
