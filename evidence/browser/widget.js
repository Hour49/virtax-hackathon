// The wish widget (spec 12) in real browsers: `npm run widget`, or `node widget.js firefox` for one of them. The whole program is real, with fakes for virtax, the
// databases and the AI (`golden-1-live rehearse`). No Rust test can see what our script does with the answers of the server.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { BROWSERS } from "./browsers.js";

// The only wish that the fake AI can build.
const WISH = "Let me write down the next step that I want to do.";
const WRONG = "Write the date too.";
const [WIDE, PHONES] = [{ width: 1280, height: 800 }, [{ width: 390, height: 844 }, { width: 360, height: 740 }]];
const FINGER = 44;
const NAMES = Object.keys(BROWSERS).filter((name) => !process.argv[2] || name === process.argv[2]);
const TARGET = process.env.CARGO_TARGET_DIR ?? new URL("../../target", import.meta.url).pathname;
// This only ends a run that hangs, and then as a failure.
const GIVE_UP_AFTER = Number(process.env.PATIENCE ?? 240) * 1000;

/** The program, and the address of `app` that it says. `tasks`: its app has names that we know, so somebody can point at them. */
async function starts(home) {
  const child = spawn(`${TARGET}/debug/examples/golden-1-live`, ["rehearse", "127.0.0.1:0", ...home], { stdio: ["pipe", "pipe", "ignore"] });
  const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  const { value: app, done } = await lines.next();
  assert.ok(!done, "the program ended before it said its address");
  return { app, end: () => child.stdin.end() };
}

/** Somebody in a browser of their own. Whatever our policy stops in our own page is a mistake, and says so in `wrong`. */
async function signsIn(browser, app, person, options = {}) {
  const context = await browser.newContext({ viewport: WIDE, ...options });
  const tab = await context.newPage();
  tab.setDefaultTimeout(8_000);
  const wrong = [];
  const fine = (text) => text.includes("/favicon.ico") || /^Blocked script execution in 'http:\/\/\w{32}\.localhost:/.test(text);
  tab.on("console", (line) => line.type() === "error" && !fine(line.text()) && wrong.push(line.text()));
  tab.on("pageerror", (error) => wrong.push(error.message));
  await tab.goto(app);
  await tab.locator(`form[action="/sign-in"] [value="${person}"]`).click();
  await tab.frameLocator("iframe").locator("h1").waitFor();
  return { context, tab, wrong };
}

const button = (tab) => tab.locator(".wish-button");
const piece = (tab, state) => tab.locator(`section.wish[data-state="${state}"]`);
const says = (tab, words) => button(tab).filter({ hasText: words }).waitFor();
const inTheApp = (tab) => tab.frameLocator("iframe").first();
/** The copy in which the names are links. It is the only frame that may send nothing. */
const copy = (tab) => tab.frameLocator('iframe[sandbox="allow-same-origin"]');
const LINE = 'At "Deadline" on the page "Assignments"';
const SECRET = "0700 000 000";

/** All of it is in the window, large enough for a finger, and nothing makes the page wider. */
async function fits(tab, state) {
  const { width, height } = tab.viewportSize();
  const at = `${state} at ${width}`;
  const box = await piece(tab, state).boundingBox();
  assert.ok(box.x >= 0 && box.x + box.width <= width && box.y >= 0 && box.y + box.height <= height, `${at}: outside of the window`);
  assert.ok(width > 700 || box.height <= height * 0.72, `${at}: the sheet is ${box.height} px high`);
  const small = await piece(tab, state).locator("button:visible, a:visible, summary:visible").evaluateAll((all, least) =>
    all.filter((one) => one.getBoundingClientRect().height < least).map((one) => one.textContent.trim()), FINGER);
  assert.deepEqual(small, [], `${at}: too small for a finger`);
  assert.ok((await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth)) <= 0, `${at}: the page is too wide`);
}

/** `picture`: what the pictures are called. */
async function everySize(tab, picture, name, state = picture) {
  for (const size of [...PHONES, WIDE]) {
    await tab.setViewportSize(size);
    await fits(tab, state);
    await tab.screenshot({ path: new URL(`scratch/widget-${picture}-${size.width}-${name}.png`, import.meta.url).pathname });
  }
}

/** A page on `manage`: nothing makes it wider than the window. */
async function everyPage(tab, page, name) {
  for (const size of [...PHONES, WIDE]) {
    await tab.setViewportSize(size);
    assert.ok((await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth)) <= 0, `${page} at ${size.width}: the page is too wide`);
    await tab.screenshot({ path: new URL(`scratch/${page}-${size.width}-${name}.png`, import.meta.url).pathname, fullPage: true });
  }
}

/** Sends the wish and waits, with the panel closed, until the button says that it is ready. */
async function asks(tab) {
  await button(tab).click();
  // After a wish that is over, the same field stands below what became of it.
  await tab.locator("section.wish textarea").fill(WISH);
  await tab.locator("section.wish").getByRole("button", { name: "Send", exact: true }).click();
  await tab.locator('section.wish:is([data-state="line"],[data-state="working"])').waitFor();
  await tab.keyboard.press("Escape");
  await says(tab, "Building");
  await button(tab).filter({ hasText: "Ready: try it" }).waitFor({ timeout: 90_000 });
}

/** And goes to the page on which they try it. */
async function asksAndTries(tab) {
  await asks(tab);
  await button(tab).click();
  await piece(tab, "ready").getByRole("link", { name: "Try it" }).click();
  await piece(tab, "trying").waitFor();
}

/** The page is loaded once more after this, or another one in its place. */
async function opensAnew(tab, act) {
  const opened = tab.waitForEvent("framenavigated", (frame) => frame === tab.mainFrame());
  await act();
  await opened;
}

/** Something that waits until we say so. */
function gate() {
  let open;
  const opened = new Promise((done) => (open = done));
  return { open, opened };
}

/** The browser says that a form was refused. That is so in these stories. */
const isRefused = (text, status = 409) => text.includes(String(status));

const STORIES = {
  async "ask, try and keep, and nobody else has it"(browser, app, name) {
    const [ben, zoe] = [await signsIn(browser, app, "pupil-2"), await signsIn(browser, app, "pupil-3")];
    const { tab } = ben;
    await says(tab, "Make a wish");
    const links = tab.getByRole("link", { name: "Make a wish" }).or(tab.getByRole("link", { name: "My wishes" }));
    assert.equal(await links.filter({ visible: true }).count(), 0, "the old link stands beside the widget");
    // With the keyboard: the panel takes the focus, and Escape gives it back to the button.
    await button(tab).focus();
    await tab.keyboard.press("Enter");
    await piece(tab, "write").waitFor();
    assert.ok(await piece(tab, "write").evaluate((one) => one.contains(document.activeElement)), "the focus is not in the panel");
    assert.equal(await tab.getByRole("dialog", { name: "What should be different?" }).count(), 1);
    await everySize(tab, "write", name);
    await tab.keyboard.press("Escape");
    await piece(tab, "write").waitFor({ state: "hidden" });
    assert.ok(await button(tab).evaluate((one) => one === document.activeElement), "the focus is not back on the button");

    await asks(tab);
    // A screen reader hears it, although the panel is closed.
    await tab.getByRole("status").filter({ hasText: "Ready: try it" }).first().waitFor({ state: "attached" });
    await button(tab).click();
    await everySize(tab, "ready", name);
    const tries = piece(tab, "ready").getByRole("link", { name: "Try it" });
    const at = await tries.boundingBox();
    await tries.click();
    await piece(tab, "trying").waitFor();
    assert.equal(new URL(tab.url()).hostname, "try.localhost");
    await inTheApp(tab).getByRole("link", { name: "Steps" }).waitFor();
    assert.equal(await tab.getByRole("heading", { name: "You are trying a new version" }).filter({ visible: true }).count(), 0, "the yellow bar is still there");
    // Whoever clicks twice on "Try it" has not said yes.
    const keep = piece(tab, "trying").getByRole("button", { name: "Keep it" });
    const yes = await keep.boundingBox();
    const apart = at.x + at.width <= yes.x || yes.x + yes.width <= at.x || at.y + at.height <= yes.y || yes.y + yes.height <= at.y;
    assert.ok(apart, `"Keep it" is where "Try it" was`);
    const warns = await piece(tab, "trying").getByText("from then on it can save and send in your name").boundingBox();
    assert.ok(warns.y + warns.height <= yes.y, "what a yes changes doesn't stand above the button");
    await everySize(tab, "trying", name);

    await keep.click();
    await tab.waitForURL(app);
    await piece(tab, "kept").or(piece(tab, "mine")).first().waitFor();
    await inTheApp(tab).getByRole("link", { name: "Steps" }).waitFor();
    await zoe.tab.goto(app);
    await inTheApp(zoe.tab).locator("h1").waitFor();
    assert.equal(await inTheApp(zoe.tab).getByRole("link", { name: "Steps" }).count(), 0, "somebody else has the wish");
    assert.deepEqual([ben.wrong, zoe.wrong], [[], []]);
    await Promise.all([ben.context.close(), zoe.context.close()]);
  },

  async "no, because: it is built again from their words"(browser, app, name) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-1");
    await asks(tab);
    await button(tab).click();
    await piece(tab, "ready").getByRole("link", { name: "Try it" }).click();
    await piece(tab, "trying").getByRole("link", { name: "No", exact: true }).click();
    await piece(tab, "why").waitFor();
    assert.equal(new URL(tab.url()).hostname, "try.localhost", "the link left the page");
    await everySize(tab, "why", name);
    await piece(tab, "why").locator("textarea").fill(WRONG);
    await piece(tab, "why").getByRole("button", { name: "Send, and build it again" }).click();
    await tab.waitForURL(app);
    await button(tab).filter({ hasText: "Ready: try it" }).waitFor({ timeout: 90_000 });
    await button(tab).click();
    const text = await piece(tab, "ready").textContent();
    assert.ok(text.includes(WISH) && text.includes(`Not like this: ${WRONG}`), text);
    assert.deepEqual(wrong, []);
    await context.close();
  },

  async "nothing that is typed is lost, and nothing comes from a frame"(browser, app) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-4");
    await button(tab).click();
    const field = piece(tab, "write").locator("textarea");
    await field.fill(WISH);
    // The app in the frame has no script. A page that had one could say anything to ours, and nobody listens.
    const before = await tab.locator("body").innerHTML();
    await tab.evaluate(() => {
      for (const said of ["Keep it", { state: "kept" }, [1, 1, 0]]) window.postMessage(said, "*");
      return new Promise((done) => setTimeout(done));
    });
    assert.equal(await tab.locator("body").innerHTML(), before, "a message changed our page");
    // The answer gets lost on its way. The text stays, and sent once more it counts once.
    await tab.route("**/wish", (route) => (route.request().method() === "POST" ? route.abort() : route.continue()));
    await piece(tab, "write").getByRole("button", { name: "Send", exact: true }).click();
    await tab.getByText("We don't know if it arrived").waitFor();
    assert.equal(await field.inputValue(), WISH);
    await tab.unroute("**/wish");
    await piece(tab, "write").getByRole("button", { name: "Send", exact: true }).click();
    await tab.locator('section.wish:is([data-state="line"],[data-state="working"])').waitFor();
    assert.ok(wrong.every((text) => /Failed to load resource|NetworkError|ERR_FAILED/.test(text)), wrong.join("\n"));
    await context.close();
  },

  async "an old page keeps nothing, and opens itself anew"(browser, app) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-2");
    await asksAndTries(tab);
    const [looked, other] = [await context.newPage(), await context.newPage()];
    for (const one of [looked, other]) {
      await one.goto(tab.url());
      await piece(one, "trying").waitFor();
    }
    // They remove it in another tab, ask again, and try the new one.
    await piece(other, "trying").getByRole("link", { name: "No", exact: true }).click();
    await piece(other, "why").getByRole("button", { name: "Just remove it" }).click();
    await other.waitForURL((url) => url.hostname === "app.localhost");
    await asks(other);

    await opensAnew(tab, () => piece(tab, "trying").getByRole("button", { name: "Keep it" }).click());
    // A look finds it out, too.
    await opensAnew(looked, () => piece(looked, "trying").getByRole("link", { name: "No", exact: true }).click());
    for (const one of [tab, looked]) {
      await piece(one, "trying").waitFor();
      assert.equal(new URL(one.url()).hostname, "try.localhost");
      await inTheApp(one).getByRole("link", { name: "Steps" }).waitFor();
    }
    await other.goto(app);
    await inTheApp(other).locator("h1").waitFor();
    assert.equal(await inTheApp(other).getByRole("link", { name: "Steps" }).count(), 0, "the press on the old page kept something");
    await piece(tab, "trying").getByRole("button", { name: "Keep it" }).click();
    await tab.waitForURL(app);
    await inTheApp(tab).getByRole("link", { name: "Steps" }).waitFor();
    assert.deepEqual(wrong.filter((text) => !isRefused(text)), []);
    await context.close();
  },

  // The strip comes by itself, at a place that a version knows. So it could put its own "Next" there, and somebody would press
  // what has just appeared. The clock of the browser stands still here and goes only when we say so.
  async "a yes counts only after half a second in sight"(browser, app) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-2");
    await asks(tab);
    await button(tab).click();
    await context.clock.install();
    await context.clock.pauseAt(Date.now() + 60_000);
    await piece(tab, "ready").getByRole("link", { name: "Try it" }).click();
    await piece(tab, "trying").waitFor();
    const sent = [];
    tab.on("request", (one) => one.method() === "POST" && sent.push(one.url()));
    const keep = piece(tab, "trying").getByRole("button", { name: "Keep it" });
    const points = async () => {
      const { x, y, width, height } = await keep.boundingBox();
      await tab.mouse.click(x + width / 2, y + height / 2);
    };
    const isTooEarly = async (when) => {
      await points();
      await keep.evaluate((one) => one.focus());
      await tab.keyboard.press("Enter");
      await tab.evaluate(() => {});
      assert.deepEqual(sent, [], `${when}: it counted`);
      assert.equal(await piece(tab, "trying").count(), 1, when);
    };
    await isTooEarly("as it appears");
    await context.clock.runFor(450);
    await isTooEarly("after 450 ms");
    // Closed and opened again: it was out of sight.
    await tab.keyboard.press("Escape");
    await context.clock.runFor(1_000);
    await button(tab).click();
    await isTooEarly("as it is opened");
    await context.clock.runFor(450);
    // In another tab for a while.
    await tab.evaluate(() => {
      window.isAway = true;
      Object.defineProperty(document, "hidden", { get: () => window.isAway });
      Object.defineProperty(document, "visibilityState", { get: () => (window.isAway ? "hidden" : "visible") });
      document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
    });
    await context.clock.runFor(1_000);
    await tab.evaluate(() => {
      window.isAway = false;
      document.dispatchEvent(new Event("visibilitychange", { bubbles: true }));
    });
    await isTooEarly("as they come back to the tab");
    await context.clock.runFor(450);
    await isTooEarly("450 ms after they came back");
    await context.clock.runFor(50);
    await points();
    await tab.waitForURL(app);
    assert.equal(sent.length, 1);
    await inTheApp(tab).getByRole("link", { name: "Steps" }).waitFor();
    assert.deepEqual(wrong, []);
    await context.close();
  },

  async "the answer to a look never replaces the one to a form"(browser, app) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-2");
    await asksAndTries(tab);
    await piece(tab, "trying").getByRole("link", { name: "No", exact: true }).click();
    const why = piece(tab, "why");
    // Blanks are no reason, so the form comes back and says so.
    await why.locator("textarea").fill(" ");
    const [form, look] = [gate(), gate()];
    const looks = [];
    await tab.route((url) => url.pathname === "/trial/no", (route) => form.opened.then(() => route.continue()));
    await tab.route((url) => url.pathname === "/wish", (route) => {
      looks.push(route.request());
      return look.opened.then(() => route.continue());
    });
    await why.getByRole("button", { name: "Send, and build it again" }).click();
    // While the form is on its way, a look begins: by a link, and because the tab is seen again.
    await why.getByRole("link", { name: "Try some more" }).evaluate((one) => one.click());
    await tab.evaluate(() => document.dispatchEvent(new Event("visibilitychange", { bubbles: true })));
    form.open();
    await why.locator(".problem").waitFor();
    look.open();
    for (const one of looks) await (await one.response()).finished();
    await tab.evaluate(() => new Promise((done) => setTimeout(() => setTimeout(done))));
    assert.equal(await why.locator(".problem").count(), 1, "an older look took the place of the answer");
    // And the next look counts again.
    await why.getByRole("link", { name: "Try some more" }).click();
    await piece(tab, "trying").waitFor();
    // Chromium writes each refused form to its console, and the blank reason is one, once.
    assert.ok(wrong.length <= 1 && wrong.every((text) => isRefused(text, 400)), wrong.join("\n"));
    await context.close();
  },

  // A browser has one session for all of its tabs.
  async "an open tab sends nothing in the name of the next person"(browser, app, name) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-2");
    await button(tab).click();
    await piece(tab, "write").locator("textarea").fill(WISH);
    const other = await context.newPage();
    await other.goto(app);
    await other.getByRole("button", { name: "Sign out" }).click();
    await other.locator('form[action="/sign-in"] [value="pupil-3"]').click();
    await inTheApp(other).locator("h1").waitFor();

    await piece(tab, "write").getByRole("button", { name: "Send", exact: true }).click();
    await piece(tab, "stale").waitFor();
    assert.equal(await piece(tab, "stale").locator("textarea").inputValue(), WISH, "what they typed is gone");
    assert.equal(await piece(tab, "stale").locator("form").count(), 0, "it can be sent once more");
    await everySize(tab, "stale", name);
    await opensAnew(tab, () => piece(tab, "stale").getByRole("link", { name: "Open again" }).click());
    await says(tab, "Make a wish");
    const isSignedIn = (one) => one.locator("header strong").first().textContent();
    assert.equal(await isSignedIn(tab), await isSignedIn(other));
    assert.deepEqual(wrong.filter((text) => !isRefused(text)), []);
    await context.close();
  },

  // Spec 13. "teacher-2" owns the app in this program. Only the question and the owner's page are not in the panel.
  async "others use it too, each in an app of their own"(browser, app, name) {
    const [ana, ben, owner] = await Promise.all(["pupil-1", "pupil-2", "teacher-2"].map((person) => signsIn(browser, app, person)));
    const manage = app.replace("//app.", "//manage.");
    await asksAndTries(ana.tab);
    await piece(ana.tab, "trying").getByRole("button", { name: "Keep it" }).click();
    await ana.tab.waitForURL(app);
    const panel = async (tab, state) => {
      await tab.goto(app);
      await button(tab).click();
      await piece(tab, state).waitFor();
      return piece(tab, state);
    };
    const mine = await panel(ana.tab, "mine");
    await everySize(ana.tab, "mine", `${name}-others`);
    await mine.getByRole("link", { name: "Let others use it too" }).click();
    await ana.tab.getByText("They will see your name and this sentence").waitFor();
    await everyPage(ana.tab, "share", name);
    await ana.tab.getByRole("button", { name: "Let others use it too" }).click();
    await ana.tab.waitForURL(`${manage}others`);
    await everyPage(ana.tab, "others", name);

    await owner.tab.goto(`${manage}sharing`);
    assert.ok((await owner.tab.locator("pre.code").count()) > 0, "no code above the button");
    await everyPage(owner.tab, "sharing", name);
    await owner.tab.getByRole("button", { name: "Open it" }).click();
    await owner.tab.getByText("It is open to others.").waitFor();

    const write = await panel(ben.tab, "write");
    await write.getByText("made this:").waitFor();
    const [author, sentence] = await write.locator(".apps li bdi").evaluateAll((all) => all.map((one) => one.getBoundingClientRect().left));
    assert.equal(sentence, author, "the sentence doesn't stand below the name");
    await everySize(ben.tab, "write", `${name}-others`);
    await write.getByRole("button", { name: `Try it: ${WISH}` }).click();
    await piece(ben.tab, "ready").getByRole("link", { name: "Try it" }).click();
    await piece(ben.tab, "trying").getByText("It sees what you see here").waitFor();
    await inTheApp(ben.tab).getByRole("link", { name: "Steps" }).waitFor();
    await everySize(ben.tab, "trying", `${name}-others`);
    await piece(ben.tab, "trying").getByRole("link", { name: "No", exact: true }).click();
    await piece(ben.tab, "why").getByRole("button", { name: "Just remove it" }).waitFor();
    await everySize(ben.tab, "why", `${name}-others`);
    await piece(ben.tab, "why").getByRole("link", { name: "Try some more" }).click();
    await piece(ben.tab, "trying").getByRole("button", { name: "Keep it" }).click();
    await ben.tab.waitForURL(app);
    await inTheApp(ben.tab).getByRole("link", { name: "Steps" }).waitFor();
    // As it is drawn, and not as it stands in the markup: nothing may come between the name and what belongs to it.
    for (const width of [1280, 390, 360]) {
      await ben.tab.setViewportSize({ width, height: 800 });
      assert.match((await ben.tab.locator("header .whose").innerText()).replace(/\s+/g, " "), /\S's change: /, `the bar at ${width}`);
      await ben.tab.screenshot({ path: new URL(`scratch/bar-theirs-${width}-${name}.png`, import.meta.url).pathname, clip: { x: 0, y: 0, width, height: 120 } });
    }

    const open = await panel(ana.tab, "mine");
    await open.getByRole("button", { name: "Stop it" }).click();
    await open.getByRole("link", { name: "Let others use it too" }).waitFor();
    assert.deepEqual([ana.wrong, ben.wrong, owner.wrong], [[], [], []]);
    for (const { context } of [ana, ben, owner]) await context.close();
  },

  async "without motion the ring stands still"(browser, app) {
    const { context, tab } = await signsIn(browser, app, "parent-1", { reducedMotion: "reduce" });
    await button(tab).click();
    await piece(tab, "write").locator("textarea").fill(WISH);
    await piece(tab, "write").getByRole("button", { name: "Send", exact: true }).click();
    await tab.locator('section.wish:is([data-state="line"],[data-state="working"])').waitFor();
    const moving = await tab.evaluate(() => document.getAnimations().filter((one) => one.playState === "running").length);
    assert.equal(moving, 0, "something moves");
    await context.close();
  },

  async "without scripts everything is as today"(browser, app) {
    const { context, tab } = await signsIn(browser, app, "teacher-1", { javaScriptEnabled: false });
    assert.equal(await button(tab).filter({ visible: true }).count(), 0, "a button that does nothing");
    await tab.getByRole("link", { name: "Make a wish", exact: true }).click();
    await tab.locator('form[action="/wish"] textarea').waitFor();
    assert.equal(new URL(tab.url()).hostname, "manage.localhost");
    await context.close();
  },
};

/** Part 2: "Show us the place". */
const PLACES = {
  async "a name from the list, with the keyboard, and nothing typed is lost"(browser, app, name) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-2");
    await button(tab).click();
    await piece(tab, "write").locator("textarea").fill(WISH);
    await piece(tab, "write").getByText("Show us the place").focus();
    await tab.keyboard.press("Enter");
    // With part 2b the list is one step further.
    await piece(tab, "point").or(piece(tab, "list")).first().waitFor();
    if (await piece(tab, "point").count()) {
      await piece(tab, "point").getByText("Choose from a list").focus();
      await tab.keyboard.press("Enter");
    }
    await piece(tab, "list").waitFor();
    await everySize(tab, "list", name);
    const names = await piece(tab, "list").locator('a[href*="place="]').allTextContents();
    assert.deepEqual(names.map((one) => one.trim()), ["Assignments", "Messages", "Deadline"]);
    await piece(tab, "list").getByText("Deadline", { exact: true }).focus();
    await tab.keyboard.press("Enter");
    await piece(tab, "note").getByText(LINE).waitFor();
    assert.ok(await piece(tab, "note").evaluate((one) => one.contains(document.activeElement)), "the focus is not in the note");
    assert.equal(await piece(tab, "note").locator("textarea").inputValue(), WISH);
    assert.equal(await copy(tab).owner().count(), 0, "a second frame that nobody needs");
    await everySize(tab, "note", name);
    await sendsTheNote(tab);
    assert.deepEqual(wrong, []);
    await context.close();
  },

  async "a click on a name in the app, and no script but ours"(browser, app, name) {
    const { context, tab, wrong } = await signsIn(browser, app, "pupil-1");
    const second = await tab.locator("[data-point]").getAttribute("data-point");
    const there = [];
    tab.on("request", (one) => one.url().startsWith(second) && there.push(new URL(one.url()).pathname));
    await button(tab).click();
    await piece(tab, "write").locator("textarea").fill(WISH);
    await piece(tab, "write").getByText("Show us the place").click();
    await piece(tab, "point").getByText("Click what you mean").waitFor();
    const deadline = copy(tab).locator('a[href^="/place/"]', { hasText: "Deadline" });
    await deadline.waitFor();
    await everySize(tab, "point", name);
    // What is no name does nothing.
    const before = there.length;
    await copy(tab).getByText(SECRET).click();
    await copy(tab).getByText("Compare two leaves").click();
    await tab.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    assert.deepEqual([there.length, await piece(tab, "point").count()], [before, 1], "a text without a name was taken");
    await deadline.click();
    await piece(tab, "note").getByText(LINE).waitFor();
    assert.equal(await piece(tab, "note").locator("textarea").inputValue(), WISH);
    // The ring can be seen beside the note, on a wide screen.
    const [ring, note] = [await copy(tab).locator("a.here").boundingBox(), await piece(tab, "note").boundingBox()];
    assert.ok(ring.y >= 0 && ring.y + ring.height <= WIDE.height && ring.x + ring.width <= note.x, "the note covers the place");
    await everySize(tab, "note-clicked", name, "note");

    // "Another place", with another name, and then "Stop": the frame goes away and the words stay.
    await piece(tab, "note").getByText("Another place").click();
    await piece(tab, "point").waitFor();
    await copy(tab).locator('a[href^="/place/"]', { hasText: "Messages" }).first().click();
    await piece(tab, "note").getByText('At "Messages" on the page "Assignments"').waitFor();
    await piece(tab, "note").getByText("Another place").click();
    await piece(tab, "point").getByText("Stop", { exact: true }).click();
    await piece(tab, "write").waitFor();
    assert.equal(await piece(tab, "write").locator("textarea").inputValue(), WISH);
    assert.equal(await copy(tab).owner().count(), 0, "the copy is still there");
    await inTheApp(tab).locator("h1").waitFor();

    await piece(tab, "write").getByText("Show us the place").click();
    await copy(tab).locator('a[href^="/place/"]', { hasText: "Deadline" }).click();
    await sendsTheNote(tab);
    assert.equal(await copy(tab).owner().count(), 0, "the copy is still there after the wish was sent");
    assert.deepEqual(wrong, []);
    await context.close();
  },
};

/** The line stands in front of their words, and nothing else of the page. */
async function sendsTheNote(tab) {
  await piece(tab, "note").getByText(LINE).waitFor();
  await piece(tab, "note").getByRole("button", { name: "Send", exact: true }).click();
  const sent = tab.locator('section.wish:is([data-state="line"],[data-state="working"])');
  await sent.waitFor();
  const text = await sent.textContent();
  assert.ok(text.includes(LINE) && text.includes(WISH) && !text.includes(SECRET), text);
}

async function visit(name) {
  const browser = await BROWSERS[name]();
  const failed = [];
  const all = [STORIES, PLACES].flatMap((some) => Object.entries(some));
  const waiting = [...all];
  const goesOn = async () => {
    const next = waiting.shift();
    if (!next) return;
    const [story, plays] = next;
    // A program of its own for each, so that no wish waits for one of another story.
    const program = await starts(story in PLACES ? ["tasks"] : []);
    try {
      await plays(browser, program.app, name);
      console.log(`ok  ${name}: ${story}`);
    } catch (error) {
      failed.push(story);
      console.log(`NOT ${name}: ${story}: ${String(error.message).split("\n").slice(0, 4).join("\n    ")}`);
    }
    program.end();
    await goesOn();
  };
  // Three at a time: most of a story is waiting for a wish to be built.
  await Promise.all([goesOn(), goesOn(), goesOn()]);
  console.log(`${name} ${browser.version()}: ${all.length - failed.length} of ${all.length} stories passed`);
  await browser.close();
  return failed.length === 0;
}

mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "golden-1-live", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, GIVE_UP_AFTER * NAMES.length).unref();
let passed = true;
// One after the other: two browsers at once would be slow, and nothing here measures time.
for (const name of NAMES) passed = (await visit(name)) && passed;
process.exit(passed ? 0 : 1);
