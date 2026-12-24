// The people of golden path 1, each in a browser of their own, at a running `control`:
//   node people.js http://app.localhost:PORT/ WORDS FOLDER [chromium|firefox]
// They click what stands on the pages. At each moment it prints "@ NAME" and waits for a line, so that whoever started
// it can look behind the pages meanwhile. The answer to "@ ready PERSON" is a JSON list: words that only the wish puts on
// a page, as the names of its own test say them. FOLDER gets a picture of each moment.
import assert from "node:assert/strict";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { BROWSERS } from "../browser/browsers.js";

const [app, WORDS, folder, kind = "chromium"] = process.argv.slice(2);
/** Makes a wish and says yes. */
const YES = "pupil-2";
/** Never makes one. */
const STAYS = "pupil-3";
/** Makes the same wish and says no. */
const NO = "pupil-4";
const LONGEST_WISH = 25 * 60_000;
const NORMAL = "The normal app";

const answers = createInterface({ input: process.stdin })[Symbol.asyncIterator]();
async function moment(name) {
  console.log(`@ ${name}`);
  const { value, done } = await answers.next();
  assert.ok(!done, "nobody answers any more");
  return value;
}
let checks = 0;
const ok = (text) => (checks++, console.log(`    ok  ${text}`));

const browser = await BROWSERS[kind]();
const labelled = (label, path = "/") => new URL(path, app.replace("//app.", `//${label}.`)).href;
let pictures = 0;

/** Chromium gives up a page when any network of this computer changes, and Docker changes them often. */
async function goes(tab, address) {
  for (let left = 5; ; left--) {
    try {
      return await tab.goto(address);
    } catch (error) {
      if (!left || !error.message.includes("ERR_NETWORK_CHANGED")) throw error;
    }
  }
}

class Person {
  constructor(name) {
    this.name = name;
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
    return tab;
  }

  /** The app in the frame of our page, once it is there. */
  async inside(tab) {
    const frame = await (await tab.locator("iframe").elementHandle()).contentFrame();
    await frame.getByRole("heading").first().waitFor();
    return frame;
  }

  async picture(tab, what) {
    await tab.screenshot({ path: join(folder, `${String(++pictures).padStart(2, "0")}-${this.name}-${what}.png`) });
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
      await Promise.all([frame.waitForNavigation(), link.click()]);
      await frame.getByRole("heading").first().waitFor();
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
    assert.deepEqual(await this.opensTheApp(marks), { label: NORMAL, seen: [] });
    const frame = await this.inside(this.open);
    await Promise.all([frame.waitForNavigation(), frame.evaluate(() => location.reload())]);
    assert.deepEqual(await this.sees(this.open, marks), []);
    ok(`${when}: ${this.name} has the normal app, in a new tab and in the one that is still open`);
  }

  /** From the app to "Your wish is ready to try", without a click in between. */
  async wishes() {
    this.wishing = await this.tab();
    const tab = this.wishing;
    await goes(tab, app);
    await tab.getByRole("link", { name: "My wishes" }).click();
    await tab.locator('form[action="/wish"] textarea').fill(WORDS);
    const [begun, headings] = [Date.now(), []];
    await tab.getByRole("button", { name: "Send my wish" }).click();
    let heading;
    do {
      assert.ok(Date.now() - begun < LONGEST_WISH, `it takes too long: ${headings}`);
      // In the middle of a reload there is none.
      heading = await tab.locator("h1").innerText({ timeout: 5_000 }).catch(() => heading);
      if (heading !== headings.at(-1)) {
        headings.push(heading);
        console.log(`${String(Date.now() - begun).padStart(7)} ms  ${this.name}: ${heading}`);
      }
      await new Promise((done) => setTimeout(done, 500));
    } while (["Make a wish", "Your wish is in line", "We are working on your wish"].includes(heading));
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

const [yes, stays, no] = await Promise.all([YES, STAYS, NO].map((name) => new Person(name).comes()));
for (const one of [yes, stays, no]) await one.hasTheNormalApp([], "before");
await moment("before");

/** Up to the trial. The answer is what only the wish has. */
async function asksFor(who) {
  const others = [stays, ...(who === no ? [] : [no])];
  await Promise.all([who.wishes(), others[0].hasTheNormalApp([], "while it is built")]);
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

await browser.close();
console.log(`${checks} checks in ${kind}, 0 failed`);
process.exit(0);
