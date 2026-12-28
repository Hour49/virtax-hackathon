# The website

One story in two views: "What you see" is the app, "Behind it" is what runs at the same moment. It plays two stored runs on virtax. No server is needed: it is a folder of files.

    cd site && npm ci --ignore-scripts
    npm run build                     # types, then dist/
    npx vite preview --port 4177      # look at it

## Where everything comes from

- `story.py` makes `src/story.json` from the ledgers and outputs of two runs: `golden-1-2026-12-25-065015` (one wish, from the sentence to "Keep it") and `golden-2-2026-12-25-072530` (the update). `story.py --check` says whether the file is still what they give.
- `below.py` makes `src/below.json`, the attacks, the kill and the numbers against us, from the stored results. The attacks are read by `evidence/break-it/page`.
- A place on the time line is a line of the ledger. It is an order and never a time, because the runs' own files say that their times are not for publishing.
- Each pulse is a page that a test program opened in the run. The clicks in the five worlds are drawn: the run kept no list of them.
- The pages in the window and in the machines are the ones that the run kept (`src/pages`, `public/mini` by `minis.mjs`). In a plain test world it is the page of Toma, who has no wish, because the run kept no page of a test world.
- `public/preview.png`, the picture beside a shared link, is the page itself at the end of the story, taken by `preview.mjs` after a build. Take it again when the first screen changes.
- The second app: `public/tidewater-before.webp` and `tidewater-after.webp` are `evidence/team-app-wishes/pictures/busy-people-{before,after}.png`, made smaller with `convert -quality 80`.
- **Every sentence has its source in `test_sentences.py`,** also those of the sections below. A new or changed sentence without one is a failed test.

## Tests

    python3 site/test_story.py        # story.py on changed copies of the runs: each rule refuses
    python3 site/test_below.py        # below.py, and the numbers in its sentences
    python3 site/test_sentences.py    # each sentence against its file, and each link to a file
    python3 site/test_folder.py       # the rules of each address, and what folder.py refuses
    CH=... FF=... node check.mjs [OUT]                # dist/ alone
    FOLDER=... CH=... FF=... node check.mjs [OUT]     # the whole site, with the other pages

The Python tests run in CI. `check.mjs` is by hand: it serves the folder with its own `_headers`, as Cloudflare Pages reads them, goes through all steps and views in Chromium and Firefox at 1920, 1440, 1280, 1024, 768, 500, 390 and 360 pixels (it takes over 1.5 GB of memory), and looks for errors, blocked files, words that lie on each other, on the tree or leave the screen, a name that is covered on its strip, words, strips or tree under the app window, contrast under AA, keys, lost focus, reduced motion, and whether the story starts and stops as it should. `CH` and `FF` are the browsers of Playwright. `ONLY=390,360` walks only these widths. `motion.mjs measure OUT` counts frames and bytes, `look.mjs` and `parts.mjs` take pictures.

It doesn't see words inside the drawing (SVG and canvas), and of the canvas it only knows whether something is drawn under a word. Look at those yourself.

## Before it goes online, and on 2 January

The repository is public from 2 January, so until then a visitor gets a 404 behind "Code". The page says so beside "Code" (`<small>` in `index.html`) and under "Run it yourself", because `git clone` fails until then. Take both out on 2 January, and the second one out of `test_sentences.py` too.

`site/folder.py FOLDER --film FILM.mp4` puts everything together that goes online: the front page, `/film/`, `404.html`, `/end-it/`, `/past-us/`, `/break-it`, the licences of the fonts and one `_headers`. It takes a clean checkout, because the pages name their commit, and it publishes nothing. Walk it with `FOLDER=... node check.mjs` first. The three other pages keep their own builds and tests (`evidence/end-it`, `evidence/past-us`, `evidence/break-it`), and `/end-it/` and `/past-us/` share `evidence/end-it/look.css` with our colours and our font.

## The page of the film

`/film/` (`film/index.html`) needs no script. The film is not in git: `film.json` has its size, its SHA-256 and its address, and `folder.py` refuses another file. The address has the first signs of the SHA-256, so that a new cut never mixes with an old one in a cache. The subtitles are in the picture already, so the text track is off at first.

One can only jump in the film if the server answers a part of a file with 206. Cloudflare Pages itself answers 200 ([its documentation](https://developers.cloudflare.com/pages/configuration/serving-pages/)). The cache before our own address answers 206, also at the first request, for the types that it keeps: measured on 28 December 2026 with `.png`, `.webp` and `.js`, and `.mp4` is on [its list](https://developers.cloudflare.com/cache/concepts/default-cache-behavior/). So look at the film's own answer after the deploy, and never link to the address at pages.dev.

On 2 January "(public on 2 January)" goes from this page too, and out of `test_sentences.py`.

## The film and the page

They share the shapes and `src/tokens.json`. `#p=10.65&view=behind` in the address opens a moment, and `dispatchEvent(new CustomEvent('go', { detail: 10.65 }))` goes there.

`src/fonts/dots.py` made our Familjen Grotesk from the published one: the dots of i and j are a little higher, because on Linux "Behind it" read "BehInd It" at 15 and 16 pixels. It has no ligature for "fi", because "first" read "flrst".
