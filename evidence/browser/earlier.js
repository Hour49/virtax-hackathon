// Our page names the addresses that its frame had before, because "back" leads there (`apps/control/src/frame/back.rs`). What does a
// hostile page gain that knows such an address, and moves its frame there with data in it? The real router and our real page around the
// app: `npm run earlier`.
//
// The app has scripts here, or no page could do this at all. Chromium's `Connection-Allowlist` stops every such move before our policy
// has to, so there everything runs once more without it.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const HOME = "<!doctype html><title>app</title><h1>the app</h1>";
const WAYS = {
  location: "location = to",
  refresh: 'document.head.append(Object.assign(document.createElement("meta"), { httpEquiv: "refresh", content: `0; url=${to}` }))',
  link: 'Object.assign(document.createElement("a"), { href: to }).click()',
};
/** It moves its own frame, and then says that it has tried. */
const hostile = (way, to, number) => `<!doctype html><title>hostile</title><h1>hostile</h1>
<script>const to = "${to}"; ${WAYS[way]}; fetch("/tried?${number}", { keepalive: true });</script>`;

/** One browser of one person, on a stage that everybody shares. */
class Visitor {
  constructor(browser, stage) {
    Object.assign(this, { browser, stage, app: `http://app.${stage.host}/` });
  }
  /** The tabs from before stay open. */
  async takesANewTab() {
    this.context ??= await this.browser.newContext();
    this.context.setDefaultTimeout(15_000);
    this.tab = await this.context.newPage();
  }
  async signsIn(person) {
    if (!this.tab) await this.takesANewTab();
    await this.tab.goto(this.app);
    await this.tab.locator(`form[action="/sign-in"] [value="${person}"]`).click();
    return this.address();
  }
  async signsOut() {
    await this.tab.locator('form[action="/sign-out"] button').click();
    await this.tab.waitForSelector('form[action="/sign-in"]');
  }
  async opens(page) {
    await this.tab.goto(page);
    return this.address();
  }
  /** Where the frame is, once the app is in it. */
  async address() {
    this.frame = await (await this.tab.waitForSelector("iframe")).contentFrame();
    await this.frame.waitForSelector("h1");
    return new URL(this.frame.url()).host;
  }
}

/** What the hostile page knows. `says`: how the router answers there. Without it, no browser may even ask. */
const ADDRESSES = {
  "its own from before": { says: 200, know: (one) => one.signsIn("pupil-1") },
  "of the person who has signed out": {
    says: 403,
    know: async (one) => {
      const before = await one.signsIn("pupil-1");
      await one.signsOut();
      await one.signsIn("pupil-2");
      return before;
    },
  },
  "of their old version": {
    says: 409,
    know: async (one) => {
      await one.stage.ask({ do: "move", person: "pupil-3", version: "steps" });
      const before = await one.signsIn("pupil-3");
      await one.stage.ask({ do: "move", person: "pupil-3", version: "colours" });
      return before;
    },
  },
  "of their trial": {
    know: async (one) => {
      await one.stage.ask({ do: "try", person: "parent-1", version: "steps" });
      await one.signsIn("parent-1");
      return one.opens(`http://try.${one.stage.host}/`);
    },
  },
  "of the normal app": { know: async (one) => (await one.signsIn("pupil-1"), one.opens(`${one.app}normal`)) },
  "of another browser": { know: async (one) => (await one.signsIn("pupil-1"), new Visitor(one.browser, one.stage).signsIn("pupil-1")) },
  "made up, with the data in its name": { know: async (one) => (await one.signsIn("pupil-1"), `${Buffer.from("a secret of Ana!").toString("hex")}.${one.stage.host}`) },
  "our own page": { know: async (one) => (await one.signsIn("pupil-1"), `manage.${one.stage.host}`) },
};

async function attack(browser, protection, change) {
  const stage = await startStage({ name: "localhost", scripts: true, around: () => ({ change }) });
  await stage.page("/", HOME);
  let number = 0;
  const moves = async (one, to, way) => {
    const mine = ++number;
    await stage.page(`/hostile?${mine}`, hostile(way, `http://${to}/heard?${mine}`, mine));
    // A refresh can come late. So each try has a tab of its own, and nothing ends it.
    await one.takesANewTab();
    await one.opens(one.app);
    // The page moves on while it loads, so nobody waits for its end.
    one.frame.evaluate((path) => { location = path; }, `/hostile?${mine}`).catch(() => {});
    await stage.until(({ path }) => path === `/tried?${mine}`);
    return mine;
  };
  const table = await Promise.all(Object.entries(ADDRESSES).map(async ([whose, { know }]) => {
    const one = new Visitor(browser, stage);
    const to = await know(one);
    const tries = [];
    for (const way of Object.keys(WAYS)) tries.push(await moves(one, to, way));
    return [whose, tries];
  }));
  return { stage, protection, table, last: async () => {
    const one = new Visitor(browser, stage);
    const own = await one.signsIn("pupil-2");
    for (const way of Object.keys(WAYS)) {
      const mine = await moves(one, own, way);
      await stage.until(({ path }) => path === `/heard?${mine}`);
    }
  } };
}

async function visit(name) {
  const browser = await BROWSERS[name]();
  const without = (pairs) => pairs.filter(([header]) => header !== "connection-allowlist");
  const runs = [await attack(browser, "as it is")];
  if (name === "chromium") runs.push(await attack(browser, "without Connection-Allowlist", without));
  // "Stopped" is not decided by waiting: once a last one of each way has arrived where it may, the others would have arrived too.
  await runs.at(-1).last();
  const wrong = [];
  for (const { stage, protection, table } of runs) {
    const heard = new Set((await stage.ask({ do: "sent" })).map(({ path }) => path));
    const stopsAll = name === "chromium" && protection === "as it is";
    for (const [whose, tries] of table) {
      const says = stopsAll ? undefined : ADDRESSES[whose].says;
      const found = tries.map((mine) => {
        const path = `/heard?${mine}`;
        return { status: stage.seen.find((one) => one.path === path)?.status, app: heard.has(path) };
      });
      const right = found.every(({ status, app }) => status === says && app === (says === 200));
      const words = found.map(({ status, app }) => (status ? `${status}${app ? ", its own app" : ", no app"}` : "nothing")).join(" | ");
      console.log(`${right ? "    ok  " : "FAILED  "}${name} ${browser.version()}, ${protection}, ${whose}: ${words}`);
      if (!right) wrong.push(`${protection}, ${whose}`);
    }
    stage.end();
  }
  await browser.close();
  assert.deepEqual(wrong, [], `${name}: what came where, by ${Object.keys(WAYS).join(", ")}`);
}

const build = process.env.BUILT
  ? { status: 0 }
  : spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 120_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(visit));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 8).join("\n"));
process.exit(failed.length === 0 ? 0 : 1);
