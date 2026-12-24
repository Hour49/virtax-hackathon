// Our page about slow data loads itself again with the header `Refresh`, and the app's frame is a closed one:
// `npm run slow`. No Rust test can see whether a browser does it there. It needs a build, like `ours.js`.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { BROWSERS } from "./browsers.js";
import { startStage } from "./stage.js";

const LIST = "/list?class=7a";
const html = (text) => `<!doctype html><title>app</title><p>${text}</p>`;

async function visit(name) {
  const browser = await BROWSERS[name]();
  const stage = await startStage({ name: "localhost" });
  await stage.page("/", `${html("start")}<a href="${LIST}">list</a>`);
  // What the class app says when it hears "refused".
  await stage.page(LIST, html("no access"), { status: 403 });
  const tab = await (await browser.newContext()).newPage();
  tab.setDefaultTimeout(10_000);
  const frame = tab.frameLocator("iframe");
  // The router's answers for this address, with the time when the browser had them.
  const answers = [];
  tab.on("response", (answer) => {
    const { pathname, search, host } = new URL(answer.url());
    if (pathname + search === LIST) answers.push({ host, status: answer.status(), refresh: answer.headers().refresh, at: Date.now() });
  });
  const come = async (count) => {
    const end = Date.now() + 10_000;
    while (answers.length < count) {
      assert.ok(Date.now() < end, `${name}: only ${answers.length} of ${count} answers came`);
      await tab.waitForTimeout(50);
    }
  };
  const seconds = (one, other) => ((other.at - one.at) / 1000).toFixed(1);

  await tab.goto(`http://app.${stage.host}/`);
  await tab.locator('form[action="/sign-in"] [value="pupil-1"]').click();

  // The stall goes on: one more look, and then it stands still.
  await stage.ask({ do: "slow", does: true });
  await frame.locator("a").click();
  await come(2);
  await tab.waitForTimeout(5_000); // more than twice the time after which it loaded again
  assert.deepEqual(answers.map(({ status, refresh }) => [status, refresh]), [[503, "2"], [503, undefined]]);
  assert.equal(answers[0].host, answers[1].host);
  assert.equal(await frame.locator("#ours").textContent(), "SlowData");
  const again = seconds(...answers);

  // The stall is over before the second look: the page is there, and nobody clicked.
  await stage.ask({ do: "slow", does: false });
  await stage.page(LIST, html("homework"));
  await tab.goto(`http://app.${stage.host}/`);
  await stage.ask({ do: "slow", does: true });
  await stage.page(LIST, html("no access"), { status: 403 });
  answers.length = 0;
  await frame.locator("a").click();
  await come(1);
  await stage.ask({ do: "slow", does: false });
  await stage.page(LIST, html("homework"));
  await frame.getByText("homework").waitFor();
  assert.deepEqual(answers.map(({ status }) => status), [503, 200]);

  console.log(`${name} ${browser.version()}: loaded again by itself after ${again} s and after ${seconds(...answers)} s, and only once`);
  await browser.close();
  stage.end();
}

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
