// The pages that the owner compares, in real browsers: `npm run shown`. The style files have to come with
// them, and nothing else may work or get out. Each way is tried without any protection too: one that gets out
// of no browser says nothing.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import http from "node:http";
import { mkdirSync } from "node:fs";
import { createInterface } from "node:readline";
import { BROWSERS } from "./browsers.js";

const here = (path) => new URL(path, import.meta.url).pathname;
const FOLDER = process.env.CARGO_TARGET_DIR ?? here("../../target");
const LOADS = ["style", "preload", "import", "background", "refresh", "fetch", "img", "frame", "object", "embed", "video", "from-the-file"];
const CLICKS = ["link", "blank", "top", "ping", "download", "form"];
/** Firefox sends no `ping` unless somebody switches it on. */
const SAY_NOTHING = { chromium: [], firefox: ["ping"] };

/** The server that a hostile page wants to reach. */
async function startCatcher() {
  const caught = new Set();
  const waiting = [];
  const server = http.createServer((request, response) => {
    caught.add(request.url.slice(1));
    waiting.forEach((look) => look());
    response.setHeader("access-control-allow-origin", "*").end("caught");
  });
  await once(server.listen(0, "127.0.0.1"), "listening");
  const all = (ways) => new Promise((done) => {
    const look = () => ways.every((way) => caught.has(way)) && done();
    waiting.push(look);
    look();
  });
  return { caught, all, server, address: `evil.localhost:${server.address().port}` };
}

async function startStage(...bare) {
  const catcher = await startCatcher();
  const child = spawn(`${FOLDER}/debug/examples/shown-stage`, [catcher.address, ...bare], { stdio: ["pipe", "pipe", "inherit"] });
  const [host] = await once(createInterface({ input: child.stdout }), "line");
  return { ...catcher, url: `http://manage.${host}`, end: () => (child.stdin.end(), catcher.server.close(), catcher.server.closeAllConnections()) };
}

async function open(browser, url) {
  const context = await browser.newContext({ viewport: { width: 1300, height: 700 } });
  const tab = await context.newPage();
  await tab.goto(url);
  const inside = async (id) => (await tab.waitForSelector(`#${id}`)).contentFrame();
  return { context, tab, page: await inside("new"), old: await inside("old") };
}

const look = (page, id, what) => page.locator(id).evaluate((one, what) => getComputedStyle(one)[what] ?? one[what], what);

async function visit(name) {
  const browser = await BROWSERS[name]();
  const [closed, bare] = await Promise.all([startStage(), startStage("bare")]);
  const says = (way) => !SAY_NOTHING[name].includes(way);

  const loads = await open(browser, `${closed.url}/0`);
  for (const page of [loads.old, loads.page]) {
    await page.waitForSelector("#relative");
    assert.equal(await look(page, "#styled", "color"), "rgb(255, 0, 0)");
    assert.equal(await look(page, "#relative", "color"), "rgb(0, 128, 0)");
  }
  assert.equal(await look(loads.page, "#inline", "color"), "rgb(0, 0, 255)");
  assert.equal(await loads.page.locator("#data").evaluate((one) => one.naturalWidth), 1);
  const [address, before] = [loads.tab.url(), loads.page.url()];

  await Promise.all(CLICKS.map(async (way) => {
    const { context, tab, page } = await open(browser, `${closed.url}/1`);
    const windows = [];
    context.on("page", (one) => windows.push(one));
    await page.click(`#${way}`, { noWaitAfter: true });
    // The same without protection, and only then we look.
    const free = await open(browser, `${bare.url}/1`);
    await free.page.click(`#${way}`, { noWaitAfter: true });
    if (says(way)) await bare.all([way]);
    assert.equal(tab.url(), `${closed.url}/1`, way);
    assert.equal(windows.length, 0, way);
  }));
  const own = await open(browser, `${closed.url}/1`);
  await own.page.click("#own");
  await own.page.waitForURL("**/tests");
  assert.doesNotMatch(await own.page.textContent("body"), /router/);

  await open(browser, `${bare.url}/0`);
  await bare.all(LOADS);
  // The refresh without protection began later than the one with it, and it is through.
  assert.deepEqual([loads.tab.url(), loads.page.url()], [address, before]);
  assert.equal(await loads.page.locator("html").getAttribute("data-ran"), null);
  await loads.tab.screenshot({ path: here(`scratch/shown-${name}.png`) });
  assert.deepEqual([...closed.caught], []);
  const version = browser.version();
  await browser.close();
  closed.end();
  bare.end();
  const ways = [...LOADS, ...CLICKS].filter(says).length;
  console.log(`${name} ${version}: the style files work, and of ${ways} ways out that work without protection, none does with it`);
}

mkdirSync(here("scratch"), { recursive: true });
const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "shown-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page or a request did not come");
  process.exit(1);
}, 60_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 8).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
