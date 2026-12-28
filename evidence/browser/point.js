// Can somebody click on a place in the app, although no page in a frame has a script? `node point.js [chromium|firefox]`
// (spec 12, part 2b).
//
// A trial before anything of it is built: the browsers are real, and our page, our server and the app are stand-ins. The second
// frame shows a copy in which each known name is a link of ours. Whatever must not happen is also tried without its protection:
// if nothing happens then either, it says nothing.
import { once } from "node:events";
import { mkdirSync } from "node:fs";
import http from "node:http";
import { BROWSERS } from "./browsers.js";

const NAMES = ["Assignments", "Messages", "Deadline", "Work", "Send message"];
const [APP, POINT] = ["a".repeat(32), "b".repeat(32)];
const STYLE = "h1{color:rgb(1,2,3)}.list a{color:rgb(4,5,6);text-decoration:none}.meta{font-size:13px}td,th{padding:8px}";
const REFRESH = `<meta http-equiv="refresh" content="0; url=/place/3">`;
const MARK = ".around{color:inherit;text-decoration:none}.place{outline:2px dashed rgb(11,87,194);outline-offset:3px;cursor:pointer}.here{outline:4px solid rgb(11,87,194);scroll-margin:5rem}";

/** What our server would write. `here`: the number of the name that was clicked. `more`: what it should have left behind. */
function copy(here, more = "") {
  // `around`: it stands around a text that was no link, so it takes the look of that text.
  const link = (number, text, around = " around") => `<a class="place${around}${here === number ? " here" : ""}"${here === number ? ' id="here"' : ""} href="/place/${number}#here">${text}</a>`;
  return `<!doctype html><meta charset="utf-8"><title>copy</title><style>${STYLE}${MARK}</style>
<h1 id="heading">${link(0, "Assignments")}</h1><p class="list"><span id="link">${link(1, "Messages", "")}</span></p>
<h2 id="title">Compare two leaves</h2><p id="message">Dear Ana Mara, call me on 0700 000 000</p><a id="unnamed">Compare two leaves</a>
<table><tr><th id="column">${link(3, "Work")}</th></tr><tr><td>My text</td></tr></table>
<div style="height:1500px"></div><p class="meta" id="deadline">${link(2, "Deadline: 30 Dec 2026, 16:00")}</p>${more}`;
}

async function front() {
  const asked = [];
  let [shows, chosen, codes] = [{}, null, new Set()];
  const server = http.createServer((request, response) => {
    const label = request.headers.host.split(".")[0];
    const path = request.url;
    const at = (name) => `http://${name}.localhost:${server.address().port}`;
    asked.push(`${label} ${request.method} ${path}`);
    const answer = (html, policy, status = 200) => {
      response.writeHead(status, { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", ...(policy && { "content-security-policy": policy }) });
      response.end(html);
    };
    if (label === "app" && path === "/") {
      const frames = shows.frames ?? `${at(APP)} ${at(POINT)}`;
      answer(`<!doctype html><title>ours</title><style nonce="n">iframe{width:700px;height:400px;border:0}[hidden]{display:none}</style>
<iframe id="app" sandbox="allow-forms allow-same-origin" src="${at(APP)}/"></iframe><iframe id="point" hidden sandbox="allow-same-origin"></iframe><p id="line"></p>
<script nonce="n">const point=document.getElementById("point"),line=document.getElementById("line");window.loads=0;
point.addEventListener("load",async()=>{const said=await(await fetch("/wish")).text();line.textContent=said;window.loads+=1});
window.show=(address)=>{point.hidden=false;point.src=address}</script>`,
      `default-src 'none'; script-src 'nonce-n'; connect-src 'self'; style-src 'nonce-n'; frame-src ${frames}; form-action 'self'; base-uri 'none'; frame-ancestors 'none'`);
    } else if (label === "app" && path === "/wish") {
      answer(chosen === null ? "" : `At "${NAMES[chosen]}"`, "default-src 'none'; frame-ancestors 'none'");
    } else if (label === APP) {
      answer(`<!doctype html><style>${STYLE}</style><h1>Assignments</h1><form><input id="typed"></form>`);
    } else if (label === POINT) {
      const policy = `default-src 'none'; ${shows.scripts ? "script-src 'unsafe-inline'; " : ""}style-src 'unsafe-inline'; form-action 'none'; base-uri 'none'; frame-ancestors ${at("app")}; sandbox allow-same-origin${shows.scripts ? " allow-scripts" : ""}`;
      const [, code] = path.match(/^\/_enter\?code=(\w+)$/) ?? [];
      const [, number] = path.match(/^\/place\/(\d+)$/) ?? [];
      if (code && codes.delete(code)) answer(copy(null, shows.more), policy);
      else if (number && NAMES[number]) (chosen = Number(number)), answer(copy(chosen), policy);
      else answer("<p>We don't know a name for this place.</p>", policy, 404);
    } else {
      answer("<p>elsewhere</p>");
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const at = (name) => `http://${name}.localhost:${server.address().port}`;
  let number = 0;
  return {
    asked,
    ours: `${at("app")}/`,
    elsewhere: `${at("c".repeat(32))}/`,
    set: (next = {}) => { [shows, chosen, codes] = [next, null, new Set()]; asked.length = 0; },
    enter: () => { const code = `code${(number += 1)}`; codes.add(code); return `${at(POINT)}/_enter?code=${code}`; },
    chosen: () => chosen,
    end: () => (server.closeAllConnections(), server.close()),
  };
}

const rows = [];
async function visit(name) {
  const [browser, stage] = [await BROWSERS[name](), await front()];
  const context = await browser.newContext({ viewport: { width: 900, height: 1000 } });
  const row = (what, is, expected) => {
    const ok = JSON.stringify(is) === JSON.stringify(expected);
    rows.push(ok);
    console.log(`${ok ? "ok " : "NOT"} ${name}: ${what}: ${JSON.stringify(is)}${ok ? "" : `, expected ${JSON.stringify(expected)}`}`);
  };
  const open = async (shows) => {
    stage.set(shows);
    const tab = await context.newPage();
    tab.setDefaultTimeout(5_000);
    await tab.goto(stage.ours);
    return tab;
  };
  /** Until our page has heard that the frame loaded something, and has asked our server. */
  const heard = (tab, count) => tab.waitForFunction((count) => window.loads >= count, count);
  const loads = (tab) => tab.evaluate(() => window.loads);
  const points = async (tab, address = stage.enter()) => {
    const before = await loads(tab);
    await tab.evaluate((address) => window.show(address), address);
    await heard(tab, before + 1);
    return tab.frameLocator("#point");
  };

  let tab = await open();
  await tab.frameLocator("#app").locator("#typed").fill("not sent yet");
  let inside = await points(tab);
  const color = (where) => inside.locator(where).evaluate((one) => getComputedStyle(one).color);
  row("the text of a heading and of a link keeps its colour", [await color("#heading a"), await color("#link a")], ["rgb(1, 2, 3)", "rgb(4, 5, 6)"]);
  row("it begins at its top", await inside.locator("body").evaluate(() => scrollY), 0);
  for (const [id, number] of [["#heading a", 0], ["#link a", 1], ["#column a", 3], ["#deadline a", 2]]) {
    const before = await loads(tab);
    await inside.locator(id).click();
    await heard(tab, before + 1);
    row(`a click on ${id}`, [stage.chosen(), await tab.locator("#line").textContent()], [number, `At "${NAMES[number]}"`]);
    const ring = await inside.locator(".here").evaluate((one) => ({ text: one.textContent, seen: one.getBoundingClientRect().top >= 7 && one.getBoundingClientRect().bottom <= innerHeight }));
    row("the ring is around it and can be seen", [ring.text.startsWith(NAMES[number]), ring.seen], [true, true]);
  }
  const before = [stage.asked.length, await loads(tab)];
  await inside.locator("body").evaluate(() => scrollTo(0, 0));
  for (const id of ["#title", "#message", "#unnamed"]) await inside.locator(id).click();
  await tab.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  row("a click on a title, a message or another link does nothing", [stage.asked.length, await loads(tab)], before);
  await tab.keyboard.press("Tab");
  row("what was typed in the app is still there", await tab.frameLocator("#app").locator("#typed").inputValue(), "not sent yet");
  mkdirSync(new URL("scratch", import.meta.url), { recursive: true });
  await tab.screenshot({ path: new URL(`scratch/point-${name}.png`, import.meta.url).pathname });
  // The same address, with a new code. The old one is used up.
  const used = stage.enter();
  await points(tab, used);
  inside = await points(tab);
  row("somebody can point again without a new page", await inside.locator("#heading").count(), 1);
  inside = await points(tab, `${used}`);
  row("a code works once", [await inside.locator("#heading").count(), await inside.locator("p").textContent()], [0, "We don't know a name for this place."]);
  await tab.close();

  // With the keyboard only.
  tab = await open();
  inside = await points(tab);
  await inside.locator("#heading a").focus();
  await tab.keyboard.press("Tab");
  await tab.keyboard.press("Enter");
  await heard(tab, 2);
  row("Tab and Enter choose the second name", stage.chosen(), 1);
  await tab.close();

  // The second frame goes nowhere else. With a star it would.
  for (const [frames, expected] of [[undefined, false], ["*", true]]) {
    tab = await open({ frames });
    const got = context.waitForEvent("requestfinished", { predicate: (one) => one.url() === stage.elsewhere, timeout: 1_500 }).then(() => true, () => false);
    await tab.evaluate((address) => window.show(address), stage.elsewhere);
    row(`another address in this frame, frame-src ${frames ?? "with our two"}`, await got, expected);
    await tab.close();
  }

  // If our server left something of the app in the copy: does it run, or choose a place by itself?
  const hostile = `<script>location="/place/3"</script><img src=x onerror="location='/place/3'">`;
  for (const [what, shows, expected] of [
    ["a script of theirs, if it came along", { more: hostile }, null],
    ["a refresh of theirs, if it came along", { more: REFRESH }, null],
  ]) {
    tab = await open(shows);
    await points(tab);
    await tab.waitForTimeout(1_500);
    row(`${what}, chooses a place`, stage.chosen(), expected);
    await tab.close();
  }
  // The same two with both walls away, or the rows above say nothing.
  for (const [what, more] of [["script", hostile], ["refresh", REFRESH]]) {
    tab = await open({ more, scripts: true });
    await tab.evaluate(() => document.getElementById("point").setAttribute("sandbox", "allow-same-origin allow-scripts"));
    await points(tab);
    await tab.waitForTimeout(1_500);
    row(`the same ${what} without the policy and the sandbox chooses a place`, stage.chosen(), 3);
    await tab.close();
  }
  console.log(`${name} ${browser.version()}`);
  await browser.close();
  stage.end();
}

const only = process.argv[2];
for (const name of Object.keys(BROWSERS).filter((name) => !only || name === only)) {
  await visit(name).catch((error) => {
    rows.push(false);
    console.error(`NOT ${name}: ${String(error.message).split("\n").slice(0, 5).join("\n")}`);
  });
}
console.log(`${rows.filter(Boolean).length} of ${rows.length} rows as expected`);
process.exit(rows.every(Boolean) ? 0 : 1);
