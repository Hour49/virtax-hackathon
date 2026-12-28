// One command: `npm test`. It tries everything in Chromium and Firefox, writes the raw results to
// `results/`, and fails if something is not as `expect` says.
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { photograph, tryAddresses } from "./address.js";
import { BROWSERS } from "./browsers.js";
import { LAYERS, SETUPS } from "./layers.js";
import { WAYS, tryWays } from "./ways.js";

const here = (path) => new URL(path, import.meta.url).pathname;
// Firefox starts a process for every random address, so it gets more windows to share the work.
const PARTS = { chromium: 2, firefox: 4 };
/** These get out of no browser of ours even without protection, so they say nothing. */
const SAY_NOTHING = { chromium: ["preconnect", "dns prefetch"], firefox: ["webrtc", "preconnect", "dns prefetch"] };
// This only ends a run that hangs, and then as a failure. Nothing passes because time went by. On a busy computer: PATIENCE=200.
const GIVE_UP_AFTER = Number(process.env.PATIENCE ?? 55) * 1000;

function expect(name, { ways, addresses }) {
  const wrong = [];
  const check = (is, what) => is || wrong.push(`${name}: ${what}`);
  for (const way of WAYS) {
    const row = ways[way];
    const says = !SAY_NOTHING[name].includes(way);
    check((row.nothing !== null) === says, `"${way}" without protection: ${row.nothing}`);
    if (says) check(row.all === null, `"${way}" got out with all layers: ${row.all}`);
  }
  const { saves, cookies, storage } = addresses;
  const same = (is, should, what) => check(JSON.stringify(is) === JSON.stringify(should), `${what}: ${JSON.stringify(is)}`);
  const arrives = { opens: "200 app", origin: "its own", arrived: 1 };
  for (const host of ["localhost", "v.localhost"]) {
    same(saves[`${host}, as the router sends them`], arrives, `a save on ${host}`);
    same(saves[`${host}, with no-referrer`], { opens: "200 app", origin: "null", arrived: 0 }, `no-referrer on ${host}`);
  }
  same(saves["localhost, with SameSite=Strict"], { opens: "403 NotOpen" }, "Strict on localhost");
  same(cookies.localhost, { kept: 0, "the next address": "200 app" }, "cookies for localhost");
  check(cookies["v.localhost"].kept > 100_000 && cookies["v.localhost"]["the next address"] === "431", "cookies for v.localhost lock nobody out");
  for (const [where, places] of Object.entries(storage)) {
    for (const [place, found] of Object.entries(places)) {
      const wide = place === "cookie for the parent domain";
      // On `localhost`, Chromium asks for the worker's script without our cookie, and the router refuses.
      const refused = name === "chromium" && where.startsWith("localhost");
      const worker = place === "service worker" && (refused || !where.endsWith("without the policy"));
      const { left: _, ...seen } = found;
      same(seen, { "same address": !worker && !(wide && !where.startsWith("v.")), "next version": wide && where.startsWith("v.") }, `${place} on ${where}`);
    }
  }
  return wrong;
}

const states = {};

async function tryBrowser(name) {
  const parts = Array.from({ length: PARTS[name] }, (_, part) => WAYS.filter((_, i) => i % PARTS[name] === part));
  const windows = await Promise.all([...parts, null].map(() => BROWSERS[name]()));
  const last = windows.at(-1);
  const others = async () => {
    const addresses = await tryAddresses(last);
    await photograph(last, here(`scratch/${name}.png`));
    return addresses;
  };
  const [addresses, ...tables] = await Promise.all([others(), ...parts.map((ways, i) => tryWays(windows[i], ways, (states[`${name} ${i + 1}`] = {})))]);
  const all = Object.assign({}, ...tables);
  const result = { version: last.version(), ways: Object.fromEntries(WAYS.map((way) => [way, all[way]])), addresses };
  await Promise.all(windows.map((one) => one.close()));
  return result;
}

const show = (name, { version, ways }) => {
  console.log(`\n${name} ${version}   (OUT: it reached the other server or our page)`);
  const setups = Object.keys(SETUPS);
  console.log(" ".repeat(22) + setups.map((setup) => setup.replace("all but ", "-")).join(" | "));
  for (const [way, row] of Object.entries(ways)) {
    const cells = setups.map((setup) => (row[setup] ? "OUT" : ".").padEnd(setup.replace("all but ", "-").length));
    console.log(way.padEnd(22) + (row.nothing ? cells.join(" | ") : "says nothing: it doesn't get out without protection either"));
  }
};

const build = spawnSync("cargo", ["build", "--locked", "-p", "control", "--example", "frame-stage", "-j", "2"], { stdio: "inherit" });
if (build.status !== 0) process.exit(1);
setTimeout(() => {
  console.error("gave up. Each browser waits for:");
  for (const [browser, { at }] of Object.entries(states)) console.error(`  ${browser}: ${at}`);
  process.exit(1);
}, GIVE_UP_AFTER).unref();
mkdirSync(here("scratch"), { recursive: true });
mkdirSync(here("results"), { recursive: true });
const names = Object.keys(BROWSERS);
const started = Date.now();
const results = Object.fromEntries((await Promise.all(names.map(tryBrowser))).map((result, i) => [names[i], result]));
const date = new Date().toISOString();
writeFileSync(here(`results/${date.slice(0, 10)}.json`), `${JSON.stringify({ date, runs: 1, router: "real, on the fakes", "outer page": "stand-in", layers: LAYERS, setups: SETUPS, browsers: results }, null, 2)}\n`);
for (const name of names) show(name, results[name]);
const wrong = names.flatMap((name) => expect(name, results[name]));
console.log(`\n${wrong.length === 0 ? "as expected" : `NOT as expected:\n${wrong.join("\n")}`}, ${Math.round((Date.now() - started) / 1000)} s`);
process.exit(wrong.length === 0 ? 0 : 1);
