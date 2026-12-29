// The tree with invented wishes: `npm run tree -- PAGES [FILTER]`, with the folder that the example `tree-show` has
// filled. No Rust test can see whether anything touches or is cut off, and what needs scrolling. The pictures go
// into `scratch/tree/`.
import assert from "node:assert/strict";
import { mkdirSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { BROWSERS } from "./browsers.js";

const [folder, filter = ""] = process.argv.slice(2);
assert.ok(folder, "which folder?");
const names = readdirSync(folder).filter((name) => name.endsWith(".html") && name.match(filter));
assert.ok(names.length, "there are no such pages");
const pictures = new URL("scratch/tree/", import.meta.url).pathname;
mkdirSync(pictures, { recursive: true });
const SIZES = [
  { width: 1920, height: 1080, schemes: ["light", "dark"] },
  { width: 1280, height: 800, schemes: ["light", "dark"] },
  // So high that the width limits the drawing: no empty room is left beside it.
  { width: 1280, height: 1024, schemes: ["light"] },
  { width: 390, height: 844, schemes: ["light", "dark"] },
];
const TABS = 3;

// Runs in the page.
function look() {
  const box = (one) => one.getBoundingClientRect();
  const seen = (what) => [...document.querySelectorAll(what)].filter((one) => box(one).width > 0);
  const name = (one) => one.textContent.trim().slice(0, 20);
  const touch = (a, b, by) => a.left + by < b.right && b.left + by < a.right && a.top + by < b.bottom && b.top + by < a.bottom;
  const texts = seen(".sky svg text");
  const labels = seen(".sky svg .l");
  const signs = seen(".sky svg [data-at] .s, .sky svg [data-at] .o, .sky svg .leaf, .sky svg .knot");
  // A drawing that cuts nothing off lets its words reach into the page's margin, up to the edge of the window.
  const room = (svg) => {
    const { left, right, top, bottom } = box(svg);
    if (getComputedStyle(svg).overflowX !== "visible") return { left, right, top, bottom };
    return { left: 0, right: document.documentElement.clientWidth, top, bottom };
  };
  const cut = texts.filter((one) => {
    const [it, sheet] = [box(one), room(one.closest("svg"))];
    return it.left < sheet.left - 1 || it.right > sheet.right + 1 || it.top < sheet.top - 1 || it.bottom > sheet.bottom + 1;
  });
  const lines = labels.flatMap((one) => [...one.querySelectorAll("text")]).filter((one) => box(one).width > 0);
  const over = lines.flatMap((line) => signs.filter((sign) => touch(box(line), box(sign), 3)).map((sign) => `${name(line)} / ${sign.closest("[data-branch]")?.dataset.branch ?? "trunk"}`));
  const pairs = labels.flatMap((one, at) => labels.slice(at + 1).filter((other) => touch(box(one), box(other), 2)).map((other) => `${name(one)} / ${name(other)}`));
  const levels = seen(".sky svg [data-level] text");
  // The two lines of one release are close to each other.
  const isOther = (one, other) => one.closest("g") !== other.closest("g");
  const names = levels.flatMap((one, at) => levels.slice(at + 1).filter((other) => isOther(one, other) && touch(box(one), box(other), 1)).map((other) => `${name(one)} / ${name(other)}`));
  return {
    trees: seen("svg[data-tree]").map((one) => one.dataset.tree).join(),
    ends: Math.round(Math.max(...seen(".key, .sky").map((one) => box(one).bottom))),
    "too wide": Math.max(0, document.documentElement.scrollWidth - innerWidth),
    "cut off": cut.map(name),
    "labels touch": pairs,
    "releases touch": names,
    "label on a sign": [...new Set(over)],
  };
}

async function one(browser, kind, page, { width, height, colorScheme }) {
  const tab = await browser.newPage({ viewport: { width, height }, colorScheme });
  const wrong = [];
  tab.on("console", (line) => line.type() === "error" && wrong.push(line.text()));
  await tab.goto(pathToFileURL(resolve(folder, page)).href);
  const found = await tab.evaluate(look);
  const what = `${page.replace(".html", "")}-${width}x${height}-${colorScheme}-${kind}`;
  await tab.screenshot({ path: `${pictures}${what}.png`, fullPage: width < 800 });
  await tab.close();
  const { trees, ends, ...bad } = found;
  if (trees.includes(",") || !trees) wrong.push(`these drawings are there: ${trees}`);
  if (width === 1920 && ends > height) wrong.push(`the legend ends at ${ends}`);
  for (const [name, it] of Object.entries(bad)) if (it.length !== 0 && it !== 0) wrong.push(`${name}: ${it}`);
  return { what, ends, wrong };
}

// How many places of the two pictures differ. A place is 4 x 4 pixels, because browsers smooth letters in another way
// while something moves.
async function differ(tab, pictures) {
  const urls = pictures.map((one) => `data:image/png;base64,${one.toString("base64")}`);
  return tab.evaluate(async (urls) => {
    const places = async (url) => {
      const image = await createImageBitmap(await (await fetch(url)).blob());
      const [wide, high] = [image.width >> 2, image.height >> 2];
      const small = await createImageBitmap(image, { resizeWidth: wide, resizeHeight: high, resizeQuality: "high" });
      const sheet = new OffscreenCanvas(wide, high).getContext("2d");
      sheet.drawImage(small, 0, 0);
      return sheet.getImageData(0, 0, wide, high).data;
    };
    const [one, other] = await Promise.all(urls.map(places));
    if (one.length !== other.length) return Infinity;
    let count = 0;
    for (let at = 0; at < one.length; at += 4) count += [0, 1, 2].some((colour) => Math.abs(one[at + colour] - other[at + colour]) > 48);
    return count;
  }, urls);
}

// It grows, ends as the page without `?grow`, and stands still for whoever doesn't like motion.
async function grows(browser, kind, page) {
  const open = async (name, reducedMotion) => {
    const tab = await browser.newPage({ viewport: { width: 1920, height: 1080 }, reducedMotion });
    await tab.goto(pathToFileURL(resolve(folder, name)).href);
    return tab;
  };
  const sky = (tab) => tab.locator(".sky").screenshot();
  const wrong = [];
  const calm = await open(page.replace("-grow", "-words"), "reduce");
  const at_once = await open(page, "reduce");
  const wanted = await sky(calm);
  // Not on the page itself: our policy lets it load nothing.
  const desk = await browser.newPage();
  const is_same = async (it) => (await differ(desk, [wanted, it])) === 0;
  if (!(await is_same(await sky(at_once)))) wrong.push("without motion it is another picture");
  const tab = await open(page, "no-preference");
  const lasts = await tab.evaluate(() => {
    const all = document.getAnimations();
    all.forEach((one) => one.pause());
    return Math.max(...all.map((one) => one.effect.getComputedTiming().endTime));
  });
  const moments = [];
  for (const part of [0.02, 0.25, 0.5, 0.75, 1]) {
    await tab.evaluate((time) => document.getAnimations().forEach((one) => (one.currentTime = time)), lasts * part - 1);
    moments.push(await tab.locator(".sky").screenshot({ path: `${pictures}${page.replace(".html", "")}-${part * 100}-${kind}.png` }));
  }
  if (moments.some((it, at) => at > 0 && it.equals(moments[at - 1]))) wrong.push("it stands still in between");
  await tab.evaluate(() => document.getAnimations().forEach((one) => one.finish()));
  if (!(await is_same(await sky(tab)))) wrong.push("it ends as another picture");
  if (await is_same(moments[2])) wrong.push("it is there before it has grown");
  for (const it of [calm, at_once, tab, desk]) await it.close();
  return { what: `${page} in ${kind}, ${Math.round(lasts)} ms`, wrong };
}

async function visit(kind) {
  const browser = await BROWSERS[kind]();
  const jobs = names.flatMap((name) => {
    if (name.includes("-grow")) return [() => grows(browser, kind, name)];
    return SIZES.flatMap(({ schemes, ...size }) => schemes.map((colorScheme) => () => one(browser, kind, name, { ...size, colorScheme })));
  });
  const done = [];
  const work = async () => {
    for (let job = jobs.shift(); job; job = jobs.shift()) done.push(await job());
  };
  try {
    await Promise.all(Array.from({ length: TABS }, work));
  } finally {
    await browser.close();
  }
  return done;
}

const all = (await Promise.all(Object.keys(BROWSERS).map(visit))).flat();
const wide = all.filter((one) => one.what.includes("-1920x"));
if (wide.length) console.log(`at 1920x1080 picture and legend end at ${Math.max(...wide.map((one) => one.ends))} px or above`);
const wrong = all.filter((one) => one.wrong.length);
for (const { what, wrong: why } of wrong) console.log(`${what}: ${why.join("; ")}`);
console.log(`${all.length} looks, ${wrong.length} with something wrong`);
process.exitCode = wrong.length ? 1 : 0;
