// The people of golden path 1, each in a browser of their own, at a running `control`:
//   node people.js http://app.localhost:PORT/ WORDS GREETING FOLDER [chromium|firefox]
// They click what stands on the pages. At each moment it prints "@ NAME" and waits for a line, so that whoever started
// it can look behind the pages meanwhile. The answer to "@ ready PERSON" is a JSON list: words that only the wish puts on
// a page, as the names of its own test say them. GREETING begins the first heading of the app's first page. FOLDER gets a picture of each moment.
import assert from "node:assert/strict";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { BROWSERS } from "../browser/browsers.js";

const [app, WORDS, GREETING, folder, kind = "chromium"] = process.argv.slice(2);
/** So often at least somebody looks at their app for each wish. */
const LOOKS = Number(process.env.LOOKS ?? 1);
/** Makes a wish and says yes. */
const YES = "parent-1";
/** Never makes one. */
const STAYS = "pupil-3";
/** Makes the same wish and says no. */
const NO = "parent-2";
const LONGEST_WISH = 25 * 60_000;
const NORMAL = "The normal app";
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
  "This page could not be shown",
  "This page is out of date",
  "One moment, we are updating",
  "This is taking longer than usual",
];
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

const answers = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
async function moment(name) {
  console.log(`@ ${name}`);
  const { value, done } = await answers.next();
  assert.ok(!done, "nobody answers any more");
  return value;
}
let checks = 0;
let starting = 0;
let wrong = 0;
const ok = (text) => (checks++, console.log(`    ok  ${text}`));

const browser = await BROWSERS[kind]();
const labelled = (label, path = "/") => new URL(path, app.replace("//app.", `//${label}.`)).href;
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
    this.context = await browser.newContext({ viewport: { width: 1280, height: 800 } });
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
      const first = frame.getByRole("heading").first();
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

  /** Our label above the app, and which of these words are on its first page or behind a link with that name. */
  async sees(tab, marks) {
    const seen = new Set();
    const look = async (frame) => {
      for (const mark of marks) if (await frame.getByText(mark, { exact: true }).count()) seen.add(mark);
    };
    let frame = await this.inside(tab);
    await look(frame);
    for (const mark of marks) {
      const link = frame.getByRole("link", { name: mark, exact: true }).first();
      if (!(await link.count())) continue;
      const address = new URL(await link.getAttribute("href"), frame.url()).href;
      await loads(
        () => Promise.all([frame.waitForNavigation(), link.click()]),
        () => frame.goto(address),
      );
      await this.hasTheApp(frame, (heading) => !OURS.includes(heading));
      await look(frame);
    }
    return [...seen].sort();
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
    assert.deepEqual(await this.opensTheApp(marks), { label: NORMAL, seen: [] });
  }

  /** In the tab that was open all the time. */
  async looksAgain(marks) {
    await this.again(await this.inside(this.open));
    assert.deepEqual(await this.sees(this.open, marks), []);
  }

  async sendsTheWish() {
    this.wishing = await this.tab();
    const tab = this.wishing;
    await goes(tab, app);
    // Our bar calls it that for whoever has no wish yet.
    await tab.getByRole("link", { name: "Make a wish", exact: true }).click();
    await tab.locator('form[action="/wish"] textarea').fill(WORDS);
    await tab.getByRole("button", { name: "Send my wish" }).click();
    await tab.locator("h1", { hasNotText: "Make a wish" }).waitFor();
  }

  /** To "Your wish is ready to try", without a click in between. */
  async waitsForTheWish() {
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
      }
      const isStuck = heading === WAITS && (waits >= MOST_WAITS || Date.now() - since > LONGEST_WAIT);
      assert.ok(!isStuck, `the wish waits for the ${waits}. time and doesn't go on: ${headings}`);
      await pause(500);
    } while (!heading || NOT_YET.includes(heading));
    assert.equal(heading, "Your wish is ready to try", await tab.locator("main").innerText());
    ok(`${this.name}: the wish is ready to try`);
    await this.picture(tab, "ready");
  }

  async tries(marks) {
    const tab = this.wishing;
    await tab.getByRole("link", { name: "Try it", exact: true }).click();
    await tab.getByRole("heading", { name: "You are trying a new version" }).waitFor();
    this.tried = await this.sees(tab, marks);
    await this.picture(tab, "tries");
    assert.ok(this.tried.length, `nothing of ${marks} is in the trial`);
    ok(`${this.name}: the trial shows ${this.tried.join(", ")}`);
    this.address = tab.frames().find((frame) => frame.parentFrame()).url();
  }

  async decides(link, button, heading) {
    const tab = this.wishing;
    await tab.getByRole("link", { name: link }).click();
    await tab.getByRole("button", { name: button, exact: true }).click();
    await tab.getByRole("heading", { level: 1, name: heading }).waitFor();
    ok(`${this.name} pressed "${button}", and the page says "${heading}"`);
    await this.picture(tab, "decided");
  }

  /** With the address of somebody else's app, and on every page of ours that could tell of it. */
  async getsNothingOf(other, marks) {
    const tab = await this.tab();
    const secrets = [WORDS, ...marks];
    for (const address of [other.address, labelled("manage"), labelled("manage", "/trial/yes"), labelled("try")]) {
      await goes(tab, address);
      const text = await tab.locator("body").innerText();
      // No app is ever shown in a tab of its own. Whoever opens one there comes to their own.
      if (address === other.address) assert.equal(tab.url(), app);
      for (const secret of secrets) assert.ok(!text.includes(secret), `${secret} is on ${address}`);
    }
    await tab.close();
  }
}

async function strangersGetNothing(other, marks) {
  await stays.getsNothingOf(other, marks);
  const nobody = new Person("nobody");
  nobody.context = await browser.newContext();
  await nobody.getsNothingOf(other, marks);
  await nobody.context.close();
  ok(`${stays.name} and somebody who is not signed in get nothing of ${other.name}'s wish, also with its address`);
}

const [yes, stays, no] = [YES, STAYS, NO].map((name) => new Person(name));

/**
 * Again and again, until the page of the wish says that it is ready. A look that ends later doesn't count.
 * The router keeps 32 views for each person, also of tabs that are closed, and the oldest is the tab that has to stay open.
 * So a new tab comes after 0, 3, 9, 21 ... seconds: ten in the longest time that a wish may take.
 */
async function looksWhileItIsBuilt(who) {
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
  await Promise.all([who.waitsForTheWish().then(() => (isReady = true)), looking()]);
  assert.ok(before, `${stays.name} never looked while the wish was built`);
  ok(`while it is built: ${stays.name} has the normal app, ${before} times in the tab that is still open, and in ${tabs} new ones`);
}

/** Up to the trial. The answer is what only the wish has. */
async function asksFor(who) {
  const others = [stays, ...(who === no ? [] : [no])];
  await who.sendsTheWish();
  await looksWhileItIsBuilt(who);
  const marks = JSON.parse(await moment(`ready ${who.name}`));
  for (const one of others) await one.hasTheNormalApp(marks, "when it is ready");
  await who.tries(marks);
  await who.hasTheNormalApp(marks, "during the trial");
  for (const one of others) await one.hasTheNormalApp(marks, "during the trial");
  await strangersGetNothing(who, marks);
  await moment(`tried ${who.name}`);
  return marks;
}

/** Our bar shows at most 60 characters of a wish. */
const LABEL = `Your version: ${WORDS.length > 60 ? `${WORDS.slice(0, 60).trimEnd()}…` : WORDS}`;
async function hasItsOwn(marks, when, what) {
  const { label, seen } = await yes.opensTheApp(marks, what);
  assert.equal(label, LABEL);
  assert.deepEqual(seen, yes.tried);
  ok(`${when}: ${yes.name} has their version, with all that was in the trial, and our bar says so`);
}

async function goldenPath() {
  await Promise.all([yes, stays, no].map((one) => one.comes()));
  for (const one of [yes, stays, no]) await one.hasTheNormalApp([], "before");
  await moment("before");

  const marks = await asksFor(yes);
  await yes.decides("Yes, keep it", "Keep it", "This is your app now");
  await hasItsOwn(marks, "after the yes", "own");
  for (const one of [stays, no]) await one.hasTheNormalApp(marks, "after the yes");
  await moment(`yes ${yes.name}`);

  const second = await asksFor(no);
  await no.decides("No, remove it", "Remove it", "This trial is over");
  await no.hasTheNormalApp(second, "after the no");
  const again = await no.tab();
  assert.equal((await goes(again, labelled("try"))).status(), 404);
  ok(`${no.name}: there is no trial any more`);
  await hasItsOwn(marks, "after somebody else's no");
  await stays.hasTheNormalApp([...marks, ...second], "in the end");
  await moment(`no ${no.name}`);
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
