// Our bar on a phone and on a wide screen, with the real outer page: `npm run bar`. No Rust test can see
// how high it is. It needs a build, like `ours.js`.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const WISH = "Show me who has missed two deadlines in a row, with the newest one first, and leave out everybody who was ill";
const APP = "<!doctype html><title>app</title><p>app</p>";
// One line: a button of 44 px, 4 px above and below, and the line under it.
const ONE_LINE = 56;
const PHONES = [390, 360];
// With scripts, the widget (spec 12) takes the place of some of these links. `widget.js` looks at it.
const NO_SCRIPTS = { javaScriptEnabled: false };
const LINKS = ["The normal app", "Try your new version", "My wishes", "Open again"];

// Somebody who has never made a wish: the button for it has to be there without a click, also on a phone.
async function stranger(browser, app, name) {
  const tab = await (await browser.newContext(NO_SCRIPTS)).newPage();
  tab.setDefaultTimeout(5_000);
  await tab.goto(app);
  await tab.locator('form[action="/sign-in"] [value="pupil-2"]').click();
  const bar = tab.locator("header.bar");
  const wish = bar.getByRole("link", { name: "Make a wish" });
  for (const width of [...PHONES, 1280]) {
    await tab.setViewportSize({ width, height: 844 });
    await tab.goto(app);
    await tab.frameLocator("iframe").locator("p").waitFor();
    assert.ok(await wish.isVisible(), `no button for a wish at ${width}`);
    assert.ok(await bar.locator(".whose").isVisible(), `nobody sees whose version it is at ${width}`);
    const { height } = await wish.boundingBox();
    assert.ok(height >= 44, `only ${height} px for a finger at ${width}`);
    const { height: high } = await bar.boundingBox();
    assert.ok(high <= ONE_LINE, `the bar is ${high} px high at ${width}`);
    const wide = await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(wide <= 0, `${wide} px too wide at ${width}`);
    await tab.screenshot({ path: new URL(`scratch/bar-stranger-${width}-${name}.png`, import.meta.url).pathname });
  }
}

async function visit(name) {
  const browser = await BROWSERS[name]();
  const stage = await startStage({ name: "localhost" });
  await stage.page("/", APP);
  await stage.ask({ do: "words", version: "steps", words: WISH });
  await stage.ask({ do: "move", person: "pupil-1", version: "steps" });
  await stage.ask({ do: "try", person: "pupil-1", version: "colours" });
  const app = `http://app.${stage.host}/`;
  const tab = await (await browser.newContext(NO_SCRIPTS)).newPage();
  tab.setDefaultTimeout(5_000);
  const wrong = [];
  tab.on("console", (line) => line.type() === "error" && !line.text().includes("/favicon.ico") && wrong.push(line.text()));

  const bar = tab.locator("header.bar");
  const again = bar.getByRole("link", { name: "Open again" });
  const more = bar.getByRole("button", { name: "More" });
  const others = () => [...LINKS.map((name) => tab.getByRole("link", { name })), tab.getByRole("button", { name: "Sign out" })];
  const size = async (width, height) => {
    await tab.setViewportSize({ width, height });
    await tab.goto(app);
    await tab.frameLocator("iframe").locator("p").waitFor();
    const wide = await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(wide <= 0, `${wide} px too wide at ${width}`);
    const { height: high } = await bar.boundingBox();
    assert.ok(high <= ONE_LINE, `the bar is ${high} px high at ${width}`);
    assert.ok(await bar.locator(".whose").isVisible());
  };
  const picture = (what) => tab.screenshot({ path: new URL(`scratch/bar-${what}-${name}.png`, import.meta.url).pathname });

  await tab.goto(app);
  await tab.locator('form[action="/sign-in"] [value="pupil-1"]').click();
  for (const width of PHONES) {
    await size(width, 844);
    const { width: words } = await bar.locator(".whose").boundingBox();
    assert.ok(words >= width / 3, `only ${words} px for the words at ${width}`);
    for (const one of others()) assert.ok(!(await one.isVisible()), "it should be behind the button");
    await picture(width);
    // With the keyboard, as somebody without a mouse does it.
    await more.focus();
    await tab.keyboard.press("Enter");
    for (const one of others()) {
      await one.waitFor();
      const { x, y, width: wide, height } = await one.boundingBox();
      assert.ok(x >= 0 && x + wide <= width && y + height <= 844, "it is outside of the screen");
      assert.ok(height >= 44, `only ${height} px for a finger`);
    }
    await picture(`${width}-more`);
    await tab.keyboard.press("Escape");
    await others()[0].waitFor({ state: "hidden" });
  }
  await size(1280, 800);
  assert.ok(!(await more.isVisible()), "there is room for everything");
  for (const one of others()) assert.ok(await one.isVisible());
  await picture(1280);
  await stranger(browser, app, name);

  await stage.ask({ do: "update" });
  await tab.setViewportSize({ width: 390, height: 844 });
  // Nothing moves by itself. The link behind "More" opens the app again, with other words above it than before.
  const line = tab.getByRole("status");
  assert.match(await line.textContent(), /Your wish is ready/);
  await more.click();
  await again.click();
  await line.filter({ hasText: "your version came along" }).waitFor();
  await tab.frameLocator("iframe").locator("p").waitFor();
  await picture("390-after-the-update");
  assert.deepEqual(wrong, []);
  await browser.close();
  stage.end();
  console.log(`${name} ${browser.version()}: one line at ${[...PHONES, 1280].join(", ")} px, and everything can be reached`);
}

mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 60_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 6).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
