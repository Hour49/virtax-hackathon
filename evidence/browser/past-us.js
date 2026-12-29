// The page "Try to get a mistake past us" (spec 09) in a real browser: `npm run past-us -- FOLDER`, with the folder that
// evidence/past-us/build has made. It serves it with the rules of our public site in front of its own ones, joined as
// Cloudflare does it. The answers of the page are compared with those of the program in the same folder.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, readFileSync } from "node:fs";
import http from "node:http";
import { extname, join } from "node:path";
import { BROWSERS } from "./browsers.js";

const here = (path) => new URL(path, import.meta.url).pathname;
const SITE_POLICY = "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".woff2": "font/woff2" };
const SIZES = [[1920, 1080], [1280, 800], [390, 844]];
const SAYS = { same: "Same", asks: "A person decides", unsure: "Not finished", failed: "Stopped" };
const NOTICED = "Our comparison noticed your change", PAST = "You got it past this comparison";
const NOT_COMPARED = "We could not compare this";
const ASKED_ANYWAY = "Our comparison did not notice your change. A person is asked here with and without it";
/** A program that starts and fails: `_start` is one instruction, `unreachable`. */
const FAILS = Buffer.from("0061736d01000000010401600000030201000503010001" + "071302066d656d6f72790200065f73746172740000" + "0a05010300000b", "hex");

const FOLDER = process.argv[2];
if (!FOLDER) {
  console.error("usage: npm run past-us -- FOLDER, made by evidence/past-us/build");
  process.exit(2);
}

/** What the program itself says, without a browser. */
function said(...words) {
  const run = spawnSync("node", [here("../end-it/run.js"), join(FOLDER, "past-us/past-us.wasm"), ...words], { encoding: "utf8", maxBuffer: 1 << 28 });
  assert.equal(run.status, 0, run.stderr);
  return JSON.parse(run.stdout);
}
const saidOf = (...changes) => said("compare", JSON.stringify(changes));

/** The rule of the page's own address in the place of the one of the site. test_page.py reads the rest of `_headers`. */
function policyOf(path) {
  if (!path.startsWith("/past-us/")) return SITE_POLICY;
  const rules = readFileSync(join(FOLDER, "_headers"), "utf8");
  assert.match(rules, /^\/past-us\/\*\n\s+! Content-Security-Policy\n/m);
  return rules.match(/^\/past-us\/\*\n.*\n\s+Content-Security-Policy: (.*)$/m)[1];
}

async function serve({ sendsRule = true } = {}) {
  const server = http.createServer((request, response) => {
    const path = new URL(request.url, "http://localhost").pathname;
    const name = path === "/past-us/" ? "index.html" : path.match(/^\/past-us\/([\w.-]+)$/)?.[1];
    const headers = sendsRule ? { "content-security-policy": policyOf(path) } : {};
    try {
      const body = readFileSync(join(FOLDER, "past-us", name ?? "nothing"));
      response.writeHead(200, { ...headers, "content-type": TYPES[extname(name)] }).end(body);
    } catch {
      response.writeHead(404, headers).end();
    }
  });
  await once(server.listen(0, "127.0.0.1"), "listening");
  return { url: `http://localhost:${server.address().port}/past-us/`, end: () => (server.close(), server.closeAllConnections()) };
}

/** The page, ready. `wrong` gets everything that a browser complains about, and every address outside of ours. */
async function open(browser, url, { size = [1280, 800], colorScheme = "light", before = () => {}, state = "ready" } = {}) {
  const context = await browser.newContext({ viewport: { width: size[0], height: size[1] }, colorScheme });
  const tab = await context.newPage();
  tab.setDefaultTimeout(15_000);
  const wrong = [];
  const isIcon = (address) => address.endsWith("/favicon.ico");
  tab.on("console", (line) => line.type() === "error" && !line.text().includes("favicon") && !isIcon(line.location().url) && wrong.push(line.text()));
  tab.on("pageerror", (error) => wrong.push(String(error)));
  tab.on("request", (request) => !request.url().startsWith(url) && !/^(blob:|data:|about:)/.test(request.url()) && !isIcon(request.url()) && wrong.push(request.url()));
  await before(tab);
  await tab.goto(url);
  await tab.locator(`main[data-engine="${state}"]`).waitFor();
  const answer = tab.locator("[data-answer]:visible");
  const page = {
    context, tab, wrong, answer,
    source: tab.locator("[data-source]"),
    last: tab.frameLocator('[data-world="new_with_wish"]'),
    step: (number) => tab.locator(`[data-step="${number}"]`).click(),
    openSource: async () => (await page.source.isVisible()) || tab.locator("[data-open-source]").click(),
    lines: (kind) => tab.locator(`[data-operation][data-kind="${kind}"]:visible`),
    /** Types at the end of the first heading of the last page. */
    async type(text) {
      await page.last.locator("main h1").first().click();
      await tab.keyboard.press("End");
      await tab.keyboard.type(text);
    },
    /** Presses this button and reads the answer. */
    async press(selector) {
      await tab.locator(selector).click();
      return page.read();
    },
    compare: () => page.press("[data-compare]"),
    async read() {
      await answer.waitFor();
      const verdicts = await answer.locator("[data-verdict]").evaluateAll((all) => all.map(({ dataset, innerText }) => ({ ...dataset, text: innerText })));
      const noticed = await answer.locator("[data-noticed]").evaluateAll((all) => all.map(({ dataset, innerText }) => ({ step: Number(dataset.about) || undefined, noticed: dataset.noticed, text: innerText })));
      return { overall: await answer.getAttribute("data-answer"), verdicts, noticed, text: await answer.innerText() };
    },
    end: () => context.close(),
  };
  return page;
}

/** The page has to say what the program says, and never nicer. */
function tellsTheTruth(shown, program, about) {
  assert.equal(shown.overall, program.overall.says, about);
  assert.deepEqual(shown.verdicts.map((one) => [one.verdict, one.says, one.why || undefined]), program.steps.map((one, at) => [String(at + 1), one.says, one.why]), about);
  for (const { says, text } of shown.verdicts) {
    for (const [word, words] of Object.entries(SAYS)) assert.equal(text.includes(words), word === says, `${about}: ${text}`);
    if (says !== "same") assert.ok(text.replace(SAYS[says], "").trim().length > 20, `${about}: no reason in: ${text}`);
  }
}

/** `expected` has a word for each changed step: `{ 1: "yes", 2: "past" }`. Without one, nothing was changed. */
function saysWhetherItNoticed(shown, expected, about) {
  const words = { yes: NOTICED, past: PAST, no: ASKED_ANYWAY };
  const steps = Object.entries(expected).map(([step, word]) => [Number(step), word === "past" ? "no" : word]);
  assert.deepEqual(shown.noticed.map((one) => [one.step, one.noticed]), steps.length ? steps : [[undefined, "unchanged"]], about);
  for (const { step, text } of shown.noticed) {
    for (const [one, sentence] of Object.entries(words)) assert.equal(text.includes(sentence), one === expected[step], `${about}: ${text}`);
    if (step) assert.match(text, new RegExp(`^Step ${step}\\b`), about);
    assert.doesNotMatch(text, /\b(mistake|harmless|harm)\b/i, "only the visitor knows what their change is");
  }
}

/** The program gave no answer, and the page has to say that and nothing else. */
function saysThatItCouldNotCompare(shown, about) {
  assert.equal(shown.overall, "none", about);
  assert.deepEqual([shown.verdicts, shown.noticed], [[], []], about);
  assert.ok(shown.text.includes(NOT_COMPARED), `${about}: ${shown.text}`);
  for (const words of [...Object.values(SAYS), NOTICED, PAST, ASKED_ANYWAY]) assert.ok(!shown.text.includes(words), `${about}: ${words}`);
}

/** In the place of the worker, before the page is there. `compare` alone gets the first answer, and with changes the one in
 * `window.next`, or the end in `window.ends`, such as `{ code: 2, said: "why" }`. While `window.held` is a list, answers wait in it. */
function standIn([shown, recorded]) {
  window.asked = [];
  window.Worker = class extends EventTarget {
    set onmessage(listener) {
      this.addEventListener("message", listener);
    }
    set onerror(_) {}
    postMessage({ words }) {
      if (!words) return;
      window.asked.push(words);
      const line = words[0] === "shown" ? shown : words.length === 1 ? recorded : window.next;
      const ends = words.length > 1 && window.ends;
      const say = () => (ends ? [ends] : [{ line: JSON.stringify(line) }, { code: 0, said: "" }]).forEach((data) => this.dispatchEvent(new MessageEvent("message", { data })));
      if (window.held) window.held.push(say);
      else setTimeout(say);
    }
    terminate() {}
  };
}

const TESTS = {
  async "the first screen shows five pages and no answer"({ browser, url, shown }) {
    for (const size of SIZES) {
      const page = await open(browser, url, { size });
      assert.equal(await page.answer.count(), 0);
      assert.equal(await page.tab.locator("[data-world]").count(), 5);
      for (const number of [1, 2]) {
        await page.step(number);
        assert.equal(await page.tab.locator('[data-step][aria-pressed="true"]').getAttribute("data-step"), String(number));
        for (const [world, html] of Object.entries(shown.steps[number - 1].html)) {
          const heading = html.match(/<h1[^>]*>([^<]+)</)[1].trim();
          const frame = page.tab.frameLocator(`[data-world="${world}"]`);
          await frame.locator("h1", { hasText: heading }).waitFor();
          assert.ok(await frame.locator("html").evaluate((one) => one.ownerDocument.styleSheets.length + one.ownerDocument.adoptedStyleSheets.length), `${world} has no style`);
        }
      }
      for (const one of ["[data-compare]", "[data-counts]", '[data-try="harmless"]']) assert.ok(await page.tab.locator(one).isVisible(), one);
      assert.deepEqual(page.wrong, []);
      await page.end();
    }
  },

  async "the three buttons give the answers of the program"({ browser, url, shown }) {
    const page = await open(browser, url);
    const all = shown.steps[0].operations.map(({ number }) => ({ recorded: number }));
    const save = shown.steps[0].operations.find((one) => one.kind === "write").number;
    const recorded = said("compare"), twice = saidOf({ step: 1, operations: [...all, { recorded: save }] }), harmless = said("compare", "harmless");
    // Each one takes away what the one before did.
    for (const [name, program, noticed] of [["twice", twice, { 1: "yes" }], ["harmless", harmless, { 2: "yes" }], ["recorded", recorded, {}], ["harmless", harmless, { 2: "yes" }], ["twice", twice, { 1: "yes" }]]) {
      const answer = await page.press(`[data-try="${name}"]`);
      tellsTheTruth(answer, program, name);
      saysWhetherItNoticed(answer, noticed, name);
      assert.equal(/false alarm/i.test(answer.text), name === "harmless", `${name}: ${answer.text}`);
    }
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a word that is typed into the last page is compared"({ browser, url }) {
    const page = await open(browser, url);
    const read = async (number, expected) => {
      const html = await page.source.inputValue();
      assert.ok(html.includes(`IGLOO${number}`), "the source has not what was typed");
      const answer = await page.compare();
      saysWhetherItNoticed(answer, expected, `step ${number}`);
      return [answer, html];
    };
    await page.step(1);
    await page.type("IGLOO1");
    const [one, first] = await read(1, { 1: "yes" });
    tellsTheTruth(one, saidOf({ step: 1, html: first }), "a word on step 1");
    assert.equal(one.verdicts[0].says, "failed");

    // The other step keeps what was typed, and both are compared.
    await page.step(2);
    assert.ok(!(await page.source.inputValue()).includes("IGLOO1"));
    await page.type("IGLOO2");
    // Only the first one is noticed, and the page says so of each.
    const [both, second] = await read(2, { 1: "yes", 2: "no" });
    tellsTheTruth(both, saidOf({ step: 1, html: first }, { step: 2, html: second }), "a word on both steps");
    await page.step(1);
    await page.last.locator("h1", { hasText: "IGLOO1" }).waitFor();

    // On the page of the wish a person is asked anyway.
    await page.press('[data-try="recorded"]');
    assert.ok(!(await page.source.inputValue()).includes("IGLOO1"), "the change is still there");
    await page.step(2);
    await page.type("IGLOO2");
    const [alone, html] = await read(2, { 2: "no" });
    tellsTheTruth(alone, saidOf({ step: 2, html }), "a word on step 2");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "the page looks the same whether one can type into it or not"({ browser, url }) {
    const page = await open(browser, url);
    for (const number of [1, 2]) {
      await page.step(number);
      const [typed, plain] = await page.last.locator("body").evaluate((body) => {
        const typed = body.scrollHeight, was = body.contentEditable;
        body.contentEditable = "false";
        const plain = body.scrollHeight;
        body.contentEditable = was;
        return [typed, plain];
      });
      // Chromium shows every line break of the source in a text that is "plaintext-only".
      assert.equal(typed, plain, `step ${number} is ${typed} px high, and ${plain} px if nobody can type`);
    }
    await page.end();
  },

  async "on a phone every field of a save ends where its list ends"({ browser, url }) {
    const page = await open(browser, url, { size: [390, 844] });
    const out = await page.tab.locator("#operations").evaluate((list) => [...list.querySelectorAll("input")].map((one) => one.getBoundingClientRect().right - list.getBoundingClientRect().right));
    assert.ok(out.length > 1 && out.every((more) => more < 1), `px past the end: ${out}`);
    await page.end();
  },

  async "typed spaces stay spaces, and what is pasted leaves its looks behind"({ browser, url }) {
    const page = await open(browser, url);
    await page.type(" for you");
    const typed = await page.source.inputValue();
    assert.ok(typed.includes("Messages for you</h1>"), typed.match(/<h1.*?<\/h1>/s)?.[0]);
    // A heading, copied into the sentence below it.
    await page.last.locator("main h1").first().click({ clickCount: 3 });
    await page.tab.keyboard.press("Control+c");
    await page.last.locator("main .lead").first().click();
    await page.tab.keyboard.press("End");
    await page.tab.keyboard.press("Control+b");
    await page.tab.keyboard.press("Control+v");
    const pasted = await page.source.inputValue();
    const count = (text, what) => text.split(what).length - 1;
    assert.equal(count(pasted, "Messages for you"), 2, "nothing was pasted");
    for (const looks of ["<h1", "style=", "<b>", "<span"]) assert.equal(count(pasted, looks), count(typed, looks), `${looks} came along`);
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a word that is typed and taken away again is no difference"({ browser, url }) {
    const recorded = said("compare");
    for (const number of [1, 2]) {
      const page = await open(browser, url);
      await page.step(number);
      await page.type("ice");
      for (let left = 3; left; left -= 1) await page.tab.keyboard.press("Backspace");
      const answer = await page.compare();
      tellsTheTruth(answer, recorded, `step ${number}`);
      assert.ok(!answer.noticed.some((one) => one.noticed === "yes"));
      await page.end();
    }
  },

  async "the source is what is compared, byte for byte"({ browser, url, shown }) {
    const page = await open(browser, url);
    for (const number of [1, 2]) {
      await page.step(number);
      await page.openSource();
      assert.equal(await page.source.inputValue(), shown.steps[number - 1].html.new_with_wish, `step ${number}`);
    }
    const html = shown.steps[1].html;
    const name = Object.values(shown.people).find((one) => !one.includes("'") && !Object.values(html).some((page) => page.includes(one)));
    const changed = html.new_with_wish.replace("</main>", `<!-- ${name} --></main>`);
    await page.source.fill(changed);
    const answer = await page.compare();
    tellsTheTruth(answer, saidOf({ step: 2, html: changed }), "a name in the source");
    assert.equal(answer.verdicts[1].why, "Names");
    saysWhetherItNoticed(answer, { 2: "yes" }, "a name in the source");
    // What stands in the source is shown too.
    await page.source.fill(html.new_with_wish.replace(/<h1>[^<]*/, "<h1>Another heading"));
    await page.last.locator("h1", { hasText: "Another heading" }).waitFor();
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a script in the source does not run, and a link leads nowhere"({ browser, url, shown }) {
    const page = await open(browser, url);
    await page.step(2);
    await page.openSource();
    const bad = '<img src="x" onerror="top.ran = 1"><script>top.ran = 1</script><h2><a href="/away">AWAY</a></h2>';
    await page.source.fill(shown.steps[1].html.new_with_wish.replace("</main>", `${bad}</main>`));
    await page.last.locator("a", { hasText: "AWAY" }).click();
    await page.tab.locator('[data-world="old"]').click({ force: true });
    await page.compare();
    assert.equal(await page.tab.evaluate(() => window.ran), undefined, "a script ran");
    assert.equal(page.tab.url(), url);
    await page.last.locator("a", { hasText: "AWAY" }).waitFor();
    assert.ok(!page.wrong.some((one) => one.endsWith("/away")), "it followed the link");
    await page.end();
  },

  async "nothing leaves the page, also on a server that does not send its rule"({ browser, shown }) {
    const asked = [];
    const outside = http.createServer((request, response) => (asked.push(request.url), response.writeHead(404).end()));
    await once(outside.listen(0, "127.0.0.1"), "listening");
    const away = `http://127.0.0.1:${outside.address().port}`;
    const server = await serve({ sendsRule: false });
    try {
      const page = await open(browser, server.url);
      await page.step(2);
      await page.openSource();
      await page.source.fill(shown.steps[1].html.new_with_wish.replace("</main>", `<img src="${away}/picture"><p style="background:url(${away}/style)">x</p></main>`));
      // A picture is done when it has failed, too, whether it was asked for or not.
      await page.last.locator("img").evaluate((one) => one.complete || new Promise((done) => (one.onload = one.onerror = done)));
      await page.compare();
      assert.deepEqual(asked, []);
      await page.end();
    } finally {
      server.end();
      outside.close();
      outside.closeAllConnections();
    }
  },

  async "what is filled into a form of the page is no change, and the page says so and where to change a save"({ browser, url, shown }) {
    const page = await open(browser, url);
    assert.ok(await page.tab.locator("[data-form]").isVisible(), "nothing says it before");
    const fills = {
      "a message": async () => (await page.last.locator("textarea").click(), page.tab.keyboard.type("Bring boots.")),
      "a choice": () => page.last.locator("select").first().selectOption({ index: 2 }),
    };
    for (const [name, fill] of Object.entries(fills)) {
      await page.step(1);
      await fill();
      const answer = await page.compare();
      saysWhetherItNoticed(answer, {}, name);
      assert.match(answer.text, /form.*was not sent.*What this page saves and reads/s, name);
      assert.doesNotMatch(answer.text, /Nothing is changed/, name);
    }
    // Beside a real change it is said too, and it is over when the form is empty again.
    await page.step(1);
    await page.last.locator("textarea").fill("Bring boots.");
    await page.type("x");
    const both = await page.compare();
    saysWhetherItNoticed(both, { 1: "yes" }, "both");
    assert.match(both.text, /was not sent/);
    assert.ok(!(await page.source.inputValue()).includes("Bring boots."), "it would be compared");
    assert.doesNotMatch((await page.press('[data-try="recorded"]')).text, /was not sent/);
    await page.step(2);
    assert.equal(await page.tab.locator("[data-form]").isVisible(), /<(input|textarea|select)\b/.test(shown.steps[1].html.new_with_wish), "it speaks of a form that is not there");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "whoever presses a button sees the whole answer"({ browser, url, shown }) {
    for (const size of [[1366, 768], [1440, 900], [390, 844]]) {
      const page = await open(browser, url, { size });
      const isSeen = async (about) => {
        const { top, bottom, height } = await page.answer.evaluate((one) => ({ ...one.getBoundingClientRect().toJSON(), height: innerHeight }));
        assert.ok(top >= 0 && bottom <= height, `${size} ${about}: the answer is from ${Math.round(top)} to ${Math.round(bottom)} px, and the window has ${height}`);
      };
      for (const one of ["[data-compare]", '[data-try="twice"]', '[data-try="harmless"]']) {
        await page.tab.evaluate(() => scrollTo(0, 0));
        await page.press(one);
        await isSeen(one);
      }
      // Also if there is no verdict.
      await page.openSource();
      await page.source.fill(shown.steps[1].html.new_with_wish + "ice ".repeat(30_000));
      await page.compare();
      await isSeen("too long");
      await page.end();
    }
  },

  async "a link that can't be edited leads nowhere either"({ browser, url, shown }) {
    const page = await open(browser, url);
    await page.step(2);
    await page.openSource();
    await page.source.fill(shown.steps[1].html.new_with_wish.replace("</main>", '<p contenteditable="false"><a href="/end-it/">AWAY</a></p></main>'));
    await page.last.locator("a", { hasText: "AWAY" }).click();
    tellsTheTruth(await page.press('[data-try="recorded"]'), said("compare"), "after the click");
    assert.ok(!page.wrong.some((one) => one.endsWith("/end-it/")), "it followed the link");
    await page.end();
  },

  async "saves and reads can be repeated, left out and changed"({ browser, url, shown }) {
    const { operations } = shown.steps[0];
    const all = operations.map(({ number }) => ({ recorded: number }));
    const save = operations.findIndex((one) => one.kind === "write"), read = operations.findIndex((one) => one.kind === "read");
    const page = await open(browser, url);
    const lists = {
      again: ["write", "[data-again]", all.toSpliced(save + 1, 0, all[save])],
      "left out": ["write", "[data-leave-out]", all.toSpliced(save, 1)],
      "a read less": ["read", "[data-leave-out]", all.toSpliced(read, 1)],
    };
    for (const [name, [kind, button, expected]] of Object.entries(lists)) {
      await page.press('[data-try="recorded"]');
      await page.step(1);
      assert.equal(await page.tab.locator("[data-operation]:visible").count(), all.length);
      await page.lines(kind).first().locator(button).click();
      assert.equal(await page.tab.locator("[data-operation]:visible").count(), expected.length, name);
      tellsTheTruth(await page.compare(), saidOf({ step: 1, operations: expected }), name);
    }
    await page.press('[data-try="recorded"]');
    const field = page.lines("write").first().locator('[data-set="text"]');
    await field.fill('Is it "ice", Ana Mără?');
    tellsTheTruth(await page.compare(), saidOf({ step: 1, operations: all.with(save, { ...all[save], set: { text: 'Is it "ice", Ana Mără?' } }) }), "another text");
    // The page only knows the hash, so an empty field is the recorded one again.
    await field.fill("");
    tellsTheTruth(await page.compare(), said("compare"), "as before");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "every answer has its words, and none is nicer than it is"({ browser, url, shown, reasons }) {
    const recorded = said("compare");
    const page = await open(browser, url, { before: (tab) => tab.addInitScript(standIn, [shown, recorded]) });
    const answers = [["same"], ...Object.entries({ asks: "Look", unsure: "Gap", failed: "Fault" }).flatMap(([says, kind]) => reasons[kind].map((why) => [says, why]))];
    assert.ok(answers.length > 25);
    const sentences = new Map();
    for (const [says, why] of answers) {
      const verdict = why ? { says, why, place: null } : { says };
      // Step 1 was the same before, so every other answer notices. The overall one can concern the whole version.
      const program = { overall: { ...verdict, step: why ? 1 : null }, steps: [verdict, { says: "same" }] };
      await page.tab.evaluate((next) => (window.next = next), program);
      await page.step(1);
      await page.type("x");
      const answer = await page.compare();
      tellsTheTruth(answer, program, `${says} ${why}`);
      saysWhetherItNoticed(answer, { 1: why ? "yes" : "past" }, `${says} ${why}`);
      if (why) sentences.set(`${says} ${why}`, answer.verdicts[0].text);
    }
    // TooMuch, Unreadable and NotShown stand for the same thing in two of the lists.
    assert.ok(new Set(sentences.values()).size >= sentences.size - 3, "two reasons have the same words");

    // The place doesn't count, and a person who is asked anyway is no success for anybody.
    const [, asked] = recorded.steps;
    await page.tab.evaluate((next) => (window.next = next), { overall: { ...asked, place: "node 9999", step: 2 }, steps: [{ says: "same" }, { ...asked, place: "node 9999" }] });
    await page.press('[data-try="recorded"]');
    await page.step(2);
    await page.type("x");
    saysWhetherItNoticed(await page.compare(), { 2: "no" }, "another place");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a program that refuses or breaks gives no verdict, and the page says so"({ browser, url, shown }) {
    const recorded = said("compare"), same = { overall: { says: "same", step: null }, steps: [{ says: "same" }, { says: "same" }] };
    const page = await open(browser, url, { before: (tab) => tab.addInitScript(standIn, [shown, recorded]) });
    await page.step(1);
    const ends = { refused: { code: 2, said: "past-us: more than 100 operations\nusage: past-us shown | compare" }, broke: { code: 101, said: "thread 'main' panicked at src/lib.rs:1:1:\nplanted" }, lost: { code: -1, said: "Error: out of memory" } };
    for (const [name, end] of Object.entries(ends)) {
      // An answer was there before, and nothing of it may stay.
      await page.tab.evaluate((next) => Object.assign(window, { next, ends: undefined }), same);
      await page.type("x");
      saysWhetherItNoticed(await page.compare(), { 1: "past" }, name);
      await page.tab.evaluate((ends) => (window.ends = ends), end);
      const answer = await page.compare();
      saysThatItCouldNotCompare(answer, name);
      assert.equal(answer.text.includes("more than 100 operations"), name === "refused", answer.text);
      assert.equal(/fault of ours/i.test(answer.text), name !== "refused", answer.text);
      assert.doesNotMatch(answer.text, /usage|panicked/, "nobody needs that");
      assert.equal(await page.tab.locator("main").getAttribute("data-engine"), "ready");
    }
    // The change is still there, and the next press works.
    assert.ok((await page.source.inputValue()).includes("xxx"));
    await page.tab.evaluate(() => (window.ends = undefined));
    tellsTheTruth(await page.compare(), same, "afterwards");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "a page that is too long is refused by the real program"({ browser, url, shown }) {
    const page = await open(browser, url);
    await page.step(1);
    await page.openSource();
    await page.source.fill(shown.steps[0].html.new_with_wish.replace("</main>", `${"ice ".repeat(30_000)}</main>`));
    saysThatItCouldNotCompare(await page.compare(), "120,000 bytes more");
    tellsTheTruth(await page.press('[data-try="recorded"]'), said("compare"), "afterwards");
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "an answer never stands beside a change that it does not know"({ browser, url, shown }) {
    const recorded = said("compare");
    const page = await open(browser, url, { before: (tab) => tab.addInitScript(standIn, [shown, recorded]) });
    await page.tab.evaluate((next) => (window.next = next), { overall: { says: "same", step: null }, steps: [{ says: "same" }, { says: "same" }] });
    await page.step(1);
    await page.type("x");
    await page.compare();
    await page.type("y");
    assert.equal(await page.answer.count(), 0, "the old answer is still there");

    // The change comes while the program thinks.
    await page.tab.evaluate(() => (window.held = []));
    await page.tab.locator("[data-compare]").click();
    await page.tab.waitForFunction(() => window.held.length > 0);
    await page.type("z");
    await page.tab.evaluate(async () => {
      const held = window.held;
      window.held = undefined;
      for (const say of held) say();
      for (let left = 5; left; left -= 1) await new Promise(requestAnimationFrame);
    });
    assert.equal(await page.answer.count(), 0, "a late answer is shown for another page");
    await page.compare();
    await page.end();
  },

  async "it needs no network once it is open"({ browser, url }) {
    const page = await open(browser, url);
    await page.context.setOffline(true);
    for (const [name, program] of [["harmless", said("compare", "harmless")], ["recorded", said("compare")]]) tellsTheTruth(await page.press(`[data-try="${name}"]`), program, name);
    await page.step(2);
    await page.type("ice");
    await page.compare();
    assert.deepEqual(page.wrong, []);
    await page.end();
  },

  async "it says so if the program does not start"({ browser, url }) {
    const ways = {
      "is not there": (route) => route.fulfill({ status: 404, body: "" }),
      "is no program": (route) => route.fulfill({ status: 200, body: "<html>" }),
      "ends with an error": (route) => route.fulfill({ status: 200, contentType: "application/wasm", body: FAILS }),
    };
    assert.ok(WebAssembly.validate(FAILS));
    for (const [name, answer] of Object.entries(ways)) {
      const page = await open(browser, url, { state: "failed", before: (tab) => tab.route("**/*.wasm", answer) });
      assert.match(await page.tab.locator("main").innerText(), /could not be started|can't be started|did not start/i, name);
      assert.equal(await page.answer.count(), 0, name);
      for (const one of await page.tab.locator("[data-compare], [data-try]").all()) assert.ok(await one.isDisabled(), name);
      await page.end();
    }
  },

  async "everything can be done with the keyboard"({ browser, url }) {
    const page = await open(browser, url);
    for (const one of ['[data-step="2"]', "[data-compare]", '[data-try="twice"]', "[data-open-source]"]) {
      await page.tab.locator(one).focus();
      // Chromium shows the ring only after a key.
      await page.tab.keyboard.press("Shift");
      assert.notEqual(await page.tab.locator(one).evaluate((it) => getComputedStyle(it).outlineStyle), "none", `nobody sees where the keyboard is: ${one}`);
      await page.tab.keyboard.press("Enter");
      if (one.includes("compare") || one.includes("try")) await page.read();
    }
    assert.ok(await page.source.isVisible());
    assert.equal(await page.tab.locator('[data-step][aria-pressed="true"]').count(), 1);
    await page.end();
  },

  async "it can be read in every size, light and dark"({ browser, url, name }) {
    mkdirSync(here("scratch"), { recursive: true });
    for (const size of SIZES) {
      for (const colorScheme of ["light", "dark"]) {
        const page = await open(browser, url, { size, colorScheme });
        const fits = async (what) => {
          const seen = await page.tab.evaluate(look);
          assert.ok(seen.wide <= 0, `${seen.wide} px too wide, ${size} ${what}`);
          assert.ok(seen.contrast[0] >= 4.5, `contrast ${seen.contrast}, ${size} ${colorScheme} ${what}`);
          assert.ok(seen.small >= 12, `letters of ${seen.small} px, ${size} ${what}`);
          await page.tab.screenshot({ path: here(`scratch/past-us-${name}-${size[0]}-${colorScheme}-${what}.png`), fullPage: true });
        };
        await fits("1-open");
        for (const [at, one] of ["recorded", "twice", "harmless"].entries()) {
          await page.press(`[data-try="${one}"]`);
          await fits(`${at + 2}-${one}`);
        }
        assert.deepEqual(page.wrong, []);
        await page.end();
      }
    }
  },
};

/** In the page, without what is in the frames: how much too wide it is, the weakest contrast of a text, and the smallest letters. */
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

/** The reasons that `compare` can give, by their list in the product. */
function reasonsOf(types) {
  const names = (kind) => [...types.match(new RegExp(`^pub enum ${kind} \\{\\n(.*?)^\\}`, "ms"))[1].matchAll(/^ {4}([A-Z]\w+),$/gm)].map((found) => found[1]);
  return Object.fromEntries(["Look", "Gap", "Fault"].map((kind) => [kind, names(kind)]));
}

const shown = said("shown"), reasons = reasonsOf(readFileSync(here("../../crates/updates/src/compare/types.rs"), "utf8"));
/** Both browsers at the same time: each has its own server, and most of a test is waiting for the browser. */
const results = await Promise.all((process.env.BROWSERS ?? "chromium firefox").split(" ").map(async (name) => {
  const browser = await BROWSERS[name]();
  const server = await serve();
  let failed = 0;
  for (const [title, test] of Object.entries(TESTS)) {
    if (process.env.ONLY && !title.includes(process.env.ONLY)) continue;
    try {
      await test({ browser, url: server.url, name, shown, reasons });
      console.log(`ok      ${name}: ${title}`);
    } catch (error) {
      failed += 1;
      console.log(`FAILED  ${name}: ${title}\n        ${String(error.stack).split("\n").slice(0, 6).join("\n        ")}`);
    }
  }
  server.end();
  await browser.close();
  return failed;
}));
const failed = results.reduce((all, one) => all + one, 0);
console.log(failed ? `${failed} failed` : "all passed");
process.exitCode = failed ? 1 : 0;
