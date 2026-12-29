// The real outer page (W1-16) in real browsers: `npm run ours`.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync } from "node:fs";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const FORM = `<!doctype html><title>app</title><p>app</p>
<form method="post" action="/save"><input type="hidden" name="_form_id" value="FORM_ID"><input name="text" value="hello"><button>Save</button></form>`;

// The owner's page is open, and in another tab somebody signs out or chooses another person. Our policy
// stops a form on its way to `app`, so each button has to say it on a page of its own.
async function ended(context, stage, chooses) {
  const manage = `http://manage.${stage.host}`;
  const [open, other] = [await context.newPage(), await context.newPage()];
  for (const tab of [open, other]) tab.setDefaultTimeout(5_000);
  const signIn = (person) => other.locator(`form[action="/sign-in"] [value="${person}"]`).click();
  await other.goto(`http://app.${stage.host}/`);
  await signIn("pupil-1");
  await other.waitForSelector("iframe");
  await open.goto(`${manage}/updates`);
  await open.locator('input[name="release"]').fill("release-2");
  await other.locator('form[action="/sign-out"] button').click();
  await other.waitForSelector('form[action="/sign-in"]');
  if (chooses) {
    await signIn(chooses);
    await other.waitForSelector("iframe");
  }
  await open.getByRole("button", { name: "Begin" }).click();
  await open.getByRole("heading", { name: "not signed in here any more" }).waitFor();
  assert.equal(open.url(), `${manage}/updates/begin`);
  await open.screenshot({ path: new URL(`scratch/ended-${chooses ?? "nobody"}.png`, import.meta.url).pathname });
  await open.getByRole("link").click();
  if (chooses) await open.waitForURL(`${manage}/`);
  else await open.waitForSelector('form[action="/sign-in"]');
  await open.close();
  if (chooses) {
    await other.locator('form[action="/sign-out"] button').click();
    await other.waitForSelector('form[action="/sign-in"]');
  }
  await other.close();
}

async function visit(name) {
  const browser = await BROWSERS[name]();
  const stage = await startStage({ name: "localhost" });
  await stage.page("/", FORM);
  await stage.page("/save", "<!doctype html><p>saved</p>");
  await stage.ask({ do: "try", person: "pupil-1", version: "steps" });
  const context = await browser.newContext();
  const tab = await context.newPage();
  const wrong = [];
  // A policy of ours that stops a part of our own page says so here. No page asks for the icon, only
  // the browser does. And the app's page here has no script: what Chromium blocks in its frame is Playwright's own.
  const fine = (text) => text.includes("/favicon.ico") || /^Blocked script execution in 'http:\/\/\w{32}\.localhost:/.test(text);
  tab.on("console", (line) => line.type() === "error" && !fine(line.text()) && wrong.push(line.text()));
  const app = `http://app.${stage.host}/`;
  const opened = await tab.goto(app);
  assert.notEqual(opened.status(), 501, "the page is not built yet");

  const inside = async () => {
    const frame = await (await tab.waitForSelector("iframe")).contentFrame();
    await frame.waitForSelector("p");
    return frame;
  };
  const people = tab.locator('form[action="/sign-in"]');
  assert.match(await people.textContent(), /<script>steal\(\)<\/script>/);
  await people.locator('[name="person"]').first().waitFor();
  if (await people.locator("select").count()) await people.locator("select").selectOption("pupil-1");
  else await people.locator('[value="pupil-1"]').click();
  const signIn = people.locator('button:not([name="person"])');
  if (await signIn.count()) await signIn.first().click();

  const frame = await inside();
  assert.equal(await frame.textContent("p"), "app");
  assert.equal(tab.url(), app);
  await tab.screenshot({ path: new URL(`scratch/ours-${name}.png`, import.meta.url).pathname });
  await frame.click("button");
  await frame.waitForSelector("text=saved");
  const saves = (await stage.ask({ do: "sent" })).filter((one) => one.method === "Post");
  assert.deepEqual(saves.map((one) => one.path), ["/save"]);

  // To another site and back with a code, and our cookies have to come along.
  const trial = `http://try.${stage.host}/`;
  await tab.click(`a[href="${trial}"]`);
  await tab.waitForURL(trial);
  await inside();
  assert.equal(await tab.locator(`a[href^="http://manage.${stage.host}/trial/"]`).count(), 2);
  await tab.screenshot({ path: new URL(`scratch/trial-${name}.png`, import.meta.url).pathname });

  await tab.goto(app);
  await inside();
  await tab.click('form[action="/sign-out"] button');
  await tab.waitForSelector('form[action="/sign-in"]');
  await tab.goto(trial);
  assert.equal(tab.url(), app);
  for (const chooses of [undefined, "pupil-2"]) await ended(context, stage, chooses);
  assert.deepEqual(wrong, []);
  await browser.close();
  stage.end();
  console.log(`${name} ${browser.version()}: sign-in, frame, save, trial and sign-out work, and a button without a session says so`);
}

mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 60_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 6).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
