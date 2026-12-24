// Says where something is in a window of the stage, and what a page shows. It presses and types nothing: the pointer
// of the stage does that. update-take.sh calls it, one call for each question:
//
//   node pages.mjs PORT_FILE where SELECTOR...        "X Y": the middle of the first of them that somebody can see, in
//                                                      pixels of the screen. The page is scrolled there first
//   node pages.mjs PORT_FILE shows app|SELECTOR...     "yes" when one of them can be seen. `app`: the app in our frame
//   node pages.mjs PORT_FILE value SELECTOR            what is typed there
//   node pages.mjs PORT_FILE tells                     one line of JSON for the notes of the take
//   node pages.mjs PORT_FILE born                      when this page began to load: another number is another page
//   node pages.mjs PORT_FILE goes ADDRESS              before the film only
//
// PORT_FILE is DevToolsActivePort in the profile of that window. PLAYWRIGHT is a folder with node_modules/playwright-core.
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";

const { chromium } = createRequire(`${process.env.PLAYWRIGHT}/`)("playwright-core");
const [file, what, ...words] = process.argv.slice(2);
const port = Number(readFileSync(file, "utf8").split("\n")[0]);
const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`, { timeout: 10_000 });
const page = browser.contexts()[0].pages()[0];
page.setDefaultTimeout(5_000);

async function first(selectors) {
  for (const one of selectors) {
    for (const found of await page.locator(one).all()) if (await found.isVisible()) return found;
  }
  return null;
}
// The page of the app: a frame that has loaded and has a heading.
async function app() {
  for (const frame of page.frames().slice(1)) {
    const heading = frame.locator("h1").first();
    if (await heading.isVisible().catch(() => false)) return frame;
  }
  return null;
}

const does = {
  async where() {
    const found = await first(words);
    if (!found) throw new Error(`nobody can see ${words.join(" or ")}`);
    await found.scrollIntoViewIfNeeded();
    const box = await found.boundingBox();
    const window = await page.evaluate(() => ({
      x: screenX + (outerWidth - innerWidth) / 2, y: screenY + outerHeight - innerHeight, scale: devicePixelRatio,
      wide: innerWidth, high: innerHeight }));
    const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
    if (x < 0 || y < 0 || x >= window.wide || y >= window.high) throw new Error(`${words.join(" or ")} is outside of the window`);
    return `${Math.round((window.x + x) * window.scale)} ${Math.round((window.y + y) * window.scale)}`;
  },
  async shows() {
    const seen = words[0] === "app" ? await app() : await first(words);
    return seen ? "yes" : "no";
  },
  born: () => page.evaluate(() => performance.timeOrigin),
  value: () => page.locator(words[0]).inputValue(),
  async tells() {
    const inside = await app();
    const text = async (place, selector) => (await place.locator(selector).allInnerTexts()).join(" ").replace(/\s+/g, " ").trim();
    return JSON.stringify({ bar: await text(page, "header"), page: inside ? await text(inside, "h1") : "no app",
      upcoming_work: inside ? (await inside.getByRole("link", { name: "Upcoming work" }).count()) > 0 : null });
  },
  async goes() {
    await page.goto(words[0]);
    return page.url();
  },
};

let code = 0;
try {
  console.log(await does[what]());
} catch (error) {
  console.error(`${what} ${words.join(" ")}: ${error.message.split("\n")[0]}`);
  code = 1;
}
// Only the connection ends: `browser.close()` can take the window with it.
process.exit(code);
