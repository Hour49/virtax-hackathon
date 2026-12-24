// A machine that still starts, in the frame of the real outer page: `npm run starting`. The page comes back to the app
// by itself, and the answer to a form never loads again.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const FORM = `<!doctype html><title>app</title><p id="app">app</p>
<form method="post" action="/save"><input type="hidden" name="_form_id" value="FORM_ID"><input name="text" value="hello"><button>Save</button></form>`;
const STARTS = "The app is starting";

async function visit(name) {
  const browser = await BROWSERS[name]();
  const stage = await startStage({ name: "localhost" });
  await stage.page("/", FORM);
  const context = await browser.newContext();
  const app = `http://app.${stage.host}/`;
  const picture = (what) => new URL(`scratch/starting-${what}-${name}.png`, import.meta.url).pathname;
  const starts = (requests) => stage.ask({ do: "starts", requests });
  const waited = () => stage.seen.filter((one) => one.path === "/" && one.status === 503).length;
  const inside = async (tab) => (await tab.waitForSelector("iframe")).contentFrame();

  // The machine is there at the third request. Nobody touches the page.
  const tab = await context.newPage();
  await tab.goto(app);
  await starts(2);
  await tab.locator('form[action="/sign-in"] [value="pupil-1"]').click();
  let frame = await inside(tab);
  await frame.getByRole("heading", { name: STARTS }).waitFor();
  await frame.getByText("This page looks again by itself.").waitFor();
  await tab.screenshot({ path: picture("page") });
  await frame.waitForSelector("#app");
  assert.equal(waited(), 2);
  assert.equal(tab.url(), app);

  // Now a form. A second tab says when a page that loads itself again would have done it.
  await starts(1);
  await frame.click("button");
  await frame.getByRole("heading", { name: STARTS }).waitFor();
  assert.equal(await frame.locator("textarea").inputValue(), "hello");
  await starts(2);
  const other = await context.newPage();
  await other.goto(app);
  await (await inside(other)).waitForSelector("#app");
  assert.equal(waited(), 4);
  frame = await inside(tab);
  assert.equal(await frame.locator("textarea").inputValue(), "hello", "what they typed is gone");
  assert.equal(await frame.getByText("looks again by itself").count(), 0);
  await tab.screenshot({ path: picture("form") });
  assert.equal(stage.seen.filter((one) => one.method === "POST" && one.path === "/save").length, 1);
  assert.equal((await stage.ask({ do: "sent" })).filter((one) => one.method === "Post").length, 0);

  await browser.close();
  stage.end();
  console.log(`${name} ${browser.version()}: the page of a machine that starts comes back to the app by itself, and the answer to a form stays`);
}

mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 90_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.stack).split("\n").slice(0, 8).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
