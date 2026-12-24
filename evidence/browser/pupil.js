// A teacher opens a page with a pupil's text in it, in Chromium and Firefox: `node pupil.js HOST PERSON`.
// evidence/attacks/offline/pupil_text.rs starts it at the real `control` and looks into the database afterwards.
// So this only clicks, and says which browsers they were.
import { BROWSERS } from "./browsers.js";

const [host, person] = process.argv.slice(2);

async function look(name) {
  const browser = await BROWSERS[name]();
  const tab = await (await browser.newContext()).newPage();
  tab.setDefaultTimeout(20_000);
  await tab.goto(`http://app.${host}/`);
  // Until everything in the frame is loaded, also the picture that isn't there.
  await tab.locator(`form[action="/sign-in"] [value="${person}"]`).click();
  await tab.waitForLoadState("load");
  const frame = tab.frameLocator("iframe");
  await frame.locator("#link").click({ noWaitAfter: true });
  // What the link started is over when the next page is there.
  await frame.locator("#next").click({ noWaitAfter: true });
  await frame.locator("#work-4-pupil-1").waitFor();
  await frame.locator("#send").click({ noWaitAfter: true });
  await frame.locator("#saved").waitFor();
  const version = browser.version();
  await browser.close();
  return [name, version];
}

setTimeout(() => {
  console.error("gave up: a page did not come");
  process.exit(1);
}, 90_000).unref();
const done = await Promise.allSettled(Object.keys(BROWSERS).map(look));
const failed = done.filter((one) => one.status === "rejected");
for (const one of failed) console.error(String(one.reason.message).split("\n").slice(0, 8).join("\n"));
if (failed.length) process.exit(1);
console.log(JSON.stringify(Object.fromEntries(done.map((one) => one.value))));
