# 12. The wish widget: ask, try and keep without leaving the app

**Job:** a small button at the right edge of the app. Behind it a person says what should be different, tries it, and keeps it or not.
**Code:** `apps/control/src/frame/widget/` (script, style), `apps/control/src/manage/wishes/widget.rs` (words). **Needs:** 03, 04, 11.

**State, 28 December 2026: a plan. Nothing of it is built.** The drawing with invented data is `.agents/reports/widget/widget.html`.

## What a person sees

One button, one small panel, on a phone a sheet at the bottom. The states are those of `Now` (`manage/wishes/stands.rs`), and there is no new one. No word about servers, versions, forks or tests.

| `Now` | The button | The panel |
|---|---|---|
| `NoWish`, `Again` | Make a wish | "What should be different?", a field, "Send", and "Show us the place" (part 2) |
| `InLine`, `Working`, `Waits` | Building, with a ring (standing still if somebody wants no motion) | "We are on it": **Is it okay?**, **Building**, **Ready: try it**. Or "Your wish is in line", "Your wish has to wait" |
| `NotBuilt`, `OutOfDate`, `Over` | Make a wish, with a dot until it was read | What became of it, in the sentences of today and of spec 11, and "Say it another way" with their words |
| `Ready`, on `app` | Ready: try it | Their words and "Try it", which leads to `try` |
| `Ready`, on `try` | Keep it? | "You are trying it", what the AI decided (at most three cards), "Keep it", "No", "Later" |
| `Own`, `Normal` | Make a wish | The field for the next wish, and "Which app do you use?" |

- **"Is it okay?"** is `At::AsksIfOkay`. "Building" is everything from `WritesTest` to `GetsReady`.
- **"No" asks what is wrong.** With an answer, the trial ends and a new wish begins: the old words, an empty line and "Not like this: ...", as with a card today. The AI hears only these words of the person, and nothing of what the trial showed. "Just remove it" only ends the trial.
- **"Keep it" works at once,** without the second question of today, because one can go back at any time. (orchestrator, 28 December 2026.) What stands on that second page today stays: if the owner's checks fail, the panel says "This will probably not come along with the next update." with a link to the page on `manage`.
- **The yellow bar goes away.** Our thin bar stays, also on `try`: whose app it is, "Open again", the name, "Sign out". The pages in the frame name "Open again", so it can't go.
- **Two empty places for spec 13:** `others` (below the form) and `share` (at the person's own change that is in use). They take finished, escaped markup or nothing. `trying` knows who made the wish.

## How it works

1. **It stands outside the frame,** in our page on `app` and `try`. The app's frame and its policy don't change: no scripts, a random address.
2. **The server makes the inside.** `GET /wish` on `app` and `try` answers with a piece of markup, made from the same `Page` as `/` on `manage`. Our script puts it into the panel. It sends each form in it to the same address and shows the answer.
3. **Our page gets its first script:** one file of ours, in the page, with the nonce of that answer. `script-src 'nonce-...'` and `connect-src 'self'` stand only on the two pages with the app in them. All other pages of ours stay without a script. It has no listener for messages in part 1, stores nothing in the browser, and takes no address from an answer.
4. **While a wish is open, it asks again every 10 seconds** (starting value), and only if the tab can be seen. It changes the panel only if the state is another one, and never while something is typed.
5. **After "Keep it"** the script opens `app`, whose address it has from our page, and the panel says once "It is yours now".
6. **Without scripts, or until the first answer has come, everything is as today:** the bar with its links, the yellow bar on `try`, the pages on `manage`. The script hides the old links only when the widget is there.
7. **If an answer doesn't come,** what was typed stays in the field, and the panel says that we don't know if it arrived. The number of a wish makes sure that it counts once (`Deed::Wish`).

**With the keyboard and a screen reader:** the panel is a labelled `dialog` that doesn't lock the page. Opening it moves the focus in, Escape closes it and puts the focus back on the button. A new state is said once in a `role="status"`. Every target is at least 44 px high. At 360 px nothing leaves the window, and the sheet covers at most 72 % of the height.

## Who may press

`POST /wish`, `/trial/yes`, `/trial/no` and `/use` exist on `app` and `try` too, with the rules of `manage`: the session, the `Origin` of the page that they stand on, and the one-time ID for exactly this deed. `is_deed` gets the name of the address, so a form from `app` is not taken as one from `try` or `manage`. A `GET` changes nothing.

**What an attacker would gain:** a yes to their version in somebody's name, a wish in somebody's name (it costs money and says what is built), a move to another app, or the words of somebody's wish. "Keep it" has no second question any more, so one false press is enough.

| A hostile version tries | What stops it | Red when it is off |
|---|---|---|
| To send our form from its page | Its `form-action 'self'` and the closed frame. Then, on our side, `Origin`: it is the version's random address. Then the ID, which follows from the session key | `Origin`, and the ID: one test each, with everything else right |
| To use an ID from another place or time: from `app` on `try`, from an older build, of another person | The ID is made from the session, the deed and what it is about (the version, say), and `Origin` has to be this address | One test for each of the three |
| To read `GET /wish` | It is another address, we allow nobody to read ours from there, and the frame can't connect to it. An answer has `frame-ancestors 'none'` | An answer that allows it |
| To make somebody press it | Our page can't be put into a frame, and the widget lies above the app's frame, so nothing of the app can cover it | The policy without `frame-ancestors` |
| To get a script into our page through the words of a wish, a card or a label | They are escaped, and only a script with the nonce of this answer runs | Escaping off, and `'unsafe-inline'` in place of the nonce: one test each |

**The new risk is the last row.** Until now our page had no script, so a mistake in escaping could show something false, but not press. Now two walls stand there, and each has its test.

**What stays:** a version can draw a false widget inside its own page. A press there does nothing on our server, but what is typed there reaches that version's machine. It is the "fake login form" of spec 03 and goes into `docs/KNOWN.md`.

## Part 2: "Show us the place"

**The difficulty:** the frame has another address and no scripts, so our page doesn't know what is under the pointer, or how far somebody has scrolled. An overlay with coordinates would only guess. A script in the app's own frame would end the rule that protects a teacher from a pupil's text (X12).

**The way:** for the moment of pointing, a second frame lies above the app.

1. The router remembers for each view the last page that it showed, in memory only. It asks the version for this page once more, as a page view that can't save.
2. Our code puts the style files into it, and **our own small script in front of the first byte of the app**. The frame has a new random address that works once, and `sandbox="allow-scripts"` without `allow-same-origin`. Its policy: `default-src 'none'`, our nonce for the script, styles only in the page, no form, no connection.
3. The script tells our page three numbers: where the click was (two), and **the place in our list of known names**, or -1. The list is `names.json` (or the class app's `app-names.json`) with the renames of the live release. **The text that was clicked never leaves the frame** (see "Which name").
4. Our page takes a message only from this frame, only while somebody points, and only if it is three whole numbers in their range. The note opens there. The app below is as it was, with all that was typed.
5. The person sees the line before they send it: `At "Deadline" on the page "Assignments"`. The server makes it from the known names and refuses any other. The page's name is its first heading, if that is a known name. If neither has a known name, nothing is added, and the note says "We don't know a name for this place. Please say in your words where it is."
6. **Without a place, the words go to the AI to the letter as typed.** So stored answers stay valid. With one, the line stands in front of them and is part of the wish.

**Which name.** The script looks at the clicked element, and then at up to three around it, but never past a list item, a table row, a section or a form. The first of these that fits counts:

| What stands there | The name |
|---|---|
| A link, heading, button or label whose whole text is a known name | That one: "Assignments" |
| A text that begins with a known name and a colon: "Deadline: 30 Dec 2026, 16:00" | The part before the colon: "Deadline" |
| A field of a form | Its label, if that is a known name |
| A cell of a table | The head of its column, if that is a known name |
| Anything else: a title, a name, a message | None. Then only the page is named |

**Why that is safe:** what comes out is always a word of our own list and never a piece of the page. If somebody's message begins with "Deadline: ", the line names the wrong place, and still nothing of the message is in it. Capital letters count, and the longest name that fits wins.

**"Choose from a list"** does the same without a pointer: our server reads the page and offers the known names on it. No script stands in any page of the app for that.

**What an attacker would gain:** a script of theirs that runs while a person looks at their data, or a text of the page in the question to the AI.

| Who | What they get |
|---|---|
| A version that lies about its labels | A wrong known name in the note, which the person sees before "Send" |
| A pupil's text with a script, shown to a teacher | Nothing, as long as the nonce holds. **In the app's frame two walls stop it (sandbox and policy), here only the policy.** If it fell, the script could read this one page. It has no connection, no form and no cookie. It could still move its own frame, but only to addresses that `frame-src` names |

Red when it is off: `'unsafe-inline'` in place of the nonce; our script behind the app's text; `allow-same-origin` in the sandbox; a message from another frame; the text of the click in place of its number; a name that isn't in the list; a save in the second request.

**Tried before it is built:** that a page in such a frame shows its styles and that the click arrives, in Chromium and Firefox, with the hostile pages of `evidence/browser`. If that fails, part 2 is the list alone.

## What changes for the tests and the stored runs

- **No stored run changes.** The old pages and their words stay, so the Rust tests that walk through them stay as they are. Those that say "no page of ours has a script" get the two exceptions by name.
- **`evidence/golden-1/people.js` and `evidence/browser/bar.js`** click links that the script hides. They get a browser context without scripts, one line each, and so test the way without scripts. Whether all of their steps work like that has not been tried yet.
- **`demo/record/update-take.sh`** clicks "More" and "Open again". Both stay.
- **New:** `evidence/browser/widget.js` goes the whole way through the widget, in Chromium and Firefox, at 1280, 390 and 360 px.

## Left out

- A place on something that only a wish has added: its names aren't in the list of the app.
- Pictures or a copy of the page for the AI, several notes at once, and notes that stay on the page.
- Knowing without a question that the app in the frame is out of date. "Open again" stays.
- The owner's pages, the map and the tree. The widget doesn't lead there.

## Order

1. **Part 1:** the panel with the whole way. It can be merged alone, and "Show us the place" isn't there then.
2. **Part 2a:** the list. **Part 2b:** the click. If 2b isn't green by 30 December, 14:00, it stays out, and we say so.

## Done when

- [ ] Golden path 1 goes through the widget alone, in a browser: ask, try, keep. Another person's app doesn't change.
- [ ] "No, because ..." ends the trial, and the new wish has the old words and the reason. A stop of our program in between loses neither without a word.
- [ ] Each row marked "red when it is off" has its test, and was seen red.
- [ ] Without scripts, every page is the one of today.
- [ ] The question to the AI has no text of the page: a name and a message in the clicked place are looked for in it and not found.
- [ ] Keyboard only, 360 px and reduced motion: seen in a browser, with pictures.
