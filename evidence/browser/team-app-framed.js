// The team app in a frame of another address, as Wishtree shows every app, with normal motion: from the board to other pages and back.
//
//   guests/team-app/test --serve              # or guests/team-app-v2/test --serve; it prints an address with /__dev
//   node team-app-framed.js http://127.0.0.1:PORT
//
// Until 28 December 2026 the app had `@view-transition { navigation: auto; }`. In a frame, the first click on the board ended the tab
// in Chromium 159.0.8154.6, the one of Playwright 1.65.2 ("Target crashed"). Exit code 1 if a tab ends, or a page doesn't come.
import http from "node:http";
import { chromium } from "playwright-core";

const base = process.argv[2]?.replace(/\/(__dev)?$/, "");
if (!base) throw new Error("usage: node team-app-framed.js http://127.0.0.1:PORT");
const outer = http.createServer((_, answer) => {
  answer.setHeader("Content-Type", "text/html");
  answer.end(`<!doctype html><iframe style="width:1200px;height:800px" src="${base}/board?project=4"></iframe>`);
});
await new Promise((done) => outer.listen(0, "127.0.0.1", done));
const browser = await chromium.launch();
const context = await browser.newContext({ reducedMotion: "no-preference", viewport: { width: 1280, height: 860 } });
context.setDefaultTimeout(10_000);
const page = await context.newPage();
let step = "sign in";
page.on("crash", () => console.log(`the tab ended at: ${step}`));
try {
  await page.goto(`${base}/__dev/as/emeka-strand`);
  await page.goto(`http://127.0.0.1:${outer.address().port}/`);
  const app = page.frameLocator("iframe");
  const comes = (heading) => app.getByRole("heading", { level: 1, name: heading, exact: true }).waitFor();
  const follows = async (link, heading) => {
    step = `${link}, to ${heading}`;
    await app.getByRole("link", { name: link, exact: true }).click();
    await comes(heading);
  };
  for (let round = 1; round <= 3; round++) {
    const title = `Hang the lamps ${Date.now()}`;
    await comes("Harbour plan");
    await follows("New task", "New task");
    step = "add a task";
    await app.getByLabel("Title").fill(title);
    await app.getByRole("button", { name: "Add task" }).click();
    await comes("Harbour plan");
    await follows(title, title);
    await follows("Harbour plan", "Harbour plan");
    await follows("Activity", "Activity");
    await follows("Projects", "Projects");
    await follows("Harbour plan", "Harbour plan");
  }
  console.log(`passed: 3 rounds in a frame, Chromium ${browser.version()}`);
} catch (error) {
  console.log(`FAILED at: ${step}, Chromium ${browser.version()}: ${String(error).split("\n")[0]}`);
  process.exitCode = 1;
} finally {
  await browser.close();
  outer.close();
}
