# What a hostile page can do in a real browser

`npm ci --ignore-scripts`, then `npm test`. It takes about 40 seconds and needs the browsers of Playwright 1.65.2 (`npx playwright-core install chromium firefox`; if one does not start on a bare Linux, also `npx playwright-core install-deps chromium firefox`). It is not part of CI. Everything stays on this computer: `*.localhost` names, and servers that only listen on 127.0.0.1.

The app's page comes from the **real router** (`apps/control/tests/frame/serve`) with the fakes behind it. For `npm test` it is told that the app has scripts. For the class app it runs none, and then most of these ways would not even begin. Our outer page is a **stand-in** (`outer` in `layers.js`), because each layer has to be switched off alone.

`npm run ours` puts the **real outer page** of `apps/control/src/frame` in its place: sign-in, frame, a save, the trial and sign-out.

`npm run back` leaves the app by our own bar and presses **"back"**: to the wishes, to the normal app and to the question after a yes, and once more after somebody else has signed in. The app has to be
there again, or a page of ours that says how to go on. Its pictures go into `scratch/`.

`npm run earlier` is a **hostile page that knows an earlier address of its frame**, and moves the frame there with data in the address: its own, the one of somebody who has signed out, of an old
version, of a trial, of the normal app, of another browser, and a made-up name. It fails if a request arrives where it may not, or if any app but its own hears of one.

`npm run shown` opens the **pages that the owner compares** in an update (spec 03, "Two pages side by side") on their real addresses (`apps/control/src/manage/updates/shown.rs`). They are hostile: 12 ways out while they load, and 6 with a click. The page around them is a stand-in.

`npm run starting` shows what a person sees while their machine **still starts**: the page in the frame comes back to the app by itself, and the answer to a form stays, with what was typed.

`npm run bar` looks at our bar on a phone and on a wide screen: its height, what can be seen, and what the button "More" shows. Its pictures go into `scratch/`.
It goes the way without scripts.

`npm run widget` asks, tries, keeps and refuses a wish through the widget (spec 12), at 1280, 390 and 360 px, with the keyboard, without motion and without scripts, and points at a place in the app. One story lets another person use a kept change (spec 13), with its pages on `manage`. The whole program is real, with fakes for virtax, the databases and the AI. `node widget.js firefox` takes one browser.

`npm run point` is the trial of spec 12, part 2b: can somebody click on a place in the app, although no page in a frame has a script? Our page, our server and the app are stand-ins. On 28 December 2026 all 21 rows were as expected in Chromium 159 and in Firefox 159 (one run each on one computer, at 18:38). What it printed is in [point-2026-12-28.txt](point-2026-12-28.txt).

`npm run end-it` ends our server on the page of `evidence/end-it` (spec 09, "End our server"): the first click, every place with the rule and without it, the keyboard, no network, and
an engine that does not start. It builds the page first, or takes a folder: `npm run end-it -- FOLDER`. `BROWSERS=chromium` takes one browser. Its pictures go into `scratch/`.

`npm run past-us -- FOLDER` changes words and saves on the page of `evidence/past-us` (spec 09, "Try to get a mistake past us") and compares each answer with the one of the program in the same folder. The folder is made by
`evidence/past-us/build`. Both browsers run at the same time.

`npm run slow` looks whether our page "This is taking longer than usual" (spec 03, "When the data takes too long") loads itself again in the real closed frame: once, the same address, and with the cookie of the view.

`npm run tree -- FOLDER` looks at the tree (`/map/tree`) with invented wishes on a wide screen, a laptop and a phone, light and dark, and in a window that is nearly square: whether picture and legend need scrolling at 1920x1080, whether anything touches or is cut off, and whether `?grow` ends as the same picture. `cargo run -p control --example tree-show -- FOLDER` writes the pages first. Its pictures go into `scratch/tree/`. With `-- FOLDER LEDGER PEOPLE RELEASE` it draws the stored ledger of a run that is over. The wishes and results are real then, but the time ("As of 12:00:00 UTC") and the owner's name ("Ms Ionescu") on that page are invented.

- **`ways.js`, `pages/hostile.html`:** 25 ways out, each inside a real click. Each runs without protection first, then with every layer but one, then with all of them. A way that doesn't get out without protection "says nothing" and never counts as stopped.
- **"Stopped" is not decided by waiting.** The hostile page sends a marker last. After that, the same way runs once more without protection. When that one has got out, we look at the others.
- **`address.js`:** whether a form save arrives, whether cookies can lock a person out, and what the next version finds of the one before it. On `localhost` and on `v.localhost`.
- **`programs.js`:** `npm run programs`. The programs of the live runs and of the film (`person.js`, [`people.js`](../golden-1/people.js), [`pages.mjs`](../../demo/record/pages.mjs)), as they are, at the real router and our real outer page, with stand-ins for the app's pages. The app's frame runs no scripts, and this shows that these programs still work in it. `CHROME=PROGRAM` takes another Chromium for `pages.mjs`, such as the one that the film uses.
- **`pupil.js`:** a teacher opens a page with a pupil's text in it (X12 of [`evidence/attacks`](../attacks/README.md), which starts it).
- **`person.js`:** one person at a running `control` on virtax: comes while it starts, signs in, saves, and looks again after a restart. `apps/control/tests/live-start.sh control` calls it.
- **`team-app-framed.js`:** the team app in a frame of another address, with normal motion, from the board to other pages and back. With `@view-transition` in the app's styles, the first click ended the tab in Chromium 159.0.8154.6.
- **`results/`:** raw results with date and browser versions. One run for each file. The one of 26 December is the first with a policy that also names an earlier address of the frame, as our real page does since then.
  The same ways are stopped by the same layers as before. It ran on Windows 11, with the program of the real router in a container.

`npm test` fails if a way gets out with all layers on, or if one no longer gets out without them.
