// What depends on the name behind the random labels: does the app open in our frame, does a plain save
// arrive, can a hostile page lock a person out with cookies, and does a version find what the one
// before it stored?
import { readFileSync } from "node:fs";
import { SETUPS, change, outer } from "./layers.js";
import { startStage } from "./stage.js";

const FORM = `<!doctype html><title>app</title><p>app</p>
<form method="post" action="/save"><input type="hidden" name="_form_id" value="FORM_ID"><input name="text" value="hello"><button>Save</button></form>`;
const KEEPER = readFileSync(new URL("pages/keeper.html", import.meta.url), "utf8");

const rewrite = (name, from, to) => (pairs) => pairs.map(([key, value]) => [key, key === name ? value.replace(from, to) : value]);
/** What the router sends, and what it sent before we tried it in a browser. */
const HEADERS = {
  "as the router sends them": (pairs) => pairs,
  "with SameSite=Strict": rewrite("set-cookie", "SameSite=None; Partitioned", "SameSite=Strict"),
  "with no-referrer": rewrite("referrer-policy", "same-origin", "no-referrer"),
};

const withoutPolicy = change(SETUPS.all.filter((layer) => layer !== "policy"));

/** One tab of one browser, and our page in it. */
class Visit {
  static async start(browser, name, change = (pairs) => pairs) {
    const visit = new Visit();
    visit.stage = await startStage({
      name,
      scripts: true, // the hostile page needs them
      outer: (label, path) => (label === "app" && path === "/" ? outer({ on: SETUPS.all, view: visit.view }) : undefined),
      around: () => ({ change }),
    });
    await visit.stage.page("/", FORM);
    await visit.stage.page("/save", "<!doctype html><p>saved</p>");
    await visit.stage.page("/keeper", KEEPER);
    await visit.stage.page("/worker.js", "", { type: "text/javascript" });
    visit.context = await browser.newContext();
    visit.tab = await visit.context.newPage();
    return visit;
  }
  /** Our page opens a new random address. The answer is what the frame says. */
  async opens() {
    this.view = await this.stage.view("pupil-1");
    this.label = this.view.address.split(".")[0];
    await this.tab.goto(`http://app.${this.stage.host}/`);
    this.frame = this.tab.frame({ name: "app" });
    return this.says();
  }
  async says() {
    const { status } = this.stage.seen.findLast((one) => one.label === this.label) ?? {};
    const text = status === 431 ? "" : await this.frame.evaluate(() => document.querySelector("p")?.textContent ?? "").catch(() => "");
    return `${status} ${text}`.trim();
  }
  async end() {
    await this.context.close();
    this.stage.end();
  }
}

async function save(browser, name, change) {
  const visit = await Visit.start(browser, name, change);
  const row = { opens: await visit.opens() };
  if (row.opens === "200 app") {
    const answered = visit.stage.until((one) => one.method === "POST");
    const shown = visit.tab.waitForEvent("framenavigated");
    await visit.frame.click("button");
    const { headers } = await answered;
    await shown;
    row.origin = headers.origin === `http://${visit.view.address}` ? "its own" : (headers.origin ?? "none");
    const sent = await visit.stage.ask({ do: "sent" });
    row.arrived = sent.filter((one) => one.method === "Post" && one.body.endsWith("&text=hello")).length;
  }
  await visit.end();
  return row;
}

// Where our page counts as another site, Chromium takes only the second and third kind from the app.
const KINDS = ["", "; Secure; SameSite=None", "; Secure; SameSite=None; Partitioned"];

async function lockOut(browser, name) {
  const visit = await Visit.start(browser, name);
  await visit.opens();
  const kept = await visit.frame.evaluate(([domain, kinds]) => {
    for (const [k, kind] of kinds.entries()) {
      document.cookie = `a${k}=é; Domain=${domain}; Path=/${kind}`;
      for (let i = 0; i < 100; i++) document.cookie = `big${k}-${i}=${"x".repeat(3900)}; Domain=${domain}; Path=/${kind}`;
    }
    return document.cookie.length;
  }, [name, KINDS]);
  const next = await visit.opens();
  await visit.end();
  return { kept, "the next address": next };
}

/** A version leaves something in every place. Then the person gets another version. */
async function leftBehind(browser, name, change) {
  const visit = await Visit.start(browser, name, change);
  const keeper = async () => {
    await visit.frame.goto(`http://${visit.view.address}/keeper`);
    return visit.frame;
  };
  await visit.opens();
  const left = await (await keeper()).evaluate((domain) => window.leave(domain), name);
  const same = await (await keeper()).evaluate(() => window.look());
  await visit.stage.ask({ do: "move", person: "pupil-1", version: "steps" });
  await visit.opens();
  const next = await (await keeper()).evaluate(() => window.look());
  await visit.end();
  return Object.fromEntries(Object.keys(left).map((place) => [place, { left: left[place], "same address": same[place], "next version": next[place] }]));
}

/** The app as a person sees it, to look at. */
export async function photograph(browser, path) {
  const visit = await Visit.start(browser, "localhost");
  await visit.opens();
  await visit.tab.screenshot({ path });
  await visit.end();
}

export async function tryAddresses(browser) {
  const names = ["localhost", "v.localhost"];
  const table = { saves: {}, cookies: {}, storage: {} };
  await Promise.all(names.map(async (name) => {
    for (const [how, change] of Object.entries(HEADERS)) table.saves[`${name}, ${how}`] = await save(browser, name, change);
    table.cookies[name] = await lockOut(browser, name);
    table.storage[name] = await leftBehind(browser, name);
    // Only then can a service worker stay behind at all.
    table.storage[`${name}, without the policy`] = await leftBehind(browser, name, withoutPolicy);
  }));
  return table;
}
