// Does the browser's "back" lead to the app again? The real router and our real page around the app: `npm run back`.
//
// On the way back our page is loaded anew, because it is `no-store`, and it has a new random address for its frame. But a browser
// gives the frame the address that it had before. Firefox does it always. Chromium does it when its back/forward cache doesn't have
// the page any more, and Playwright switches that cache off.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const page = (name) => `<!doctype html><title>app</title><a href="/tasks">Tasks</a><h1>${name} of the app</h1>`;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** Each way leaves our page around the app by a link in our own bar. `from` and `to` are the addresses before and after it. */
const WAYS = {
  "to my wishes": { person: "pupil-1", from: "app", link: (host) => `http://manage.${host}/`, to: (host) => `http://manage.${host}/` },
  "to the normal app": { person: "pupil-2", from: "app", link: () => "/normal", to: (host) => `http://app.${host}/normal` },
  "to the question after a yes": { person: "pupil-3", from: "try", link: (host) => `http://manage.${host}/trial/yes`, to: (host) => `http://manage.${host}/trial/yes` },
};

/** What a person sees in the frame. It waits for the app, but not for ever. */
async function inTheFrame(tab) {
  let [text, address] = ["", "no frame"];
  for (let look = 0; look < 30 && !text.includes("of the app"); look += 1) {
    await pause(100);
    const frame = tab.frames().find((one) => one.parentFrame());
    address = frame?.url() ?? "no frame";
    text = (await frame?.evaluate(() => document.body?.innerText).catch(() => "")) ?? "";
  }
  return { text: text.replace(/\s+/g, " ").trim(), address };
}

async function goesBack(browser, stage, name, way) {
  const { person, from, link, to } = WAYS[way];
  const context = await browser.newContext({ viewport: { width: 1280, height: 600 } });
  const tab = await context.newPage();
  tab.setDefaultTimeout(8_000);
  await tab.goto(`http://app.${stage.host}/`);
  await tab.locator(`form[action="/sign-in"] [value="${person}"]`).click();
  await tab.waitForSelector("iframe");
  if (from !== "app") await tab.goto(`http://${from}.${stage.host}/`);
  await tab.frameLocator("iframe").getByRole("link", { name: "Tasks" }).click();
  await tab.frameLocator("iframe").getByRole("heading", { name: "Tasks of the app" }).waitFor();

  await tab.locator(`header a[href="${link(stage.host)}"]`).first().click();
  await tab.waitForURL(to(stage.host));
  await tab.goBack();
  await tab.waitForURL(`http://${from}.${stage.host}/`);
  const seen = await inTheFrame(tab);
  await tab.screenshot({ path: fileURLToPath(new URL(`scratch/back-${name}-${way.replaceAll(" ", "-")}.png`, import.meta.url)) });
  await context.close();
  return { way, ...seen };
}

/** Somebody else sits down at the same computer, and presses "back" until they are where the first person was. */
async function afterAnotherPerson(browser, stage) {
  const tab = await (await browser.newContext()).newPage();
  tab.setDefaultTimeout(8_000);
  const signIn = (person) => tab.locator(`form[action="/sign-in"] [value="${person}"]`).click();
  const shows = (heading) => tab.frameLocator("iframe").getByRole("heading", { name: heading }).waitFor();
  await tab.goto(`http://app.${stage.host}/`);
  await signIn("pupil-1");
  await tab.frameLocator("iframe").getByRole("link", { name: "Tasks" }).click();
  await shows("Tasks of the app");
  await tab.locator('form[action="/sign-out"] button').click();
  await signIn("parent-1");
  await shows("Home of the app");
  await tab.goBack();
  await tab.goBack();
  // Not the app of the first person, not nothing, and not an error page of the browser: `frame-stage` marks every page of ours.
  const right = await tab.frameLocator("iframe").locator("#ours").waitFor({ timeout: 3_000 }).then(() => true, () => false);
  const seen = await inTheFrame(tab);
  await tab.context().close();
  return { way: "to another person's app, twice", ...seen, right };
}

async function visit(name) {
  const browser = await BROWSERS[name]();
  const stage = await startStage({ name: "localhost" });
  await stage.page("/", page("Home"));
  await stage.page("/tasks", page("Tasks"));
  await stage.ask({ do: "move", person: "pupil-2", version: "steps" });
  await stage.ask({ do: "try", person: "pupil-3", version: "steps" });
  const ways = Object.keys(WAYS).map((way) => goesBack(browser, stage, name, way));
  const ends = await Promise.all([...ways, afterAnotherPerson(browser, stage)]);
  for (const one of ends) {
    one.right ??= one.text.includes("of the app");
    console.log(`${one.right ? "    ok  " : "FAILED  "}${name} ${browser.version()}, ${one.way} and back: "${one.text}" at ${one.address}`);
  }
  await browser.close();
  stage.end();
  const lost = ends.filter(({ right }) => !right).map(({ way }) => way);
  assert.deepEqual(lost, [], `${name}: after "back" the frame doesn't have the app`);
}

mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
const build = process.env.BUILT
  ? { status: 0 }
  : spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 60_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 6).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
