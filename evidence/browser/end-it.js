// The page "End our server" (spec 09) in a real browser: `npm run end-it`. It makes the page with
// evidence/end-it/build, or takes a folder that is made already: `npm run end-it -- FOLDER`. It serves it with the
// rules of our public site in front of its own ones, joined as Cloudflare does it.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync } from "node:fs";
import http from "node:http";
import { tmpdir } from "node:os";
import { extname, join } from "node:path";
import { BROWSERS } from "./browsers.js";

const here = (path) => new URL(path, import.meta.url).pathname;
const SITE_RULE = "/*\n  X-Robots-Tag: noindex\n  Content-Security-Policy: default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\n";
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".woff2": "font/woff2", ".svg": "image/svg+xml" };
const SIZES = [[1920, 1080], [1280, 800], [390, 844]];
/** A program that starts and fails: `_start` is one instruction, `unreachable`. */
const FAILS = Buffer.from("0061736d01000000010401600000030201000503010001" + "071302066d656d6f72790200065f73746172740000" + "0a05010300000b", "hex");

function made() {
  if (process.argv[2]) return process.argv[2];
  const folder = join(mkdtempSync(join(tmpdir(), "end-it-")), "site");
  const build = spawnSync(here("../end-it/build"), ["--out", folder], { encoding: "utf8" });
  assert.equal(build.status, 0, build.stderr);
  return folder;
}

const FOLDER = made();
const WASM = readdirSync(join(FOLDER, "end-it")).find((name) => name.endsWith(".wasm"));

/** What the program itself says, without a browser. */
function said(...words) {
  const run = spawnSync("node", [here("../end-it/run.js"), join(FOLDER, "end-it", WASM), ...words], { encoding: "utf8", maxBuffer: 1 << 28 });
  assert.equal(run.status, 0, run.stderr);
  return run.stdout.trim().split("\n").map((line) => JSON.parse(line));
}

/** The same program with a check that fails at one place: its bytes, that place, and what the check says. */
function failing() {
  const cargo = ["build", "--release", "--locked", "-p", "yours-updates", "--example", "end-it-failing", "--target", "wasm32-wasip1"];
  const build = spawnSync("cargo", cargo, { cwd: here("../.."), encoding: "utf8" });
  assert.equal(build.status, 0, build.stderr);
  const file = join(process.env.CARGO_TARGET_DIR ?? here("../../target"), "wasm32-wasip1/release/examples/end-it-failing.wasm");
  const run = spawnSync("node", [here("../end-it/run.js"), file, "from", "1", "1"], { encoding: "utf8", maxBuffer: 1 << 28 });
  assert.notEqual(run.status, 0, "nothing was planted");
  const why = "this check was planted to fail";
  assert.ok(run.stderr.includes(why), run.stderr);
  return { body: readFileSync(file), place: run.stdout.trim().split("\n").length + 1, why };
}

/** The headers of one address: rules in their order, `! Name` takes away, twice the same name is joined. */
function headersOf(path, rules) {
  const headers = {};
  let is = false;
  for (const line of rules.split("\n").filter((line) => line.trim())) {
    if (!/^\s/.test(line)) {
      const address = line.trim();
      is = address.endsWith("*") ? path.startsWith(address.slice(0, -1)) && path !== address.slice(0, -1) || address === "/*" : path === address;
    } else if (is && line.trim().startsWith("! ")) {
      delete headers[line.trim().slice(2).toLowerCase()];
    } else if (is) {
      const [, name, value] = line.trim().match(/^([^:]+):\s*(.*)$/);
      const key = name.toLowerCase();
      headers[key] = headers[key] ? `${headers[key]}, ${value}` : value;
    }
  }
  return headers;
}

async function serve() {
  const rules = SITE_RULE + readFileSync(join(FOLDER, "_headers"), "utf8");
  const server = http.createServer((request, response) => {
    const path = new URL(request.url, "http://localhost").pathname;
    const name = path === "/end-it/" ? "index.html" : path.match(/^\/end-it\/([\w.-]+)$/)?.[1];
    try {
      const body = readFileSync(join(FOLDER, "end-it", name ?? "nothing"));
      response.writeHead(200, { ...headersOf(path, rules), "content-type": TYPES[extname(name)] }).end(body);
    } catch {
      response.writeHead(404, headersOf(path, rules)).end();
    }
  });
  await once(server.listen(0, "127.0.0.1"), "listening");
  return { url: `http://localhost:${server.address().port}/end-it/`, end: () => (server.close(), server.closeAllConnections()) };
}

/** The page, ready. `wrong` gets everything that a browser complains about, and every address outside of ours. */
async function open(browser, url, { size = [1280, 800], colorScheme = "light", before = () => {}, states = ["ready"] } = {}) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme });
  const tab = await context.newPage();
  tab.setDefaultTimeout(30_000);
  const wrong = [];
  tab.on("console", (line) => line.type() === "error" && !line.text().includes("favicon") && !line.location().url.endsWith("/favicon.ico") && wrong.push(line.text()));
  tab.on("pageerror", (error) => wrong.push(String(error)));
  tab.on("request", (request) => !request.url().startsWith(url) && !/^(blob:|data:)/.test(request.url()) && !request.url().endsWith("/favicon.ico") && wrong.push(request.url()));
  await before(tab);
  await tab.goto(url);
  await tab.locator(states.map((state) => `main[data-engine="${state}"]`).join()).waitFor();
  const strip = tab.locator("[data-strip]");
  return {
    context, tab, wrong, strip,
    mark: tab.locator("button[data-mark]"),
    result: tab.locator("[data-result]:visible"),
    sweep: tab.locator("[data-sweep]:visible"),
    all: tab.locator("button[data-all]"),
    off: tab.locator("input[type=checkbox][data-off]"),
    bars: () => strip.getAttribute("data-bars"),
    now: async () => Number(await strip.getAttribute("aria-valuenow")),
    /** Waits for the result of an end at this place, and gives how it ended. */
    ended: async (place) => tab.locator(`[data-result="${place}"]:visible`).getAttribute("data-how"),
    end: () => context.close(),
  };
}

const LETTERS = { none: "n", old: "o", new: "w" };
/** The bars as they have to be after every place, from what the program says. */
const barsOf = (ends) => ends.map(([, how, , lost]) => (lost ? "x" : LETTERS[how])).join("");
const sum = (ends, at) => ends.reduce((all, end) => all + end[at], 0);
const numbers = (text) => (text.replaceAll(",", "").match(/\d+/g) ?? []).map(Number);

/** Goes to a place with the keyboard. */
async function goTo(page, place) {
  await page.strip.focus();
  await page.tab.keyboard.press("Home");
  for (let at = 1; at + 25 <= place; at += 25) await page.tab.keyboard.press("PageDown");
  while ((await page.now()) < place) await page.tab.keyboard.press("ArrowRight");
  return page.ended(place);
}

/** The page says it with the words of the front page: no release, no test world, no backup, no point. */
const OLD_WORDS = /\brelease\b|\bworlds?\b|\bbackups?\b|\bthe point\b|\brouter\b/i;

/** The words of a single end have to be what the program says about it, and never nicer. */
async function tellsTheTruth(page, story) {
  const about = `place ${story.place}`;
  const part = async (name) => (await page.result.locator(`[data-part="${name}"]`).innerText()).replaceAll(",", "");
  const count = (text, one) => Number(text.match(new RegExp(`(\\d+) ${one}s?\\b`))?.[1] ?? NaN);
  const releases = (text) => [...new Set([...text.matchAll(/the (old|new) (?:app|one)\b/g)].map((found) => ({ old: "release-1", new: "release-2" })[found[1]]))];
  const [sentence, died, repair, after] = [await part("sentence"), await part("died"), await part("repair"), await part("after")];
  const { saves } = story, lost = saves.lost.length;

  assert.equal(await page.result.getAttribute("data-how"), lost ? "lost" : story.how, about);
  const words = { none: /no update had begun/i, old: /went back/i, new: /went on/i };
  if (!lost) assert.match(sentence, words[story.how], about);
  for (const [how, others] of Object.entries(words)) if (how !== story.how) assert.doesNotMatch(sentence, others, about);
  assert.ok(numbers(sentence.replace(/^.*?:/, "")).includes(lost || saves.answered), `${about}: ${sentence}`);
  assert.equal(count(after, "save"), saves.answered, `${about}: ${after}`);
  assert.equal(Number(after.match(/(\d+) lost\b/)?.[1] ?? 0), lost, `${about}: ${after}`);
  assert.equal(after.includes("every one is there"), !lost, `${about}: ${after}`);

  assert.deepEqual(releases(died), [story.died.release], about);
  for (const [text, found] of [[died, story.died], [after, story.after]]) {
    assert.deepEqual(["app machine", "test cop(?:y|ie)", "snapshot"].map((one) => count(text, one)), [found.machines, found.test_worlds, found.snapshots], `${about}: ${text}`);
  }
  const half = story.died.half_done.map((kind) => kind.split("/").at(-1));
  assert.equal(died.includes("Nothing was half done"), !half.length, `${about}: ${died}`);
  assert.equal(died.includes("Half done:"), half.length > 0, `${about}: ${died}`);
  for (const one of half) assert.ok(died.split("Half done:")[1].includes(one), `${about}: ${one} is not in: ${died}`);
  assert.equal(Number(after.match(/(\d+) more (?:was|were) told to wait/)?.[1] ?? 0), saves.tried - saves.answered, `${about}: ${after}`);
  for (const [person, version, release] of story.after.people) {
    const line = await page.result.locator(`[data-part="after"] [data-person="${person}"]`).innerText();
    assert.equal(line.includes("the normal app"), version === "main", `${about}: ${line}`);
    assert.deepEqual(releases(line), [release], `${about}: ${line}`);
  }

  assert.doesNotMatch(await page.tab.locator("main").innerText(), OLD_WORDS, about);
  const did = (when, what) => story.repair.filter((one) => one[0] === when && one[1] === what).length;
  assert.equal(repair.includes("Put the live database back"), did("after", "go_back") > 0, `${about}: ${repair}`);
  assert.equal(Number(repair.match(/Made (\d+) test cop(?:y|ies)\b/)?.[1] ?? 0), did("after", "copy_world"), `${about}: ${repair}`);
  assert.equal(Number(repair.match(/(\d+) more place/)?.[1] ?? 0), story.repair.length, `${about}: ${repair}`);
}
const inView = ({ x, y, width, height }, [wide, high]) => x >= 0 && y >= 0 && x + width <= wide && y + height <= high;

const TESTS = {
  async "the first click needs no reading"({ browser, url, places }) {
    const decides = places.findLast(([, when, what]) => when === "before" && what === "switch")[0];
    for (const size of SIZES) {
      const page = await open(browser, url, { size });
      assert.equal(await page.mark.getAttribute("data-mark"), String(decides));
      assert.ok((await page.mark.innerText()).trim(), "the mark says nothing");
      const box = await page.mark.boundingBox();
      assert.ok(inView(box, size), `the mark is not on the first screen at ${size}`);
      assert.ok(box.width >= 24 && box.height >= 24, "too small for a finger");
      assert.equal(await page.result.count(), 0);
      assert.equal(await page.bars(), ".".repeat(places.length));

      await page.mark.click();
      assert.equal(await page.ended(decides), "old");
      assert.equal(await page.mark.getAttribute("data-mark"), String(decides + 1));
      await page.mark.click();
      assert.equal(await page.ended(decides + 1), "new");
      assert.equal(await page.mark.filter({ visible: true }).count(), 0, "the mark stays");
      const bars = await page.bars();
      assert.equal(bars.slice(decides - 1, decides + 1), "ow");
      assert.equal(bars.replaceAll(".", ""), "ow");
      assert.deepEqual(page.wrong, []);
      await page.end();
    }
  },

  async "a click ends it at the bar under it, and the mark stays"({ browser, url, places }) {
    const page = await open(browser, url);
    const marked = await page.mark.getAttribute("data-mark");
    const box = await page.strip.boundingBox();
    const click = async (part) => page.strip.click({ position: { x: Math.min(box.width - 1, Math.max(1, box.width * part)), y: box.height - 4 } });
    await click(0);
    assert.equal(await page.ended(1), "none");
    await click(1);
    assert.equal(await page.ended(places.length), "new");
    assert.equal(await page.mark.getAttribute("data-mark"), marked);
    let before = 0;
    for (const part of [0.1, 0.3, 0.5, 0.6, 0.95]) {
      await click(part);
      await page.tab.waitForFunction((old) => Number(document.querySelector("[data-strip]").getAttribute("aria-valuenow")) !== old, before || places.length);
      const place = await page.now();
      assert.ok(place > before, "the bars are not in their order");
      await page.ended(place);
      before = place;
    }
    // The switch has half of the strip.
    const begins = places.findLast(([, when, what]) => when === "step-before" && what === "begin")[0];
    const inTheSwitch = [];
    for (let part = 0.02; part < 1; part += 0.04) {
      const old = await page.now();
      await click(part);
      await page.tab.waitForFunction((old) => Number(document.querySelector("[data-strip]").getAttribute("aria-valuenow")) !== old, old);
      inTheSwitch.push((await page.now()) >= begins);
    }
    assert.ok(inTheSwitch.filter(Boolean).length >= inTheSwitch.length / 2, "the switch has less than half");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "everything can be done with the keyboard"({ browser, url, places }) {
    const page = await open(browser, url);
    assert.equal(await page.strip.getAttribute("role"), "slider");
    assert.equal(await page.strip.getAttribute("aria-valuemax"), String(places.length));
    assert.ok(await page.strip.getAttribute("aria-label"));
    await page.strip.focus();
    for (const [key, place] of [["Home", 1], ["ArrowRight", 2], ["PageDown", 27], ["ArrowLeft", 26], ["PageUp", 1], ["ArrowLeft", 1], ["End", places.length], ["ArrowRight", places.length]]) {
      await page.tab.keyboard.press(key);
      await page.ended(place);
      assert.equal(await page.now(), place, key);
      assert.ok(await page.strip.getAttribute("aria-valuetext"));
    }
    for (const one of [page.mark, page.all, page.off]) {
      await one.focus();
      const ring = await one.evaluate((it) => getComputedStyle(it).outlineStyle);
      assert.notEqual(ring, "none", "nobody sees where the keyboard is");
    }
    await page.off.focus();
    await page.tab.keyboard.press("Space");
    assert.ok(await page.off.isChecked());
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "the words of one end are those of the program"({ browser, url, places, ends, endsOff }) {
    const decides = places.findLast(([, when, what]) => when === "before" && what === "switch")[0];
    const both = [["none", "old", "new"].map((how) => ends.find((end) => end[1] === how)[0]), [endsOff.find((end) => end[3])[0]]];
    for (const [isOff, some] of both.entries()) {
      const page = await open(browser, url);
      if (isOff) await page.off.check();
      for (const place of [...some, decides, decides + 1, places.length]) {
        await goTo(page, place);
        await tellsTheTruth(page, said("at", String(place), ...(isOff ? ["off"] : []))[0]);
      }
      assert.deepEqual(page.wrong, []);
      await page.end();
    }
  },

  async "each place has a name in the words of the front page"({ browser, url, places }) {
    const page = await open(browser, url);
    const names = await page.strip.evaluate((strip, count) => Array.from({ length: count }, (_, at) => {
      strip.dispatchEvent(new KeyboardEvent("keydown", { key: at ? "ArrowRight" : "Home" }));
      return strip.getAttribute("aria-valuetext");
    }), places.length);
    assert.ok(names.every((name, at) => name.startsWith(`Place ${at + 1} of ${places.length}: `)), "a place was left out");
    assert.deepEqual(names.filter((name) => OLD_WORDS.test(name)), []);
    await page.ended(places.length);
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a check that fails is never a good end"({ browser, url, ends, endsOff }) {
    const { body, place, why } = failing();
    for (const [isOff, all] of [ends, endsOff].entries()) {
      const page = await open(browser, url, { before: (tab) => tab.route("**/*.wasm", (route) => route.fulfill({ status: 200, contentType: "application/wasm", body })) });
      if (isOff) await page.off.check();
      await page.all.click();
      await page.sweep.waitFor();
      const [others, bars] = [all.filter((end) => end[0] !== place), barsOf(all)];
      assert.equal(await page.bars(), `${bars.slice(0, place - 1)}x${bars.slice(place)}`);
      assert.equal(await page.sweep.getAttribute("data-answered"), String(sum(others, 2)));
      assert.equal(await page.sweep.getAttribute("data-lost"), String(sum(others, 3)));
      const text = await page.sweep.innerText();
      assert.ok(text.includes(why) && numbers(text).includes(place), text);
      if (isOff) assert.ok(numbers(text).includes(sum(others, 3)), `it doesn't say what is lost: ${text}`);
      assert.doesNotMatch(text, /\ball [\d,]+ saves\b/i);

      assert.equal(await goTo(page, place), "lost");
      const one = await page.result.locator('[data-part="sentence"]').innerText();
      assert.ok(one.includes(why), one);
      assert.doesNotMatch(await page.result.innerText(), /every one is there|went back|went on|no update had begun/i);
      assert.deepEqual(page.wrong, []);
      await page.end();
    }
  },

  async "every place, with the rule and without it, says what the program says"({ browser, url, places, ends, endsOff }) {
    const page = await open(browser, url);
    await page.strip.focus();
    await page.tab.keyboard.press("Home");
    await page.ended(1);
    await page.all.click();
    assert.equal(await page.result.count(), 0, "an old result stands beside the new ones");
    const check = async (expected) => {
      await page.sweep.waitFor();
      // A late picture must not write over the last sentence.
      await page.tab.evaluate(() => new Promise((done) => { let left = 5; const next = () => (left-- ? requestAnimationFrame(next) : done()); next(); }));
      assert.equal(await page.sweep.getAttribute("data-sweep"), String(places.length));
      assert.equal(await page.sweep.getAttribute("data-answered"), String(sum(expected, 2)));
      assert.equal(await page.sweep.getAttribute("data-lost"), String(sum(expected, 3)));
      assert.equal(await page.bars(), barsOf(expected));
      return page.sweep.innerText();
    };
    const good = await check(ends);
    const picture = await page.strip.screenshot();
    for (const number of [places.length, sum(ends, 2)]) assert.ok(numbers(good).includes(number), `${number} is not in: ${good}`);
    const times = (words) => Number(good.replaceAll(",", "").match(words)?.[1] ?? NaN);
    const said = [/(\d+) times? no update had begun/i, /went back[^.]*?(\d+) times?\b/i, /went on[^.]*?(\d+) times?\b/i].map(times);
    assert.deepEqual(said, ["none", "old", "new"].map((how) => ends.filter((end) => end[1] === how).length), good);

    await page.off.check();
    await page.tab.locator(`[data-strip][data-bars="${".".repeat(places.length)}"]`).waitFor();
    assert.equal(await page.sweep.count() + await page.result.count(), 0, "something of the other rule is still there");
    await page.all.click();
    const bad = await check(endsOff);
    // Only the lost places end in another way without the rule, so only they can make another picture.
    assert.deepEqual(ends.map((end) => end[1]), endsOff.map((end) => end[1]));
    assert.ok(!picture.equals(await page.strip.screenshot()), "a lost place is drawn like a good one");
    assert.ok(numbers(bad).includes(sum(endsOff, 3)), bad);
    const lost = endsOff.find((end) => end[3])[0];
    assert.equal(await goTo(page, lost), "lost");
    assert.match(await page.result.innerText(), new RegExp(`\\b${endsOff[lost - 1][3]}\\b`));

    await page.off.uncheck();
    await page.tab.locator(`[data-strip][data-bars="${".".repeat(places.length)}"]`).waitFor();
    await page.all.click();
    await check(ends);
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "the page can be used while it tries every place"({ browser, url, places, ends }) {
    const page = await open(browser, url);
    await page.off.check();
    await page.all.click();
    // The rule changes in the middle: nothing of the first round may come through, not even for a moment.
    await page.off.uncheck();
    await page.tab.locator(`[data-strip][data-bars="${".".repeat(places.length)}"]`).waitFor();
    await page.strip.evaluate((strip) => {
      window.lostBars = 0;
      const look = () => { window.lostBars += strip.dataset.bars.includes("x") ? 1 : 0; };
      new MutationObserver(look).observe(strip, { attributes: true, attributeFilter: ["data-bars"] });
    });
    await page.all.click();
    await page.sweep.waitFor();
    assert.equal(await page.tab.evaluate(() => window.lostBars), 0, "a lost save of the first round was shown");
    assert.equal(await page.bars(), barsOf(ends));
    assert.equal(await page.sweep.getAttribute("data-answered"), String(sum(ends, 2)));
    assert.equal(await page.sweep.getAttribute("data-lost"), "0");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "what the old rule still says is not shown"({ browser, url, places }) {
    // The page gets nothing from its workers while `window.held` is a list.
    const before = (tab) => tab.addInitScript(() => {
      window.Worker = class extends Worker {
        constructor(address, options) {
          super(address, options);
          this.addEventListener("message", (event) => {
            if (!window.held) return;
            event.stopImmediatePropagation();
            window.held.push([this, event.data]);
          });
        }
      };
      window.letGo = () => {
        const held = window.held;
        window.held = undefined;
        for (const [worker, data] of held) worker.dispatchEvent(new MessageEvent("message", { data }));
      };
    });
    /** The page while it tries every place, and the end of some place is on its way. */
    const trying = async () => {
      const page = await open(browser, url, { before });
      await page.tab.evaluate(() => (window.held = []));
      await page.all.click();
      await page.tab.waitForFunction(() => window.held.some(([, data]) => /none|old|new/.test(JSON.stringify(data))));
      return page;
    };

    // The rule changes first, then the ends of the old one arrive. The next picture has only the new end.
    const late = await trying();
    await late.off.check();
    await late.tab.evaluate(() => window.letGo());
    await late.strip.focus();
    await late.tab.keyboard.press("Home");
    await late.ended(1);
    assert.equal((await late.bars()).slice(1), ".".repeat(places.length - 1), "ends of the old rule are in the strip");
    assert.deepEqual(late.wrong, []);
    await late.end();

    // They arrive just before the rule changes, and their picture would be drawn after it.
    const early = await trying();
    const [atOnce, afterwards] = await early.tab.evaluate(async () => {
      window.letGo();
      document.querySelector("[data-off]").click();
      const words = document.querySelector("main").innerText;
      for (let left = 5; left; left -= 1) await new Promise(requestAnimationFrame);
      return [words, document.querySelector("main").innerText];
    });
    assert.equal(afterwards, atOnce, "a late picture writes over what the page says about the rule");
    assert.equal(await early.bars(), ".".repeat(places.length));
    assert.deepEqual(early.wrong, []);
    await early.end();
  },

  async "it needs no network once it is open"({ browser, url, ends }) {
    const page = await open(browser, url);
    await page.context.setOffline(true);
    await page.mark.click();
    await page.all.click();
    await page.sweep.waitFor();
    assert.equal(await page.bars(), barsOf(ends));
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "it says so if the engine does not start"({ browser, url }) {
    const ways = {
      "is not there": (route) => route.fulfill({ status: 404, body: "" }),
      "is no program": (route) => route.fulfill({ status: 200, body: "<html>" }),
      "ends with an error": (route) => route.fulfill({ status: 200, contentType: "application/wasm", body: FAILS }),
    };
    assert.ok(WebAssembly.validate(FAILS));
    for (const [name, answer] of Object.entries(ways)) {
      const page = await open(browser, url, { states: ["failed"], before: (tab) => tab.route("**/*.wasm", answer) });
      const text = await page.tab.locator("main").innerText();
      assert.match(text, /could not be started|can't be started|did not start/i, name);
      assert.equal(await page.mark.filter({ visible: true }).count(), 0, "a mark that does nothing");
      assert.ok(await page.all.isDisabled());
      await page.end();
    }
  },

  async "one worker that can't load is not kept quiet"({ browser, url, ends }) {
    // The first worker is broken, then the second, and so on, until the page has no more of them.
    for (let which = 0; ; which += 1) {
      const before = (tab) => tab.addInitScript((which) => {
        let made = 0;
        window.Worker = class extends Worker {
          constructor(address, options) {
            super(made === which ? "not-there.js" : address, options);
            made += 1;
            window.isBroken = made > which;
          }
        };
      }, which);
      const page = await open(browser, url, { states: ["ready", "failed"], before });
      const [isBroken, state] = await page.tab.evaluate(() => [window.isBroken, document.querySelector("main").dataset.engine]);
      if (state === "ready") {
        await page.all.click();
        await page.sweep.waitFor();
        assert.equal(await page.bars(), barsOf(ends), `worker ${which}`);
      }
      await page.end();
      if (!isBroken) {
        assert.ok(which > 0, "the page has no worker");
        assert.equal(state, "ready");
        return;
      }
    }
  },

  async "it can be read in every size, light and dark"({ browser, url, name }) {
    mkdirSync(here("scratch"), { recursive: true });
    for (const size of SIZES) {
      for (const colorScheme of ["light", "dark"]) {
        const page = await open(browser, url, { size, colorScheme });
        const picture = (what) => page.tab.screenshot({ path: here(`scratch/end-it-${name}-${size[0]}-${colorScheme}-${what}.png`), fullPage: true });
        const fits = async (what) => {
          const seen = await page.tab.evaluate(look);
          assert.ok(seen.wide <= 0, `${seen.wide} px too wide, ${size} ${what}`);
          assert.ok(seen.contrast[0] >= 4.5, `contrast ${seen.contrast}, ${size} ${colorScheme} ${what}`);
          assert.ok(seen.small >= 12, `letters of ${seen.small} px, ${size} ${what}`);
          await picture(what);
        };
        await fits("1-open");
        await page.mark.click();
        await page.result.waitFor();
        await fits("2-first");
        await page.off.check();
        await page.all.click();
        await page.sweep.waitFor();
        await fits("3-without");
        assert.deepEqual(page.wrong, []);
        await page.end();
      }
    }
  },
};

/** In the page: how much too wide it is, the weakest contrast of a text, and the smallest letters. */
function look() {
  const light = (colour) => {
    const [r, g, b] = colour.match(/[\d.]+/g).slice(0, 3).map((x) => x / 255).map((x) => (x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const back = (one) => {
    for (; one; one = one.parentElement) {
      const colour = getComputedStyle(one).backgroundColor;
      if (!/, 0\)$|transparent/.test(colour)) return colour;
    }
    return "rgb(255, 255, 255)";
  };
  let contrast = [99], small = 99;
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  while (walk.nextNode()) {
    const one = walk.currentNode.parentElement;
    if (!walk.currentNode.data.trim() || !one.checkVisibility({ visibilityProperty: true }) || one.closest("script,noscript,[disabled]")) continue;
    const style = getComputedStyle(one), [a, b] = [light(style.color), light(back(one))];
    const now = (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    if (now < contrast[0]) contrast = [Math.round(now * 10) / 10, walk.currentNode.data.trim().slice(0, 40)];
    small = Math.min(small, parseFloat(style.fontSize));
  }
  return { wide: document.documentElement.scrollWidth - document.documentElement.clientWidth, contrast, small };
}

const places = said("places"), ends = said("from", "1", "1"), endsOff = said("from", "1", "1", "off");
let failed = 0;
for (const name of (process.env.BROWSERS ?? "chromium firefox").split(" ")) {
  const browser = await BROWSERS[name]();
  const server = await serve();
  for (const [title, test] of Object.entries(TESTS)) {
    if (process.env.ONLY && !title.includes(process.env.ONLY)) continue;
    try {
      await test({ browser, url: server.url, name, places, ends, endsOff });
      console.log(`ok      ${name}: ${title}`);
    } catch (error) {
      failed += 1;
      console.log(`FAILED  ${name}: ${title}\n        ${String(error.stack).split("\n").slice(0, 6).join("\n        ")}`);
    }
  }
  server.end();
  await browser.close();
}
console.log(failed ? `${failed} failed` : "all passed");
process.exitCode = failed ? 1 : 0;
