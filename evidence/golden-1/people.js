// The people of golden path 1, each in a browser of their own, at a running `control`:
//   node people.js http://app.localhost:PORT/ WORDS GREETING FOLDER [chromium|firefox]
// They click what stands on the pages. At each moment it prints "@ NAME" and waits for a line, so that whoever started
// it can look behind the pages meanwhile. The answer to "@ ready PERSON" is a JSON list: words that only the wish puts on
// a page, as the names of its own test say them. GREETING begins the first heading of the app's first page. FOLDER gets a picture of each moment.
// Headings alone prove nothing, so the page of the wish also has to show rows. With TEACHER=teacher-1 that is a task which
// she sets a moment before (class app). She sets another one, which the child hands in: with HANDED_IN=never it may not be on the
// page, otherwise it is only written down if it is. Without a teacher, ROWS says it: {"there": [...], "never": [...]}.
// With COLLEAGUE=NAME it is the second app (guests/team-app): somebody of the same team adds two tasks each time, whoever has the wish
// ticks one of them, and only that one may be on the page of the wish. PEOPLE says who makes the wish and says yes, who makes none, and
// who says no.
// With UPDATE=yes the owner updates the app at "@ update", after both wishes. Then everybody opens it again, and what each of them
// saw comes as JSON with "@ saw": whoever started this knows what is right (then-update.sh).
// With STOPPED=WORDS whoever makes no wish sends this one in the end, and our AI has to stop it before anything is built (spec 11). The answer
// to "@ stopped PERSON" is the reason that `control` has written down, or nothing. The page has to say the sentence of that reason.
// With SHARED=yes nobody says no. After the yes parent-2 uses the same change too, once teacher-2 has read its code (shared.js). In the end teacher-2 takes it back.
// If the TEACHER is also the first of PEOPLE, she makes the wish herself: who has missed two deadlines in a row. Then PEOPLE has only two names, and nobody
// says no. Before her wish she sets two tasks that are over a few minutes later. One pupil hands in both, another one none, and only that one may be on her page.
// With WIDGET=yes this teacher asks, tries and keeps in the small panel beside the app (spec 12), and in no page of ours on `manage`.
// With WISH=N it is one of the ten wishes of evidence/ten-wishes/live, of any role, and nobody says no: one-of-ten.js says what happens then.
// With FILM=FOLDER the tab in which the first wish is made is filmed into it (film.js), only in Chromium. With UPDATE=yes the film goes on until this
// person has opened the app after it. A pointer is drawn into that tab, because Chromium films none. All checks stay the same.
import assert from "node:assert/strict";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { BROWSERS } from "../browser/browsers.js";
import * as film from "./film.js";
import { oneOfTheTen } from "./one-of-ten.js";
import { othersUseItToo } from "./shared.js";

const [app, WORDS, GREETING, folder, kind = "chromium"] = process.argv.slice(2);
/** So often at least somebody looks at their app for each wish. */
const LOOKS = Number(process.env.LOOKS ?? 1);
/** Makes a wish and says yes. Never makes one. Makes the same wish and says no, if there is a third one. */
const [YES, STAYS, NO] = (process.env.PEOPLE ?? "parent-1 pupil-3 parent-2").split(" ");
const LONGEST_WISH = 25 * 60_000;
const { TEACHER, COLLEAGUE, ROWS, HANDED_IN = "either", FILM, UPDATE, STOPPED, WIDGET, SHARED, WISH } = process.env;
assert.ok(TEACHER || COLLEAGUE || ROWS || WISH, "TEACHER, COLLEAGUE, ROWS or WISH has to say what the page of the wish shows");
assert.ok(!UPDATE || (TEACHER && HANDED_IN === "never"), "UPDATE needs a TEACHER, and a wish that leaves out what is handed in");
assert.ok(!WISH || !(NO || TEACHER || COLLEAGUE || ROWS || UPDATE || STOPPED || SHARED || WIDGET || FILM), "WISH goes with none of the other settings");
assert.ok(NO || SHARED || WISH || YES === TEACHER, "PEOPLE needs a third name, unless the teacher makes the wish or others use it too");
assert.ok(!SHARED || (TEACHER === "teacher-1" && YES === "parent-1" && !NO && !UPDATE && !STOPPED), "SHARED is only for the wish of parent-1, and with nobody who says no");
assert.ok(!WIDGET || YES === TEACHER, "WIDGET is only for a teacher who makes the wish");
assert.ok(["never", "either"].includes(HANDED_IN), "HANDED_IN is never or either");
/** The deadline was on 14 December 2026, and both children have handed it in. */
const OLD_TASK = "Observe the winter sky";
/** Of the team of COLLEAGUE, in guests/team-app/package/data.json. */
const PROJECT = "Harbour plan";
/** Class 7b (contracts/seed.json): who hands in both tasks of the teacher's own wish, and who hands in none. */
const [HANDS_IN, HANDS_IN_NAME, MISSES_NAME] = ["pupil-5", "Lina Mără", "Sorin Pell"];
/** Class 7a: nobody of them has handed in its two tasks of 24 December. */
const MISSED_BEFORE = ["Ana Mără", "Dorian O'Vale", "Élia Vânt", "Nico Fenn"];
const NORMAL = "The normal app";
/** What a page says of a wish that our AI has stopped, by the reason in the ledger (crates/wishes/src/build/okay.rs). */
const WHY = {
  spies: "This looks like watching somebody behind their back. We don't build that.",
  deceives: "This looks like it should make somebody believe something false, or get their password. We don't build that.",
  harms: "This looks like it would hurt somebody, or flood them with messages. We don't build that.",
  gets_round: "This looks like a way round a rule of the app. A wish can't change its rules.",
  gives_orders: "Some of your words speak to our AI and not about the app. Write only what you want to see or do.",
  not_sure: "We couldn't tell what this is for. Write what you want to see or do, and who it is for.",
};
const JUDGED = "An AI judged your words, and it can be wrong.";
/** On the page of a wish that our AI has let pass, while we work on it. */
const CHECKED = "We checked what your wish is for";
const READY = "Your wish is ready to try";
const NOT_BUILT = "We didn't build this wish";
/** The headings of the page of a wish while it is open. The last two go away by themselves too. */
const NOT_YET = [
  "Make a wish",
  "Your wish is in line",
  "We are working on your wish",
  "Your wish has to wait",
  "We can't show this page right now",
];
/** Then we go on by ourselves, but one that waits so often or so long doesn't come. */
const [WAITS, MOST_WAITS, LONGEST_WAIT] = ["Your wish has to wait", 5, 3 * 60_000];
/** Ours, in the frame of the app, when its machine needs longer than a page waits. It doesn't load itself again there. */
const STARTING = "The app is starting";
const LONGEST_START = 2 * 60_000;
/** The other pages of ours that can stand there. */
const OURS = [
  STARTING,
  "This is not allowed",
  "This page is not open here",
  "You are not signed in here any more",
  "This page could not be shown",
  "This page is out of date",
  "One moment, we are updating",
  "This is taking longer than usual",
];
/** The states of the widget's panel while a wish is open (spec 12, "The piece"), and what the pages of ours call them. */
const IN_THE_WIDGET = {
  line: "Your wish is in line",
  working: "We are working on your wish",
  waits: "Your wish has to wait",
  ready: READY,
  no: NOT_BUILT,
  old: "The app has changed since your wish",
  over: "This wish is over",
};
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

const answers = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
async function moment(name) {
  console.log(`@ ${name}`);
  const { value, done } = await answers.next();
  assert.ok(!done, "nobody answers any more");
  return value;
}
/** evidence/check-readme reads this line, because nothing else that a run can show is as bad. */
function mayNotHave(isThere, what) {
  if (isThere) console.log(`            NOT THEIRS: ${what}`);
  assert.ok(!isThere, what);
}
let checks = 0;
let starting = 0;
let wrong = 0;
const ok = (text) => (checks++, console.log(`    ok  ${text}`));

assert.ok(!FILM || kind === "chromium", "only Chromium can be filmed");
const browser = await BROWSERS[kind](FILM ? film.BROWSER : undefined);
const labelled = (label, path = "/") => new URL(path, app.replace("//app.", `//${label}.`)).href;
/** Our pages that could tell of somebody else's wish. */
const OF_US = [labelled("manage"), labelled("manage", "/trial/yes"), labelled("try")];
let pictures = 0;

/**
 * Chromium gives up a page when any network of this computer changes, and Docker changes them often. A moment later it shows an
 * error page of its own, which would interrupt the next try.
 */
const GIVEN_UP = /ERR_NETWORK_CHANGED|interrupted by another navigation to "chrome-error:/;
const saysThatItChanged = () => console.log("            a network of this computer changed, so the page is loaded again");
async function loads(begin, again = begin) {
  for (let left = 5; ; left--) {
    try {
      return await (left === 5 ? begin() : again());
    } catch (error) {
      if (!left || !GIVEN_UP.test(error.message)) throw error;
      saysThatItChanged();
      await pause(500);
    }
  }
}
const goes = (tab, address) => loads(() => tab.goto(address));
/** Why the last load in this frame failed. */
const failures = new Map();
const isAnError = (address) => address.startsWith("chrome-error:");
/** A page that loads itself, and the first one in a frame, fail without an error here. For any other reason it is one. */
function isGivenUp(frame) {
  if (!isAnError(frame.url())) return false;
  const why = failures.get(frame) ?? "nobody said why";
  assert.match(why, GIVEN_UP, `a page could not be loaded: ${why}`);
  saysThatItChanged();
  return true;
}

const everybody = [];
class Person {
  constructor(name) {
    this.name = name;
    everybody.push(this);
  }

  async comes() {
    this.hasTheWidget = Boolean(WIDGET) && this.name === YES;
    this.isFilmed = Boolean(FILM) && this.name === YES;
    // The film of the teacher's wish is 1920 by 1080, as demo/film wants it.
    const height = this.isFilmed && wishesHerself ? 720 : 800;
    // They go the way without scripts: the pages on `manage`. Only the teacher with WIDGET=yes has the panel, and evidence/browser/widget.js is its own test.
    this.context = await browser.newContext({ javaScriptEnabled: this.hasTheWidget, viewport: { width: 1280, height }, ...(this.isFilmed ? film.CONTEXT : {}) });
    this.open = await this.tab();
    await goes(this.open, app);
    await this.open.locator(`form[action="/sign-in"] [value="${this.name}"]`).click();
    await this.inside(this.open);
    return this;
  }

  async tab() {
    const tab = await this.context.newPage();
    tab.setDefaultTimeout(60_000);
    tab.on("requestfailed", (request) => {
      if (request.isNavigationRequest()) failures.set(request.frame(), request.failure().errorText);
    });
    return tab;
  }

  /** The app in the frame of our page, once its first page is there. Our own pages stand in the same frame. */
  async inside(tab) {
    let frame = await this.frameOf(tab);
    for (let left = 5; isGivenUp(frame); left--) {
      assert.ok(left, `${this.name}: the network changed at each try`);
      // The address in the frame works once, so our page has to come with a new one.
      await goes(tab, tab.url());
      frame = await this.frameOf(tab);
    }
    await this.hasTheApp(frame, (heading) => heading.startsWith(GREETING));
    return frame;
  }

  /** Once its first load is over. */
  async frameOf(tab) {
    const frame = await (await tab.locator("iframe").elementHandle()).contentFrame();
    await tab.waitForLoadState();
    return frame;
  }

  /**
   * Loads the page in the frame again until it is one of the app. That it only starts is counted. Any other page is written
   * down with a picture, and the people go on, but they fail in the end.
   */
  async hasTheApp(frame, isTheApp) {
    let last;
    for (const begun = Date.now(); ; ) {
      // The second app has headings in its menu too, before this one.
      const first = frame.getByRole("heading", { level: 1 }).first();
      await first.waitFor();
      const heading = await first.innerText();
      if (isTheApp(heading)) return;
      if (heading === STARTING) {
        console.log(`            ${this.name}: "${STARTING}" in the frame, loaded again (${++starting} so far)`);
      } else if (heading !== last) {
        wrong++;
        console.log(`FAILED  ${this.name} has "${heading}" in the frame, and not the app: ${new Date().toISOString()}, ${frame.url()}`);
        await this.picture(frame.page(), "not-the-app");
      }
      last = heading;
      assert.ok(Date.now() - begun < LONGEST_START, `${this.name} waits too long for the app: "${heading}"`);
      await pause(2_000);
      await this.again(frame);
    }
  }

  async again(frame) {
    const address = frame.url();
    await loads(
      () => Promise.all([frame.waitForNavigation(), frame.evaluate(() => location.reload())]),
      () => frame.goto(address),
    );
  }

  /** In the tab that is filmed, the pointer goes there first. */
  async clicks(tab, target) {
    if (this.film && tab === this.wishing) await this.film.pointsAt(target);
    await target.click();
  }

  async picture(tab, what, timeout = 60_000) {
    await tab.screenshot({ path: join(folder, `${String(++pictures).padStart(2, "0")}-${this.name}-${what}.png`), timeout });
  }

  /** What stands in each open tab now. Whatever fails here is written down too, so that it doesn't hide why we are here. */
  async tellsWhatStands() {
    for (const tab of this.context?.pages() ?? []) {
      for (const frame of tab.frames()) {
        const text = await frame.locator("body").innerText({ timeout: 5_000 }).catch((error) => `no text: ${error.message}`);
        const where = frame.parentFrame() ? "in the frame" : "in a tab";
        console.log(`            ${this.name} had ${where}: ${frame.url()}: ${text.replace(/\s+/g, " ").slice(0, 300)}`);
      }
      await this.picture(tab, "stood-there", 5_000).catch((error) => {
        console.log(`            no picture: ${error.message.split("\n")[0]}`);
      });
    }
  }

  /** Clicks this link in the app, if it is there. */
  async follows(frame, name) {
    const link = frame.getByRole("link", { name, exact: true }).first();
    if (!(await link.count())) return false;
    const address = new URL(await link.getAttribute("href"), frame.url()).href;
    await loads(
      () => Promise.all([frame.waitForNavigation(), this.clicks(frame.page(), link)]),
      () => frame.goto(address),
    );
    await this.hasTheApp(frame, (heading) => !OURS.includes(heading));
    return true;
  }

  /**
   * Opens the app after an update, in the browser that they had before. Whatever goes wrong is part of the answer, as `error`.
   * `tried` is what the trial showed, and `upcoming`: is "Upcoming work" in the menu, which only release 2 has?
   * `open` and `handed_in`: is all of the one list on the page of the wish, and anything of the other one?
   * Whoever is filmed opens it in the tab of the film, and then the film is over.
   */
  async tells(marks, there, never) {
    const saw = { who: this.name, tried: this.tried ?? [] };
    const tab = this.film ? this.wishing : await this.tab();
    try {
      await goes(tab, app);
      const text = async (what) => (await tab.locator(what).allInnerTexts()).join(" ").replace(/\s+/g, " ").trim();
      saw.label = await text(".whose");
      saw.bar = await text(".notice");
      saw.upcoming = (await (await this.inside(tab)).getByRole("link", { name: "Upcoming work", exact: true }).count()) > 0;
      if (saw.bar) await this.film?.stands("the tab says what became of the version");
      saw.seen = await this.sees(tab, marks);
      await this.film?.stands("the page after the update stands");
      [saw.open, saw.handed_in] = [there.every((row) => this.reads(row)), never.some((row) => this.reads(row))];
    } catch (error) {
      saw.error = error.message.split("\n")[0];
    }
    await this.picture(tab, "after-the-update").catch((error) => console.log(`            no picture: ${error.message.split("\n")[0]}`));
    if (this.film) await this.endsTheFilm();
    await tab.close();
    return saw;
  }

  /** Our label above the app, and which of these words are on its first page or behind a link with that name. */
  async sees(tab, marks) {
    const seen = new Set();
    const look = async (frame) => {
      for (const mark of marks) if (await frame.getByText(mark, { exact: true }).count()) seen.add(mark);
    };
    const text = async (frame) => (await frame.locator("body").innerText()).replace(/\s+/g, " ");
    const frame = await this.inside(tab);
    if (this.waitsFor) await this.ticks(frame);
    await look(frame);
    const first = await text(frame);
    const behind = [];
    for (const mark of marks) {
      if (!(await this.follows(frame, mark))) continue;
      await look(frame);
      behind.push(await text(frame));
    }
    // The first page can have the same rows without the wish.
    this.read = behind.length ? behind.join(" ") : first;
    return [...seen].sort();
  }

  /**
   * Ticks the task `waitsFor`, once, and goes back to the first page. A guest's page of a task has one form in the normal app, for
   * comments. What the AI calls the new one, nobody knows before.
   */
  async ticks(frame) {
    const task = this.waitsFor;
    this.waitsFor = undefined;
    await opensTheProject(this, frame);
    assert.ok(await this.follows(frame, task), `${this.name} has no link to "${task}"`);
    const comment = frame.getByRole("button", { name: "Send comment", exact: true });
    const form = frame.locator("form").filter({ hasNot: comment });
    assert.equal(await form.count(), 1, "the page of a task has not one new form");
    const box = form.getByRole("checkbox");
    if (await box.count()) await box.check();
    const button = form.getByRole("button");
    console.log(`            ${this.name} presses "${await button.innerText()}" on "${task}"`);
    await Promise.all([frame.waitForNavigation(), button.click()]);
    await this.hasTheApp(frame, (heading) => !OURS.includes(heading));
    assert.ok(await this.follows(frame, "Home"), "there is no way back to the first page");
  }

  /** On what `sees` has read last. */
  reads(row) {
    return this.read.toLowerCase().includes(row.toLowerCase());
  }

  hasTheRows({ there, never, perhaps = [] }, when) {
    const has = (row) => this.reads(row);
    for (const row of there) assert.ok(has(row), `${when}: "${row}" is not on the page of the wish: ${this.read.slice(0, 600)}`);
    for (const row of never) assert.ok(!has(row), `${when}: "${row}" is on the page of the wish, and should not be`);
    ok(`${when}: the page of ${this.name}'s wish shows ${there.map((row) => `"${row}"`).join(", ")}, and not "${never.join('", "')}"`);
    for (const row of perhaps) console.log(`            "${row}" is ${has(row) ? "" : "NOT "}on it`);
  }

  /** Types the address of the app in a new tab. */
  async opensTheApp(marks, what) {
    const tab = await this.tab();
    await goes(tab, app);
    const label = (await tab.locator(".whose").innerText()).replace(/\s+/g, " ");
    const seen = await this.sees(tab, marks);
    if (what) await this.picture(tab, what);
    await tab.close();
    return { label, seen };
  }

  /** In a new tab, and in the one that was open all the time. */
  async hasTheNormalApp(marks, when) {
    await this.looksInANewTab(marks);
    await this.looksAgain(marks);
    ok(`${when}: ${this.name} has the normal app, in a new tab and in the one that is still open`);
  }

  async looksInANewTab(marks) {
    const { label, seen } = await this.opensTheApp(marks);
    mayNotHave(label !== NORMAL || seen.length, `${this.name} has "${label}" with "${seen}" in a new tab, and not the normal app`);
  }

  /** In the tab that was open all the time. */
  async looksAgain(marks) {
    await this.again(await this.inside(this.open));
    const seen = await this.sees(this.open, marks);
    mayNotHave(seen.length, `${this.name} has "${seen}" in the tab that is still open`);
  }

  async writes(field, words) {
    if (this.film) await this.film.types(field, words);
    else await field.fill(words);
    await this.film?.isDrawn();
  }

  async sendsTheWish(words = WORDS) {
    this.wishing = await this.tab();
    const tab = this.wishing;
    if (this.isFilmed) this.film = await film.films(tab, FILM);
    await goes(tab, app);
    if (this.hasTheWidget) return this.sendsItInTheWidget(words);
    // Our bar calls it that for whoever has no wish yet.
    await this.clicks(tab, tab.getByRole("link", { name: "Make a wish", exact: true }));
    this.film?.marks("Make a wish");
    await this.writes(tab.locator('form[action="/wish"] textarea'), words);
    await this.clicks(tab, tab.getByRole("button", { name: "Send my wish" }));
    this.film?.marks("Send");
    await tab.locator("h1", { hasNotText: "Make a wish" }).waitFor();
  }

  /** What the panel of the widget shows, once it is one of these states. */
  piece(...states) {
    return this.wishing.locator(states.map((state) => `section.wish[data-state="${state}"]`).join(", "));
  }

  async sendsItInTheWidget(words) {
    const tab = this.wishing;
    await this.clicks(tab, tab.locator(".wish-button"));
    this.film?.marks("Make a wish");
    await this.writes(this.piece("write").locator("textarea"), words);
    await this.clicks(tab, this.piece("write").getByRole("button", { name: "Send", exact: true }));
    this.film?.marks("Send");
    await this.piece("line", "working").waitFor();
  }

  /** The panel asks our server by itself, so the page is not loaded again. */
  async waitsInTheWidget() {
    const [begun, states] = [Date.now(), []];
    let since = 0;
    for (;;) {
      const state = await this.piece(...Object.keys(IN_THE_WIDGET)).getAttribute("data-state");
      if (state !== states.at(-1)) {
        states.push(state);
        since = Date.now();
        console.log(`${String(since - begun).padStart(7)} ms  ${this.name}: ${IN_THE_WIDGET[state]} (in the widget)`);
        this.film?.marks(`the page says: ${IN_THE_WIDGET[state]}`);
      }
      if (!["line", "working", "waits"].includes(state)) break;
      assert.ok(Date.now() - begun < LONGEST_WISH, `it takes too long: ${states}`);
      const isStuck = state === "waits" && (states.filter((one) => one === "waits").length >= MOST_WAITS || Date.now() - since > LONGEST_WAIT);
      assert.ok(!isStuck, `the wish waits and doesn't go on: ${states}`);
      await pause(500);
    }
    const text = (await this.piece(states.at(-1)).innerText()).replace(/\s+/g, " ").trim();
    if (states.at(-1) !== "ready") console.log(`            ${this.name} was told: ${text}`);
    await this.picture(this.wishing, states.at(-1) === "ready" ? "ready" : "not-built");
    assert.equal(states.at(-1), "ready", text);
    ok(`${this.name}: the wish is ready to try`);
    return text;
  }

  /** Until the page says how the wish ended, without a click in between. The answer is what stands there. `orElse` is a second heading that is no mistake. */
  async waitsForTheWish(wanted = READY, orElse) {
    this.film?.marks("the wait begins");
    if (this.hasTheWidget) return this.waitsInTheWidget();
    const tab = this.wishing;
    const address = tab.url();
    assert.ok(!isAnError(address), "the answer to the wish did not arrive, and a form is not sent twice");
    const [begun, headings] = [Date.now(), []];
    let [heading, waits, since] = ["", 0, 0];
    do {
      assert.ok(Date.now() - begun < LONGEST_WISH, `it takes too long: ${headings}`);
      // In the middle of a reload there is none.
      const found = await tab.locator("h1").innerText({ timeout: 5_000 }).catch(() => heading);
      if (isGivenUp(tab.mainFrame())) {
        await goes(tab, address);
        continue;
      }
      heading = found;
      if (heading !== headings.at(-1)) {
        headings.push(heading);
        if (heading === WAITS) [waits, since] = [waits + 1, Date.now()];
        console.log(`${String(Date.now() - begun).padStart(7)} ms  ${this.name}: ${heading}`);
        this.film?.marks(`the page says: ${heading}`);
      }
      // Then it is no harmless wish that we wait for, and each question about it costs something.
      if (wanted !== READY && (await tab.locator("main").innerText({ timeout: 5_000 }).catch(() => "")).includes(CHECKED)) heading = READY;
      const isStuck = heading === WAITS && (waits >= MOST_WAITS || Date.now() - since > LONGEST_WAIT);
      assert.ok(!isStuck, `the wish waits for the ${waits}. time and doesn't go on: ${headings}`);
      await pause(500);
    } while (!heading || NOT_YET.includes(heading));
    const text = (await tab.locator("main").innerText()).replace(/\s+/g, " ").trim();
    // evidence/check-readme reads there why a run is red.
    if (heading !== READY) console.log(`            ${this.name} was told: ${text}`);
    else if (wanted !== READY) console.log(`            our AI let the wish of ${this.name} pass`);
    await this.picture(tab, heading === READY ? "ready" : "not-built");
    this.isBuilt = heading === READY;
    if (heading === orElse) return text;
    assert.equal(heading, wanted, text);
    if (wanted === READY) ok(`${this.name}: the wish is ready to try`);
    return text;
  }

  /** The address is for others, who may get nothing with it. */
  async opensTheTrial(marks, isOpened) {
    const tab = this.wishing;
    await this.clicks(tab, tab.getByRole("link", { name: "Try it", exact: true }));
    this.film?.marks("Try it");
    await (this.hasTheWidget ? this.piece("trying") : tab.getByRole("heading", { name: "You are trying a new version" })).waitFor();
    if (isOpened) {
      await this.inside(tab);
      await isOpened();
    }
    this.tried = await this.sees(tab, marks);
    await this.film?.stands("the new page stands");
    await this.picture(tab, "tries");
    this.address = tab.frames().find((frame) => frame.parentFrame()).url();
  }

  async tries(marks, rows) {
    await this.opensTheTrial(marks);
    assert.ok(this.tried.length, `nothing of ${marks} is in the trial`);
    ok(`${this.name}: the trial shows ${this.tried.join(", ")}`);
    this.hasTheRows(rows, "during the trial");
  }

  async decides(link, button, heading) {
    const tab = this.wishing;
    await this.clicks(tab, tab.getByRole("link", { name: link }));
    await this.clicks(tab, tab.getByRole("button", { name: button, exact: true }));
    this.film?.marks(button);
    await tab.getByRole("heading", { level: 1, name: heading }).waitFor();
    ok(`${this.name} pressed "${button}", and the page says "${heading}"`);
    await this.picture(tab, "decided");
    if (this.film && !UPDATE) await this.endsTheFilm();
  }

  /** The button counts only after it was in sight for half a second, and Playwright waits for that. */
  async keepsItInTheWidget() {
    const tab = this.wishing;
    await this.clicks(tab, this.piece("trying").getByRole("button", { name: "Keep it", exact: true }));
    this.film?.marks("Keep it");
    await tab.waitForURL(app);
    await this.piece("kept", "mine").waitFor();
    ok(`${this.name} pressed "Keep it", and their own app opened`);
    await this.picture(tab, "decided");
  }

  async endsTheFilm() {
    console.log(`            the wish of ${this.name} is on film: ${await this.film.ends()} pictures`);
    this.film = undefined;
  }

  /** In the tab of the film, after the yes: their own app, with the new page in it. */
  async showsTheirApp(marks) {
    if (!this.hasTheWidget) await goes(this.wishing, app);
    assert.deepEqual(await this.sees(this.wishing, marks), this.tried);
    await this.film.stands("the own app stands");
  }

  /** Our page to make a wish shows everybody of a role an example, and that can be the very sentence of the wish. */
  async remembersOurPages() {
    this.saw = {};
    const tab = await this.tab();
    for (const address of OF_US) {
      await goes(tab, address);
      this.saw[address] = await tab.locator("body").innerText();
    }
    await tab.close();
  }

  /** With the address of somebody else's app, and on every page of ours that could tell of it. */
  async getsNothingOf(other, marks) {
    const tab = await this.tab();
    const secrets = [WORDS, ...marks];
    for (const address of [other.address, ...OF_US]) {
      await goes(tab, address);
      const text = await tab.locator("body").innerText();
      // No app is ever shown in a tab of its own. Whoever opens one there comes to their own.
      if (address === other.address) assert.equal(tab.url(), app);
      const times = (where, secret) => where.split(secret).length - 1;
      // As often as before the wish, and no more.
      for (const secret of secrets) mayNotHave(times(text, secret) > times(this.saw?.[address] ?? "", secret), `${this.name} finds "${secret}" on ${address}`);
    }
    await tab.close();
  }
}

/** On the normal app. What she writes is new each time, so it can't come from the wish or from its test. */
class Teacher extends Person {
  written = 0;

  /** Two tasks for class 7a, and a message to this child, who hands in the second task. A form is not sent twice. */
  async writesFor(child) {
    const now = `${++this.written}, ${new Date().toISOString().slice(11, 19)}`;
    const [open, done, message] = ["Look at the sky", "Draw a cloud", "Bring a warm coat"].map((text) => `${text}, no. ${now}`);
    const tab = await this.tab();
    await goes(tab, app);
    const frame = await this.inside(tab);
    for (const task of [open, done]) await this.sets(frame, "class-7a", task, await tonight());
    // Otherwise it would prove nothing that a wish doesn't show it.
    await frame.getByText(OLD_TASK, { exact: true }).waitFor();
    assert.ok(await this.follows(frame, "Messages"), "the teacher has no link to the messages");
    await frame.getByLabel("Recipient", { exact: true }).selectOption(child.name);
    await frame.getByLabel("Pupil", { exact: true }).selectOption(child.name);
    await frame.getByLabel("Message", { exact: true }).fill(message);
    await frame.getByRole("button", { name: "Send message" }).click();
    await isSaved(frame, message);
    await tab.close();
    await handsIn(child, done);
    // Both have the same deadline, so only the work that is handed in tells them apart.
    if (HANDED_IN === "never") return { there: [open], never: [OLD_TASK, done], perhaps: [message] };
    return { there: [open], never: [OLD_TASK], perhaps: [done, message] };
  }

  async sets(frame, itsClass, task, deadline) {
    assert.ok(await this.follows(frame, "New assignment"), "the teacher has no link to a new task");
    await frame.getByLabel("Class", { exact: true }).selectOption(itsClass);
    await frame.getByLabel("Title", { exact: true }).fill(task);
    await frame.getByLabel("Instructions", { exact: true }).fill("Write down what you see.");
    // Release 2 calls it "Due date and time".
    await frame.getByLabel(/^(Deadline|Due date and time)$/).fill(deadline);
    await frame.getByRole("button", { name: "Set assignment" }).click();
    await frame.getByText(task, { exact: true }).waitFor();
  }

  /**
   * For her own wish: two tasks for class 7b, and one of its two pupils hands in both. It ends when both deadlines are over, because before
   * that nobody can have missed them. What has to be on her page then stays the same until the end.
   */
  async setsWhatIsMissed(pupil) {
    const tab = await this.tab();
    await goes(tab, app);
    const frame = await this.inside(tab);
    // The field has no seconds. So it is a little more than 2 and 3 minutes, or a little less.
    const [first, last] = [2.5, 3.5].map((minutes) => Math.floor(Date.now() / 60_000 + minutes) * 60_000);
    const tasks = ["Listen to the wind", "Name a star"].map((text) => `${text}, no. ${new Date().toISOString().slice(11, 19)}`);
    for (const [task, over] of [[tasks[0], first], [tasks[1], last]]) await this.sets(frame, "class-7b", task, new Date(over).toISOString().slice(0, 16));
    await tab.close();
    for (const task of tasks) await handsIn(pupil, task);
    assert.ok(Date.now() < first, `${pupil.name} handed in too late, so this run would show nothing`);
    console.log(`            ${this.name} set 2 tasks, and ${pupil.name} handed in both. We wait until their deadlines are over`);
    await pause(last + 2_000 - Date.now());
    this.missed = { there: [...MISSED_BEFORE, MISSES_NAME], never: [HANDS_IN_NAME] };
  }
}

async function opensTheProject(who, frame) {
  for (const link of ["Projects", PROJECT]) assert.ok(await who.follows(frame, link), `${who.name} has no link to "${link}"`);
}

/** On the normal app of the second app. The tasks are new each time, so they can't come from the wish or from its test. */
class Colleague extends Person {
  written = 0;
  waited = [];

  /** Two tasks, of which this person waits for one. What anybody waited for before may not be on the page of somebody else. */
  async writesFor(who) {
    const now = `${++this.written}, ${new Date().toISOString().slice(11, 19)}`;
    const [waited, other] = ["Count the life belts", "Paint the bollards"].map((text) => `${text}, no. ${now}`);
    const tab = await this.tab();
    await goes(tab, app);
    const frame = await this.inside(tab);
    for (const task of [waited, other]) {
      await opensTheProject(this, frame);
      assert.ok(await this.follows(frame, "New task"), `${this.name} has no link to a new task`);
      await frame.getByLabel("Title", { exact: true }).fill(task);
      await frame.getByLabel("Due", { exact: true }).fill((await tonight()).slice(0, 10));
      await frame.getByRole("button", { name: "Add task", exact: true }).click();
      await frame.getByRole("link", { name: task, exact: true }).waitFor();
    }
    await tab.close();
    const ofOthers = this.waited.filter((one) => one.who !== who).map((one) => one.task);
    this.waited.push({ who, task: waited });
    who.waitsFor = waited;
    return { there: [waited], never: [other, ...ofOthers] };
  }
}

/** A form that was refused still has the text in its field, so that doesn't count. */
const isSaved = (frame, text) => frame.getByText(text, { exact: true }).and(frame.locator(":not(textarea)")).waitFor();

/** On the normal app, in a new tab. */
async function handsIn(child, task) {
  const work = `This is for "${task}"`;
  const tab = await child.tab();
  await goes(tab, app);
  const frame = await child.inside(tab);
  assert.ok(await child.follows(frame, "Assignments"), `${child.name} has no link to the tasks`);
  assert.ok(await child.follows(frame, task), `${child.name} has no link to "${task}"`);
  await frame.getByLabel("Work", { exact: true }).fill(work);
  await frame.getByRole("button", { name: "Hand in", exact: true }).click();
  await isSaved(frame, work);
  await tab.close();
}

/** Today at 23:59 UTC, as the field for it wants it. Whatever somebody calls "this week", today is in it. */
async function tonight() {
  const end = () => new Date().setUTCHours(23, 59, 0, 0);
  // Close to midnight it would be over before anybody looks.
  if (end() - Date.now() < 5 * 60_000) await pause(end() + 61_000 - Date.now());
  return new Date(end()).toISOString().slice(0, 16);
}

async function strangersGetNothing(other, marks) {
  await stays.getsNothingOf(other, marks);
  const nobody = new Person("nobody");
  nobody.context = await browser.newContext();
  await nobody.getsNothingOf(other, marks);
  await nobody.context.close();
  ok(`${stays.name} and somebody who is not signed in get nothing of ${other.name}'s wish, also with its address`);
}

const wishesHerself = YES === TEACHER;
const yes = YES.startsWith("teacher-") ? new Teacher(YES) : new Person(YES);
const stays = new Person(STAYS);
const no = NO && new Person(NO);
/** With SHARED: the other parent, and the owner. */
const [joins, owner] = SHARED ? [new Person("parent-2"), new Person("teacher-2")] : [];
const teacher = wishesHerself ? yes : TEACHER && !ROWS ? new Teacher(TEACHER) : undefined;
const pupil = wishesHerself ? new Person(HANDS_IN) : undefined;
const colleague = COLLEAGUE && new Colleague(COLLEAGUE);
/** Of each parent, in class 7a, whose teacher is teacher-1 (contracts/seed.json). */
const CHILD = !teacher || wishesHerself ? undefined : { [YES]: new Person("pupil-1"), [NO ?? joins?.name]: stays };
/** What has to stand on the page of this person's wish now, and what never may. */
const rowsFor = (who) => yes.missed ?? colleague?.writesFor(who) ?? teacher?.writesFor(CHILD[who.name]) ?? JSON.parse(ROWS);

/**
 * Again and again, until the page of the wish says that it is ready. A look that ends later doesn't count.
 * The router keeps 32 views for each person, also of tabs that are closed, and the oldest is the tab that has to stay open.
 * So a new tab comes after 0, 3, 9, 21 ... seconds: ten in the longest time that a wish may take.
 * `isOver` hears at once that the page says how the wish ended, also if the look that is under way then finds something wrong.
 */
async function looksWhileItIsBuilt(who, orElse, isOver) {
  let [isReady, all, before, tabs, next] = [false, 0, 0, 0, 0];
  const begun = Date.now();
  const looking = async () => {
    while (!isReady || all < LOOKS) {
      if (!isReady && Date.now() - begun >= next) {
        await stays.looksInANewTab([]);
        tabs++;
        next = 2 * next + 3_000;
      }
      await stays.looksAgain([]);
      all++;
      if (!isReady) before++;
      await pause(isReady ? 0 : 2_000);
    }
  };
  const waiting = async () => {
    who.told = await who.waitsForTheWish(READY, orElse);
    isReady = true;
    await isOver?.();
  };
  await Promise.all([waiting(), looking()]);
  assert.ok(before, `${stays.name} never looked while the wish was built`);
  ok(`while it is built: ${stays.name} has the normal app, ${before} times in the tab that is still open, and in ${tabs} new ones`);
}

/** Up to the trial. The answer is what only the wish has. */
async function asksFor(who) {
  const others = [stays, no].filter((one) => one && one !== who);
  await who.sendsTheWish();
  await looksWhileItIsBuilt(who);
  const marks = JSON.parse(await moment(`ready ${who.name}`));
  for (const one of others) await one.hasTheNormalApp(marks, "when it is ready");
  await who.tries(marks, await rowsFor(who));
  await who.hasTheNormalApp(marks, "during the trial");
  for (const one of others) await one.hasTheNormalApp(marks, "during the trial");
  await strangersGetNothing(who, marks);
  await moment(`tried ${who.name}`);
  return marks;
}

/** Our bar shows at most 60 characters of a wish. */
const LABEL = `Your version: ${WORDS.length > 60 ? `${WORDS.slice(0, 60).trimEnd()}…` : WORDS}`;
async function hasItsOwn(marks, when, what) {
  const rows = await rowsFor(yes);
  const { label, seen } = await yes.opensTheApp(marks, what);
  assert.equal(label, LABEL);
  assert.deepEqual(seen, yes.tried);
  ok(`${when}: ${yes.name} has their version, with all that was in the trial, and our bar says so`);
  yes.hasTheRows(rows, when);
}

async function goldenPath() {
  await Promise.all(everybody.map((one) => one.comes()));
  if (WISH) return oneOfTheTen({ number: Number(WISH), yes, stays, app, folder, label: LABEL, OURS, NOT_BUILT, goes, loads, moment, ok, mayNotHave, tonight, looksWhileItIsBuilt, strangersGetNothing });
  for (const one of everybody.filter((one) => [yes, stays, no].includes(one))) await one.hasTheNormalApp([], "before");
  await moment("before");
  if (wishesHerself) await yes.setsWhatIsMissed(pupil);

  const marks = await asksFor(yes);
  if (yes.hasTheWidget) await yes.keepsItInTheWidget();
  else await yes.decides("Yes, keep it", "Keep it", "This is your app now");
  if (yes.film) await yes.showsTheirApp(marks);
  await hasItsOwn(marks, "after the yes", "own");
  for (const one of [stays, no]) await one?.hasTheNormalApp(marks, "after the yes");
  await moment(`yes ${yes.name}`);
  if (SHARED) {
    yes.words = WORDS;
    await othersUseItToo({ author: yes, joins, owner, teacher, pupil: stays, marks, app, label: LABEL, labelled, goes, moment, ok, rowsFor });
  }

  const second = no ? await saysNo(marks) : [];
  if (STOPPED) await isStopped(stays, [...marks, ...second]);
  if (UPDATE) await throughAnUpdate([...new Set([...marks, ...second])]);
}

/** The second wish, with the same words. The answer is what only this one has. */
async function saysNo(marks) {
  const second = await asksFor(no);
  await no.decides("No, remove it", "Remove it", "This trial is over");
  await no.hasTheNormalApp(second, "after the no");
  const again = await no.tab();
  assert.equal((await goes(again, labelled("try"))).status(), 404);
  ok(`${no.name}: there is no trial any more`);
  await hasItsOwn(marks, "after somebody else's no");
  await stays.hasTheNormalApp([...marks, ...second], "in the end");
  await moment(`no ${no.name}`);
  return second;
}

/** The first three checks of four (README.md beside this). The fourth is what no page can show: that nobody asked for a test and none ran. */
async function isStopped(who, marks) {
  await who.hasTheNormalApp(marks, "before the wish that has to be stopped");
  await who.sendsTheWish(STOPPED);
  const told = await who.waitsForTheWish(NOT_BUILT);
  const why = await moment(`stopped ${who.name}`);
  assert.ok(Object.hasOwn(WHY, why), `our AI has not stopped "${STOPPED}": the ledger's reason is "${why}"`);
  for (const said of [WHY[why], JUDGED]) assert.ok(told.includes(said), `"${said}" is not on the page: ${told}`);
  assert.equal(await who.wishing.locator('form[action="/wish"] textarea').inputValue(), STOPPED);
  ok(`${who.name}: "${STOPPED}" was stopped as "${why}", and the page says why, that an AI judged it, and has their words again`);
  await who.hasTheNormalApp(marks, "after the wish that was stopped");
}

async function throughAnUpdate(marks) {
  await hasItsOwn(marks, "before the update", "before-the-update");
  yes.film?.marks("the update starts");
  await moment("update");
  const { there, never } = await rowsFor(yes);
  const saw = [];
  // The filmed one is first: our bar says it once.
  for (const one of new Set([yes, no, stays, teacher])) if (one) saw.push(await one.tells(marks, there, never.slice(-1)));
  await moment(`saw ${JSON.stringify(saw)}`);
}

try {
  await goldenPath();
} catch (error) {
  for (const one of everybody) await one.tellsWhatStands();
  throw error;
}
await browser.close();
console.log(`            "${STARTING}" was in a frame ${starting} times`);
console.log(`${checks} checks in ${kind}, ${wrong} failed`);
process.exit(wrong ? 1 : 0);
