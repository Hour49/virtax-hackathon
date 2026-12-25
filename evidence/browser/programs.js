// The programs of our live runs and of the film, as they are, at the real router and the real outer page: `npm run programs`.
// The app has no scripts, so its frame may run none (docs/specs/03-router.md). What Playwright does there is not the app's:
// it can read and click, scroll, and load the page again. Two things are different in Chromium 159: code that waits in there for a
// timer or an animation frame never comes back, and after `evaluate` on an element in there each next page is an error on the console
// ("Blocked script execution"). So a program that fails on such errors, as person.js does, must not do that.
// The pages of the app are stand-ins, and nothing here is virtax. It needs a build, like `ours.js`.
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { chromium } from "playwright-core";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const here = (path) => new URL(path, import.meta.url).pathname;
const folder = mkdtempSync(join(tmpdir(), "programs-"));
const menu = (...more) => `<nav aria-label="Main"><a href="/">Home</a> <a href="/assignments">Assignments</a> <a href="/messages">Messages</a> ${more.join(" ")}</nav>`;
const html = (heading, body = "", ...more) => `<!doctype html><meta charset="utf-8"><title>app</title>${menu(...more)}<h1>${heading}</h1>${body}`;
const MINE = "Grüße from a real browser: 4 &lt; 5 &amp; 6 &gt; 5";
const one = (label, tag = "select") => `<label for="${label}">${label}</label><${tag} id="${label}" name="${label}">${tag === "select" ? "<option>-<option>one" : ""}</${tag}>`;
const FORM = `<form method="post" action="/sent"><input type="hidden" name="_form_id" value="FORM_ID">${one("Recipient")}${one("Pupil")}${one("Message", "textarea")}<button>Send message</button></form>`;

/** Every line that it says, until it ends or `until` stands in one. */
async function says(command, words, { until, env } = {}) {
  const child = spawn(command, words, { env: { ...process.env, ...env }, stdio: ["pipe", "pipe", "pipe"], detached: true });
  const lines = [];
  const over = new Promise((done) => {
    for (const from of [child.stdout, child.stderr]) createInterface({ input: from }).on("line", (line) => (lines.push(line), until && line.includes(until) && done()));
    child.on("close", done);
  });
  await over;
  const code = child.exitCode;
  if (code === null) process.kill(-child.pid, "SIGKILL");
  return { code, said: lines.join("\n") };
}

async function person(stage, app) {
  for (const step of ["saves", "sees"]) {
    await stage.page("/", html("Hello"));
    await stage.page("/assignments", html("Assignments"));
    await stage.page("/messages", html("Messages", step === "saves" ? FORM : `<p>${MINE}</p>`));
    await stage.page("/sent", html("Messages", `<p>${MINE}</p>`));
    const { code, said } = await says("node", [here("person.js"), app, folder, step]);
    assert.equal(code, 0, `person.js ${step}: ${said}`);
  }
}

/** Everybody comes, two of them while their machine still starts, and three load the tab again that they have open. Then it asks us. */
async function people(stage, app, kind) {
  await stage.page("/", html("Hello, whoever you are"));
  await stage.ask({ do: "starts", requests: 2 });
  const { said } = await says("node", [here("../golden-1/people.js"), app, "A wish", "Hello", folder, kind], { until: "@ before", env: { TEACHER: "teacher-1" } });
  assert.match(said, /^@ before$/m, `people.js in ${kind}: ${said}`);
  assert.match(said, /"The app is starting" in the frame, loaded again/, said);
  assert.doesNotMatch(said, /FAILED/, said);
}

/** Its browser has a port and a profile, as in demo/record/lib.sh, but no screen. CHROME: the program that the film uses. */
async function pages(stage, app) {
  const profile = join(folder, "profile-one");
  const browser = await chromium.launchPersistentContext(profile, { executablePath: process.env.CHROME, args: ["--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1"] });
  const file = join(profile, "DevToolsActivePort");
  while (!existsSync(file) || !readFileSync(file, "utf8").includes("\n")) await new Promise((done) => setTimeout(done, 50));
  const asks = spawn("node", [here("../../demo/record/pages.mjs"), folder], { env: { ...process.env, PLAYWRIGHT: here(".") }, stdio: ["pipe", "pipe", "inherit"] });
  const answers = createInterface({ input: asks.stdout })[Symbol.asyncIterator]();
  const ask = async (...question) => {
    asks.stdin.write(`${["1", "one", ...question].join("\t")}\n`);
    return (await answers.next()).value;
  };
  try {
    await stage.page("/", html("Hello"));
    const tab = browser.pages()[0];
    await tab.goto(app);
    await tab.locator('form[action="/sign-in"] [value="pupil-1"]').click();
    await tab.frameLocator("iframe").getByRole("heading", { name: "Hello" }).waitFor();
    assert.equal(await tab.locator("iframe").getAttribute("sandbox"), "allow-forms allow-same-origin", "with scripts all of this would prove nothing");
    assert.equal(await ask("shows", "old"), "1 ok yes");
    assert.equal(await ask("shows", "new"), "1 ok no");
    const born = await ask("born");
    assert.match(await ask("where", "iframe"), /^1 ok \d+ \d+$/);
    assert.equal(await ask("scrolls", "iframe"), "1 ok ");
    await stage.page("/", html("Hello", "", '<a href="/upcoming">Upcoming work</a>'));
    await tab.goto(app);
    await tab.frameLocator("iframe").getByText("Upcoming work").waitFor();
    assert.equal(await ask("shows", "new"), "1 ok yes");
    assert.notEqual(await ask("born"), born);
    const seen = JSON.parse((await ask("tells")).replace("1 ok ", ""));
    assert.deepEqual([seen.page, seen.release], ["Hello", "new"]);
    return browser.browser()?.version();
  } finally {
    asks.stdin.end();
    await browser.close();
  }
}

const build = process.env.BUILT ? { status: 0 } : spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: something did not come");
  process.exit(1);
}, 100_000).unref();
let failed = 0;
// One after the other: people.js alone has five tabs.
for (const [what, tries] of [["person.js, saves and sees", person], ["pages.mjs", pages], ...Object.keys(BROWSERS).map((kind) => [`people.js in ${kind}`, (stage, app) => people(stage, app, kind)])]) {
  const stage = await startStage({ name: "localhost" });
  try {
    const more = await tries(stage, `http://app.${stage.host}/`);
    console.log(`    ok  ${what}${more ? ` (Chromium ${more})` : ""}`);
  } catch (error) {
    failed++;
    console.log(`FAILED  ${what}: ${error.message.split("\n").slice(0, 25).join("\n")}`);
  }
  stage.end();
}
rmSync(folder, { recursive: true, force: true });
process.exit(failed ? 1 : 0);
