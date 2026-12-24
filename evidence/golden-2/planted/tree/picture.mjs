// picture.mjs PAGE FILE.png: the tree of the owner's page `/map/tree?words`, 1920x1080, for the film.
// Nothing on the page is changed. Only the tree is cut out of it, and the lower 130 lines stay empty for the subtitle.
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { pathToFileURL } from "node:url";

const { chromium } = createRequire(new URL("../../../browser/package.json", import.meta.url))("playwright-core");
const [page, file] = process.argv.slice(2);
assert.ok(page && file, "which page, and into which file?");
const WIDTH = 1920, HEIGHT = 1080, FREE = HEIGHT - 130;
// In a window of this size the page shows its middle one of three drawings, with every name whole.
const WINDOW = { width: 1400, height: 887 }, SCALE = 1.535;

// Runs in the page.
function look() {
  const tree = document.querySelector(".sky>.middle");
  const frame = tree.getBoundingClientRect();
  const drawn = [...tree.querySelectorAll("path,text,circle")].map((one) => [one, one.getBoundingClientRect()]);
  const cut = drawn.filter(([, at]) => at.left < frame.left - 0.5 || at.right > frame.right + 0.5);
  const all = drawn.map(([, at]) => at);
  return {
    left: Math.min(...all.map((at) => at.left)),
    right: Math.max(...all.map((at) => at.right)),
    top: Math.min(...all.map((at) => at.top)),
    bottom: Math.max(...all.map((at) => at.bottom)),
    cut: cut.map(([one]) => one.textContent || one.tagName),
    crosses: tree.querySelectorAll("[data-stopped]").length,
    moving: document.getAnimations().length,
  };
}

const browser = await chromium.launch();
try {
  const tab = await browser.newPage({ viewport: WINDOW, deviceScaleFactor: SCALE, colorScheme: "light", reducedMotion: "reduce" });
  await tab.goto(pathToFileURL(page).href);
  const seen = await tab.evaluate(look);
  assert.deepEqual(seen.cut, [], "the page cuts these off");
  assert.equal(seen.moving, 0, "something still moves");
  assert.equal(seen.crosses, 6, "run 11 has six tries that did not pass");
  const clip = { x: Math.max(0, Math.floor(seen.left) - 4), y: Math.floor(seen.top) - 3 };
  clip.width = Math.min(WINDOW.width, Math.ceil(seen.right - seen.left) + 8);
  clip.height = Math.ceil(seen.bottom - seen.top) + 6;
  const wide = Math.round(clip.width * SCALE), high = Math.round(clip.height * SCALE);
  assert.ok(wide <= WIDTH && high <= FREE, `${wide} by ${high} is too large`);
  const tree = await tab.screenshot({ fullPage: true, clip });

  const paper = await browser.newPage({ viewport: { width: WIDTH, height: HEIGHT } });
  const left = Math.floor((WIDTH - wide) / 2), top = Math.floor((FREE - high) / 2);
  await paper.setContent(`<body style="margin:0;background:#fff"><img style="position:absolute;left:${left}px;top:${top}px" src="data:image/png;base64,${tree.toString("base64")}">`);
  await paper.locator("img").evaluate((one) => one.decode());
  await paper.screenshot({ path: file });
  console.log(`${file}: ${seen.crosses} crosses, the tree is ${wide} by ${high}`);
} finally {
  await browser.close();
}
