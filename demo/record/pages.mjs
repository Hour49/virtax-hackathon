// Says where something is in a window of the stage, and what a page shows. It presses and types nothing: the pointer
// of the stage does that. update-take.sh calls it, one call for each question:
// It runs as long as the take: a new program for each question took a second and more beside a busy computer.
//
//   PLAYWRIGHT=FOLDER node pages.mjs PROFILES
//
// PROFILES has the folder profile-WINDOW of each browser, and PLAYWRIGHT has node_modules/playwright-core. Each line on
// the input is a question, its words separated by tabs: NUMBER WINDOW WHAT WORD... The answer is one line: NUMBER, then
// "ok" and the answer, or "no" and why not.
//
//   where SELECTOR...      "X Y": the middle of the first of them that somebody can see, in pixels of the screen. The
//                          page is scrolled there first
//   shows old|new|SELECTOR...  "yes" when one of them can be seen. `old` and `new`: a page of the app in our frame, of
//                          this release. Our own pages in that frame ("One moment, we are updating") are neither
//                          A selector that begins with "app:" is looked for in the app, inside of our frame. It is not
//                          scrolled there: our frame runs no scripts, and the wait for the scrolling would never end
//   count SELECTOR         how many of them somebody can see
//   reload                 "X Y" of the browser's own button, in a window with an address bar
//   scrolls SELECTOR       brings the first of them to the top of the window, as slowly as a person does
//   value SELECTOR         what is typed there
//   tells                  one line of JSON for the notes of the take
//   born                   when this page began to load: another number is another page
//   goes ADDRESS           before the film only
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";

const { chromium } = createRequire(`${process.env.PLAYWRIGHT}/`)("playwright-core");
const profiles = process.argv[2];
const windows = new Map();

// The browser writes its port into its profile when it is ready.
async function windowOf(name) {
  if (!windows.has(name)) {
    const port = Number(readFileSync(`${profiles}/profile-${name}/DevToolsActivePort`, "utf8").split("\n")[0]);
    const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 10_000 });
    const page = browser.contexts()[0].pages()[0];
    page.setDefaultTimeout(5_000);
    windows.set(name, page);
  }
  return windows.get(name);
}
const APP = /^app:/;
const RELOAD = { x: 88, above: 20 };
async function first(page, selectors) {
  for (const one of selectors) {
    const place = APP.test(one) ? await inside(page) : page;
    if (!place) continue;
    for (const found of await place.locator(one.replace(APP, "")).all()) if (await found.isVisible()) return found;
  }
  return null;
}
// The page in our frame, whatever it is.
async function inside(page) {
  for (const frame of page.frames().slice(1)) {
    const heading = frame.locator("h1").first();
    if (await heading.isVisible().catch(() => false)) return frame;
  }
  return null;
}
// Only the app has its menu. An error page of ours has a heading too. "Upcoming work" is in the menu since release 2.
const MENU = 'nav[aria-label="Main"] a';
async function release(page) {
  const frame = await inside(page);
  if (!frame || (await frame.locator(MENU).count()) === 0) return null;
  return (await frame.locator(MENU, { hasText: "Upcoming work" }).count()) > 0 ? "new" : "old";
}

const does = {
  async where(page, words) {
    const found = await first(page, words);
    if (!found) throw new Error(`nobody can see ${words.join(" or ")}`);
    if (!words.some((one) => APP.test(one))) await found.scrollIntoViewIfNeeded();
    const box = await found.boundingBox();
    const window = await page.evaluate(() => ({
      x: screenX + (outerWidth - innerWidth) / 2, y: screenY + outerHeight - innerHeight, scale: devicePixelRatio,
      wide: innerWidth, high: innerHeight }));
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    // What the app has scrolled away lies behind our bar, above the frame.
    const top = words.some((one) => APP.test(one)) ? (await (await (await inside(page)).frameElement()).boundingBox()).y : 0;
    if (x < 0 || y < top || x >= window.wide || y >= window.high) throw new Error(`${words.join(" or ")} is outside of the window`);
    return `${Math.round((window.x + x) * window.scale)} ${Math.round((window.y + y) * window.scale)}`;
  },
  async shows(page, words) {
    const seen = ["old", "new"].includes(words[0]) ? (await release(page)) === words[0] : await first(page, words);
    return seen ? "yes" : "no";
  },
  async count(page, words) {
    const place = APP.test(words[0]) ? await inside(page) : page;
    if (!place) return 0;
    let seen = 0;
    for (const one of await place.locator(words[0].replace(APP, "")).all()) if (await one.isVisible()) seen += 1;
    return seen;
  },
  // No page can be asked where the browser's button is. It is the third one of the bar, right above the page.
  async reload(page) {
    const window = await page.evaluate(() => ({ x: screenX, y: screenY + outerHeight - innerHeight, scale: devicePixelRatio }));
    return `${Math.round((window.x + RELOAD.x) * window.scale)} ${Math.round((window.y - RELOAD.above) * window.scale)}`;
  },
  async scrolls(page, words) {
    const found = await first(page, words);
    if (!found) throw new Error(`nobody can see ${words[0]}`);
    await found.evaluate((one) => one.scrollIntoView({ behavior: "smooth", block: "start" }));
    return "";
  },
  born: (page) => page.evaluate(() => performance.timeOrigin),
  value: (page, words) => page.locator(words[0]).inputValue(),
  async tells(page) {
    const frame = await inside(page);
    const text = async (place, selector) => (await place.locator(selector).allInnerTexts()).join(" ").replace(/\s+/g, " ").trim();
    return JSON.stringify({ bar: await text(page, "header"), page: frame ? await text(frame, "h1") : "nothing", release: await release(page) });
  },
  async goes(page, words) {
    await page.goto(words[0]);
    return page.url();
  },
};

for await (const line of createInterface({ input: process.stdin })) {
  const [number, name, what, ...words] = line.split("\t");
  try {
    console.log(`${number} ok ${await does[what](await windowOf(name), words)}`);
  } catch (error) {
    console.log(`${number} no ${what} ${words.join(" ")}: ${error.message.split("\n")[0]}`);
  }
}
// Only the connections end: `browser.close()` can take the windows with it.
process.exit(0);
