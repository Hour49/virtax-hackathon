// A person at a running `control`, in Chromium. apps/control/tests/live-start.sh calls it:
//   node person.js http://app.localhost:PORT/ FOLDER arrives|saves|sees
// FOLDER gets the screenshots, and between the calls the browser's cookies.
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { join } from "node:path";
import { BROWSERS } from "./browsers.js";

const [app, folder, step] = process.argv.slice(2);
const MINE = "Grüße from a real browser: 4 < 5 & 6 > 5";
const SIZES = { 1280: 800, 390: 844 };
const cookies = join(folder, "cookies.json");

const browser = await BROWSERS.chromium();
const context = await browser.newContext(existsSync(cookies) ? { storageState: cookies } : {});
const tab = await context.newPage();
tab.setDefaultTimeout(30_000);
const wrong = [];
tab.on("console", (line) => line.type() === "error" && !line.text().includes("/favicon.ico") && wrong.push(line.text()));

async function shows(name) {
  for (const [width, height] of Object.entries(SIZES)) {
    await tab.setViewportSize({ width: Number(width), height });
    await tab.screenshot({ path: join(folder, `${name}-${width}.png`) });
    const wide = await tab.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    assert.ok(wide <= 0, `${name}: ${wide} px too wide at ${width}`);
  }
  await tab.setViewportSize({ width: 1280, height: SIZES[1280] });
}
const inside = () => tab.frameLocator("iframe");
// Follows a link of the app, by its words, and waits for the heading of the next page.
async function goes(link, heading) {
  await inside().getByRole("link", { name: link }).first().click();
  await inside().getByRole("heading", { level: 1, name: heading }).waitFor();
}

const steps = {
  // Somebody comes while the first start still makes machines, and touches nothing.
  async arrives() {
    const opened = await tab.goto(app);
    assert.equal(opened.status(), 503);
    await tab.getByRole("heading", { name: "The app is starting" }).waitFor();
    await shows("0-starting");
    await tab.getByRole("heading", { name: "Who do you want to be?" }).waitFor({ timeout: 300_000 });
    // The browser says of the page with 503 that it did not load well. Nothing else may be wrong.
    assert.deepEqual(wrong.splice(0).filter((line) => !line.includes("503")), []);
  },

  async saves() {
    await tab.goto(app);
    await shows("1-sign-in");
    await tab.locator('form[action="/sign-in"] [value="pupil-1"]').click();
    const start = Date.now();
    await inside().getByRole("heading", { level: 1 }).waitFor();
    console.log(`${String(Date.now() - start).padStart(7)} ms  the first page of the app after signing in`);
    await shows("2-first-page");
    await goes("Assignments", "Assignments");
    await shows("3-assignments");
    await inside().getByRole("link", { name: "Messages" }).first().click();
    await inside().getByLabel("Recipient", { exact: true }).selectOption({ index: 1 });
    await inside().getByLabel("Pupil", { exact: true }).selectOption({ index: 1 });
    const text = inside().getByLabel("Message", { exact: true });
    await text.fill(MINE);
    await shows("4-writing");
    const saved = Date.now();
    await inside().getByRole("button", { name: "Send message" }).click();
    await inside().getByText(MINE).waitFor();
    console.log(`${String(Date.now() - saved).padStart(7)} ms  from the click to the page with the saved message`);
    await shows("5-saved");
    await context.storageState({ path: cookies });
  },

  // After a restart, still signed in.
  async sees() {
    await tab.goto(app);
    await inside().getByRole("heading", { level: 1 }).waitFor();
    await inside().getByRole("link", { name: "Messages" }).first().click();
    await inside().getByText(MINE).waitFor();
    assert.equal(await inside().getByText(MINE).count(), 1);
    await shows("6-after-a-restart");
  },
};

try {
  await steps[step]();
  assert.deepEqual(wrong, []);
  console.log(`Chromium ${browser.version()}: ${step}`);
} catch (error) {
  await tab.screenshot({ path: join(folder, `failed-${step}.png`) });
  throw error;
} finally {
  await browser.close();
}
