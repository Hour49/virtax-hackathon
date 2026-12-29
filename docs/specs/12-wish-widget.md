# 12. The wish widget: ask, try and keep without leaving the app

**Job:** a small button at the right edge of the app. Behind it a person says what should be different, tries it, and keeps it or not.
**Code:** `apps/control/src/frame/widget/` (script, style), `apps/control/src/manage/wishes/widget.rs` (words). **Needs:** 03, 04, 11.

**State, 28 December 2026: both parts are built. The button and the panel have run twice on virtax,** in the two film runs ([the first](../../evidence/golden-1/README.md#the-film-run-of-28-december), [the second](../../evidence/golden-1/README.md#the-second-film-run-of-28-december)): each time a test program sent the same wish there, tried it and kept it. The words that they have now, and the line that says where the change is, were there in the second run only. **"Show us the place" (part 2) has run offline only,** with fakes for virtax, the databases and the AI, in Chromium and Firefox. What has run of the shared branch is in [13](13-shared-branch.md). No person has used any of it yet. The drawing with invented data is `.agents/reports/widget/widget.html`.

## What a person sees

One button, one small panel, on a phone a sheet at the bottom. The states are those of `Now` (`manage/wishes/stands.rs`), and there is no new one. No word about servers, versions, forks or tests.

| `Now` | The button | The panel |
|---|---|---|
| `NoWish`, `Again` | Make a wish | "What should be different?", a field, "Send", and "Show us the place" (part 2) |
| `InLine`, `Working`, `Waits` | Building, with a ring (standing still if somebody wants no motion) | "We are on it": **Checking your wish**, **Building**, **Ready: try it**. Or "Your wish is in line", "Your wish has to wait" |
| `NotBuilt`, `OutOfDate`, `Over` | Make a wish, with a dot until it was read | What became of it, in the sentences of today and of spec 11, and "Say it another way" with their words |
| `Ready`, on `app` | Ready: try it | Their words and "Try it", which leads to `try` |
| `Ready`, on `try` | Keep it? | A small strip, so that the change can be seen: "You are trying it", where the change is, what each button does, "Keep it", "No", and "More" (a `details`) with their words and what the AI decided (at most three cards). If it decided something, the strip says so |
| `Own`, `Normal` | Make a wish | The field for the next wish, and "Which app do you use?" |

- **"Checking your wish"** is `At::AsksIfOkay`. "Building" is everything from `WritesTest` to `GetsReady`. When the first step is done it reads "We checked what your wish is for", and a wish that nobody asked about has no such step (spec 11).
- **Under the field stands** "Only your own app changes, and you try it first." and "An AI service on the internet gets your words, exactly as you type them, and builds the change. So no names, and nothing private." So nobody writes a child's name into it without knowing that.
- **"No" asks what is wrong.** With an answer, the trial ends and a new wish begins: the old words, an empty line and "Not like this: ...", as with a card today. The AI hears only these words of the person, and nothing of what the trial showed. "Just remove it" only ends the trial.
- **"Keep it" works at once,** without the second question of today, because one can go back at any time. (orchestrator, 28 December 2026.) Above it stands what changes: "Keep it: from then on it can save and send in your name. You can go back to the normal app at any time." And above that: "No: it goes away for you, with what you saved while you tried it." It isn't where "Try it" was, so a double click doesn't do both. What stands on that second page today stays: if the owner's checks fail, the panel says "This will probably not come along with the next update." with a link to the page on `manage`.
- **The strip on `try` says where the change is,** first of all: "New on the first page: "Missed two in a row"." or "Look around, then decide." It is the sentence of the yellow bar, from the frozen check and never from the page ([03](03-router.md), "The bar of a trial"). It isn't there if the normal app stands in the frame because the version can't start, nor for the change of somebody else: that sentence of the AI is for whoever wished. (orchestrator, 28 December 2026.)
- **After a yes, one way back is named:** "Only your own app changed. You can go back at any time: press "Make a wish" and choose "The normal app"."
- **The yellow bar goes away.** Our thin bar stays, also on `try`: whose app it is, "Open again", the name. "Sign out" is on `app` only, and `try` has "Back to my app": `try` takes no other form than yes and no. An owner keeps "My wishes" too, because it is their way to the map. The pages in the frame name "Open again", so it can't go.
- **Two empty places for spec 13:** `others` (below the form) and `share` (at the person's own change that is in use). They take finished, escaped markup or nothing. `trying` knows who made the wish.

## How it works

1. **It stands outside the frame,** in our page on `app` and `try`. The app's frame and its policy don't change: no scripts, a random address.
2. **The server makes the inside.** `GET /wish` on `app` and `try` answers with a piece of markup, made from the same `Page` as `/` on `manage` (see "The piece"). Our script puts it into the panel. It sends each form in it to the same address and shows the answer. It asks no machine, so it wakes nobody's app and keeps none awake.
3. **Our page gets its first script:** one file of ours, in the page, with the nonce of that answer. `script-src 'nonce-...'` and `connect-src 'self'` stand only on the two pages with the app in them. All other pages of ours stay without a script. It listens to no messages, stores nothing in the browser, and takes no address from an answer.
4. **While a wish is open, it asks again every 10 seconds** (starting value), and only if the tab can be seen. It changes the panel only if the state is another one, and never while something is typed.
5. **After "Keep it"** the script opens `app`, whose address it has from our page, and the panel says once "It is yours now".
6. **Without scripts, or until the first answer has come, everything is as today:** the bar with its links, the yellow bar on `try`, the pages on `manage`. The script hides the old links only when the widget is there.
7. **If an answer doesn't come,** what was typed stays in the field, and the panel says that we don't know if it arrived. The number of a wish makes sure that it counts once (`Deed::Wish`).

**With the keyboard and a screen reader:** the panel is a labelled `dialog` that doesn't lock the page. Opening it moves the focus in, Escape closes it and puts the focus back on the button. A new state is said once in a `role="status"`. Every target is at least 44 px high. At 360 px nothing leaves the window, and the sheet covers at most 72 % of the height.

### The piece

One `<section class="wish">` with an `<h2>`. The tests and the script know it by these words:

| On the section | |
|---|---|
| `data-state` | `write`, `line`, `working`, `waits`, `no` (`NotBuilt`), `old` (`OutOfDate`), `over`, `ready`, `trying`, `why` ("No, because"), `kept`, `mine`, `stale` (below) |
| `data-button` | The words on the closed button |
| `data-again` | After so many seconds the script asks again. Only on `line`, `working` and `waits` |
| `data-goes="app"` | The script opens `app` now. Only on the answer to "Keep it", to both ways of "No", and to "Use this", because the app in the frame is the one of before |
| `data-goes="try"` | The script opens this page on `try` anew. Only on `stale`, if another version is tried now |
| `data-news` | The button has a dot. When the panel opens, the script asks `/wish?read`, and that answer has a cookie for this browser |

- The closed button is `button.wish-button`, and our script makes it. If an answer to a form gets lost, it says "We don't know if it arrived. Send it again: it counts only once."
- Forms: `/wish` (`words`, the number), `/use`, `/trial/yes`, `/trial/no` (`because`, and two buttons called `then`: `again` for "Send, and build it again", `remove` for "Just remove it"). Each has its one-time ID.
- A link to `/wish?...` opens in the panel: `?no` asks what is wrong, `?no&card=2` with that sentence of the AI in the field, `?again=<wish>` has the old words in the field. Every other link is a usual one.
- **What nobody can see is refused** in each of the three fields whose text goes to the AI, as in spec 11 (decision 9): a wish on `app`, the answer to "What is wrong with it?", and the whole text that comes back after a trial. The text stands in the field without those characters, and nothing has changed.
- If something is wrong with a form, the same piece comes again with what was typed and the reason in a `.problem`. With `then=again`, everything is looked at before the trial ends. If the new wish then can't be written down, the piece is `write` with the whole new text in the field. On `try` that form goes to `/trial/no` once more, with the whole text in `words`: `try` takes no `/wish`, and the same text counts once.

### A panel belongs to its page

**Nobody keeps what they have not tried.** "Keep it" has no second question, so the change that it keeps has to be the one that stands beside it. And one browser can have several tabs: in one of them another version is tried by now, or another person has signed in. (vx-read, 28 December 2026, seen in a test.)

- **Our script says which page it is on:** `/wish?view=<view>`, the first label of the address that the app's frame has in this tab. Every link in the piece has it (`/wish?view=<view>&no`), and every form as the hidden field `view`.
- **The router knows what a view is:** whose session, on which address, and which version it really shows. The server compares that with the request, after `Origin` and before the ID. A form with a right ID does nothing if its view is wrong.

| The view | The answer |
|---|---|
| Of this session, on this address | As above |
| Of another session, or on another address | `stale`: "This page is from before", with "Open again", a usual link to `/`. No form and nothing of a wish. What somebody had just typed stands there to copy, in a field that can't be sent |
| Unknown, ended or missing. After a restart of our program every view is unknown | The same. We don't guess |
| On `try`, and another version is tried now | `stale` with `data-goes="try"`: the script opens this page anew, also after a look. Not if somebody had just typed something: it would be gone |
| On `try`, and its frame has not shown a page of the app yet: the machine still starts, or our own page stands there because it did not start | `trying` without "Keep it", with "You can keep it as soon as you see it here." The script looks again after each load of the frame, so the button comes with the change. A yes is `stale`. An answer of the app counts, no redirect, and no page of ours |
| On `try`, and since this page was opened the ledger says that the version can't start | A yes is `stale` |
| On `try`, and it shows the normal app because the version could not start | `trying` without "Keep it". "No" stays. No `data-goes`, or the page would open itself for ever |

`stale` is a 409 after a form and a 200 after a look. A look at a page of somebody else sets no cookie either.

**"Keep it" counts only after half a second in sight** (starting value). The strip comes by itself, at a place that a version knows, so a version could put its own "Next" there. A timer of the script begins when the strip can be seen, and begins again when the panel was closed, when the tab was away, and with each new strip. Until then the button is there and does nothing, for the keyboard too. It is `aria-disabled` and a little paler, so whoever is too early sees and hears why.

**The answer to a look never replaces the one to a form.** While a form is on its way, no look begins that could.

## Who may press

**Each address takes only its own buttons:** `app` takes `POST /wish` and `/use`, and for the changes of others `/others/try` and `/others/stop` ([13](13-shared-branch.md)). `try` takes `/trial/yes` and `/trial/no`. All others are a 404 there. They follow the rules of `manage`: the session, the `Origin` of the page that they stand on, and the one-time ID for exactly this deed. `is_deed` gets the name of the address, so a form from `app` is not taken as one from `try` or `manage`. A `GET` changes nothing.

**What an attacker would gain:** a yes to their version in somebody's name, a wish in somebody's name (it costs money and says what is built), a move to another app, or the words of somebody's wish. "Keep it" has no second question any more, so one false press is enough.

| A hostile version tries | What stops it | Red when it is off |
|---|---|---|
| To send our form from its page | Its `form-action 'self'` and the closed frame. Then, on our side, `Origin`: it is the version's random address. Then the ID, which follows from the session key | `Origin`, and the ID: one test each, with everything else right |
| To use an ID from another place or time: from `app` on `try`, from an older build, of another person | The ID is made from the session, the deed and what it is about (the version, say), and `Origin` has to be this address | One test for each of the three |
| To read `GET /wish` | It is another address, we allow nobody to read ours from there, and the frame can't connect to it. An answer has `frame-ancestors 'none'` | An answer that allows it |
| Not an attack: somebody else has signed in, and an old tab is still open | The view has to be of this session | A right form of the new session on the page of the other one |
| To be kept in place of another version, by an old page | The view has to show exactly this version | A right yes with the view of the other version, of `app`, of nobody, and without one |
| To be pressed as soon as the strip appears | "Keep it" counts only after half a second in sight | A press at once, after 450 ms, and after the panel or the tab was away (`widget.js`) |
| To make somebody press it | Our page can't be put into a frame, and the widget lies above the app's frame, so nothing of the app can cover it | The policy without `frame-ancestors` |
| To get a script into our page through the words of a wish, a card or a label | They are escaped, and only a script with the nonce of this answer runs | Escaping off, and `'unsafe-inline'` in place of the nonce: one test each |

**The new risk is the last row.** Until now our page had no script, so a mistake in escaping could show something false, but not press. Now two walls stand there, and each has its test.

**What stays:** a hostile version can say "Press Keep it to go on" on its page. Before the yes it can save only its own small records, and after it everything that the person may. No wall stops that, only the sentence above the button. And a version can draw a false widget inside its own page. A press there does nothing on our server, but what is typed there reaches that version's machine. It is the "fake login form" of spec 03 and goes into `docs/KNOWN.md`.

## Part 2: "Show us the place"

**The difficulty:** the frame has another address and no scripts, so our page doesn't know what is under the pointer, or how far somebody has scrolled. **We don't give the app's page a script for it.** The first plan did, and then only one wall of two would have stood between a pupil's text and a teacher (vx-read, 28 December 2026).

**The way: a second copy of the page, in which the known names are links of ours.**

1. Our page on `app` has one more random address from the beginning, in `data-point`, and `frame-src` names exactly the app's addresses and then this one, never a star. Our script makes the second frame when somebody points, and takes it away afterwards. It is as closed as the app's: no `allow-scripts`, and no `allow-forms`, too.
2. "Show us the place" makes a code for this address that works once. Each pointing gets a new code, and the one before ends. The router remembers for each view the last page that somebody **opened** in it, in memory only. It asks the version for it once more, as a page view that can't save. If the last thing in the view was the answer to a form, or no page was opened, there is nothing to ask for, and the panel has only the field. The panel can be there before the app is: so the script asks again when the app's frame has loaded, and puts in only the link. What somebody is typing stays as it is.
3. **Our code writes the copy anew** with a real HTML parser (`crates/pages`). Only elements and attributes from a list of ours come over, with the app's style files inside the page. Scripts, forms, frames, `meta`, `base` and every address of the app stay behind. **Each known name becomes a link of ours,** `/place/<number>`: a link or a button is exchanged for it, and in a heading or a label it stands around the text and takes its colour. So the look stays, but a button looks like a plain one of ours. No link lies over something: without a script nobody knows where a name stands.
4. The copy begins at its top. Above it our page says "Click what you mean", with "Choose from a list" and "Stop".
5. **A click on a name** loads `/place/<number>`. Our router answers it itself and remembers the number for this view. Numbers count the places of the copy, from 0. The answer is the copy once more, with a ring around the name and room above it (`scroll-margin`: without it, Chromium cuts the ring off). It is in memory until the pointing ends, 10 minutes at most (starting value), one for each person and with the size limits of a page and of a style file, and the version isn't asked again. The frame says to our page that it has loaded something, and nothing else, and our script asks `GET /wish`. **The note opens in the panel,** at the side and not under the pointer: nobody knows where that was.
6. The person reads the line before they send it: `At "Deadline" on the page "Assignments"`. The server makes it from the number. The page's name is its first heading, if that is a known name. **"Send" is the form for a wish, with its ID.** The click before it has changed nothing.
7. Every other address there is answered by our router too: "We don't know a name for this place."
8. **Without a place, the words go to the AI to the letter as typed.** So stored answers stay valid. With one, the line stands in front of them and is part of the wish.

**Which name.** The list is `names.json` (or the class app's `app-names.json`) with the renames of the live release. For the class app, four more texts are names only here (`ONLY_TO_POINT_AT` in `wiring/releases.rs`), so that its Home has places. They are not in `app-names.json`, because that file is part of the questions to the AI.

| What stands there | The name |
|---|---|
| A link, heading, button or label whose whole text is a known name | That one: "Assignments" |
| An element whose own text begins with a known name and a colon: "Deadline: 30 Dec 2026, 16:00" | The part before the colon: "Deadline" |
| The head of a column | The same, for the whole column |
| Anything else: a title, a name, a message | None. It is no link |

What comes out is always a word of our own list and never a piece of the page. If somebody's message begins with "Deadline: ", the line names the wrong place, and still nothing of the message is in it. Capital letters count, and the longest name that fits wins.

**"Choose from a list" (part 2a)** offers the same names as buttons in the panel, each once and in the order of the page, from the same reading of it. It needs no copy and no second frame. Without part 2b, "Show us the place" leads to it.

### The piece in part 2

- `view` is the one of part 1 ("A panel belongs to its page"), and the other ways stand behind it: `&point`, `&list`, and `&place=Deadline&page=Assignments` for a name of the list.
- Three more states. `point`: "Click what you mean", with "Choose from a list" and "Stop". `list`: a link for each name. `note`: the line, the field, "Send" and "Another place".
- `data-code` on `point`: the script opens `<data-point>/_enter?code=<data-code>` in the second frame. Whenever that frame has loaded something, it asks `/wish?view=<view>&pointed`: `point` without `data-code` before a click, and `note` after it. The frame stays as long as the state is `point`, or `note` after a click. After the 10 minutes the answer is `write`.
- The form of `note` has the two names in `place` and `page`, not a number: after an update a number could mean another name. The server takes only names from its list, and refuses everything else as a wrong form of a wish: 409, with the text in the field.
- The copy stands at `/` of that address. If the version doesn't answer our question, the panel has a `.problem` and the field.
- What was typed goes along from one state to the next: the script puts it into the new field.

**What an attacker would gain:** a click in the person's name, or a text of the page in the question to the AI.

| A hostile version tries | What stops it | Red when it is off |
|---|---|---|
| To put its own link, form, picture or refresh into the copy | Only what is on our list comes over | One page with all of them |
| To end our `<style>` with a `</style>` in its own style file, so that the rest never went through the list | A style file with `</` in it is left out, and the copy comes without it | Such a file with a link behind it |
| To hear of the pointing | After our one question, nothing at that address reaches the version | A request there that a machine gets |
| To have a place chosen by itself | There is no script and no refresh, and a place alone changes nothing | A `/place/2` without a wish leaves all rows as they are |
| To name something else, by its text or its style | Nothing. The person sees a wrong name before "Send" | |
| To get a piece of its text to the AI | A click sends only a number, and a wish only names from our list. Everything else is refused | A name and a message on the page, looked for in the question, and sent as a place |
| To point at a page of somebody else | The view has to be one of this session | The view of another person, and of another session |

**Tried before it is built** (`evidence/browser/point.js`, stand-ins in Chromium and Firefox): that such a copy keeps its look, that the click arrives, and that nothing of a hostile page comes along. If that fails, part 2 is the list alone.

## What changes for the tests and the stored runs

- **No stored run changes.** The old pages and their words stay, so the Rust tests that walk through them stay as they are. Those that say "no page of ours has a script" get the two exceptions by name.
- **`evidence/golden-1/people.js` and `evidence/browser/bar.js`** click links that the script hides. They get a browser context without scripts, one line each, and so test the way without scripts. Whether all of their steps work like that has not been tried yet.
- **`demo/record/update-take.sh`** clicks "More" and "Open again". Both stay.
- **New:** `evidence/browser/widget.js` goes the whole way through the widget, in Chromium and Firefox, at 1280, 390 and 360 px.

## Left out

- A place on something that only a wish has added: its names aren't in the list of the app.
- Pictures or a copy of the page for the AI, several notes at once, notes that stay on the page, and a note right under the pointer.
- Knowing without a question that the app in the frame is out of date. "Open again" stays.
- The owner's pages, the map and the tree. The widget doesn't lead there.

## Order

1. **Part 1:** the panel with the whole way. It can be merged alone, and "Show us the place" isn't there then.
2. **Part 2a:** the list. **Part 2b:** the click. If 2b isn't green by 30 December, 14:00, it stays out, and we say so.

Both parts were merged on 28 December (#521 and #530), and the film was recorded on virtax that evening.

## Done when

- [ ] Golden path 1 goes through the widget alone, in a browser: ask, try, keep. Another person's app doesn't change.
- [ ] "No, because ..." ends the trial, and the new wish has the old words and the reason. A stop of our program in between loses neither without a word.
- [ ] Each row marked "red when it is off" has its test, and was seen red.
- [ ] Without scripts, every page is the one of today.
- [ ] The question to the AI has no text of the page: a name and a message in the clicked place are looked for in it and not found.
- [ ] Keyboard only, 360 px and reduced motion: seen in a browser, with pictures.
