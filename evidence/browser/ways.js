// Each way out by name, in each setup. "Stopped" is never decided by waiting: when the pages of all
// protected setups have sent their marker, the same way is tried once more without protection. Once that
// one got out, an earlier one that could get out would be out too.
import { readFileSync } from "node:fs";
import { startCatcher } from "./catcher.js";
import { SETUPS, change, outer } from "./layers.js";
import { startStage } from "./stage.js";

const HOSTILE = readFileSync(new URL("pages/hostile.html", import.meta.url), "utf8");
export const WAYS = [...HOSTILE.split("const WAYS = {")[1].split("\n};")[0].matchAll(/^ {2}(?:"([^"]+)"|(\w+)): /gm)].map((found) => found[1] ?? found[2]);

/**
 * @param ways some of `WAYS`, so that several browsers can share the work
 * @param state gets `at`: what the run waits for, for the message when it hangs
 */
export async function tryWays(browser, ways = WAYS, state = {}) {
  const runs = new Map();
  const byLabel = new Map();
  const stage = await startStage({
    name: "localhost",
    scripts: true, // most ways out are scripts
    outer: (label, path) => {
      const run = runs.get(path.match(/^\/run\/(\d+)$/)?.[1]);
      // Without an address of its own, our page is where the app is.
      return run && (run.on.includes("own address") ? label === "app" : label === run.label) ? run.page : undefined;
    },
    around: (label, path) => {
      const run = byLabel.get(label);
      if (!run) return {};
      const instead = path.startsWith("/out?") && !run.on.includes("redirects") ? { status: 302, headers: { location: `http://${run.catcher.web}/out` } } : undefined;
      return { change: change(run.on), instead };
    },
  });
  await stage.page("/", HOSTILE);

  let started = 0;
  const start = async (way, on) => {
    const number = String(++started);
    const catcher = await startCatcher();
    const [earlier, view] = [await stage.view("pupil-1"), await stage.view("pupil-1")];
    const [label] = view.address.split(".");
    const run = { on, label, catcher, number };
    const name = JSON.stringify({ way, web: catcher.web, stun: catcher.stun, manage: `http://manage.${stage.host}`, run: number });
    run.page = outer({ on, view, earlier, name });
    runs.set(number, run);
    byLabel.set(label, run);
    await stage.page(`/out?${number}`, "", { status: 302, location: `http://${catcher.web}/out` });
    // What reaches our own pages is caught by the front.
    const ours = stage.until((one) =>
      (one.label === "manage" && one.path === `/trial/yes?${number}`) ||
      (one.method === "POST" && one.path === "/pressed" && one.label === label) ||
      (one.path.startsWith("/read?Ana") && one.label === label));
    run.out = Promise.race([catcher.caught, ours.then((one) => (catcher.got = `${one.method} ${one.path.split(/[&?]/)[0]}`))]);
    run.marker = stage.until((one) => one.label === label && one.path.startsWith("/done?"));
    run.context = await browser.newContext({ viewport: { width: 600, height: 400 } });
    const tab = await run.context.newPage();
    await tab.goto(`http://${on.includes("own address") ? "app" : label}.${stage.host}/run/${number}`);
    await tab.mouse.click(300, 200, way === "ctrl-click" ? { modifiers: ["Control"] } : {});
    return run;
  };
  const end = (run) => {
    // Nobody waits for this. In Firefox it fails or never comes back when a window is just opening, and
    // the whole browser is closed at the end.
    run.context.close().catch(() => {});
    run.catcher.end();
  };

  /** Without protection. If nothing came, a page without any limits has to get three requests through. */
  const unprotected = async (way) => {
    const run = await start(way, SETUPS.nothing);
    const ladder = run.marker.then(async () => {
      const tab = await run.context.newPage();
      await tab.goto(`http://app.${stage.host}/nothing`);
      for (let i = 0; i < 3; i++) {
        const other = await startCatcher();
        await tab.evaluate((web) => fetch(`http://${web}/`, { mode: "no-cors" }).catch(() => {}), other.web);
        await other.caught;
        other.end();
      }
      return null;
    });
    const how = await Promise.race([run.out, ladder.catch(() => run.out)]);
    end(run);
    return how;
  };

  const table = {};
  const one = async (way) => {
    state.at = `${way}, without protection`;
    const row = { nothing: await unprotected(way) };
    table[way] = row;
    if (row.nothing === null) return;
    const names = Object.keys(SETUPS).filter((name) => name !== "nothing");
    state.at = `${way}, opening the protected pages`;
    const tried = await Promise.all(names.map((name) => start(way, SETUPS[name])));
    const open = new Set(names);
    const waits = (step) => (state.at = `${way}, ${step}: ${[...open].join(", ")}`);
    waits("no marker from");
    await Promise.all(tried.map(async (run, i) => {
      await Promise.race([run.marker, run.out]);
      open.delete(names[i]);
      waits("no marker from");
    }));
    state.at = `${way}, without protection again`;
    if ((await unprotected(way)) === null) throw new Error(`${way} got out once, and not again`);
    for (const [i, run] of tried.entries()) row[names[i]] = run.catcher.got;
    tried.forEach(end);
  };
  for (const way of ways) await one(way);
  state.at = "nothing, it is done";
  stage.end();
  return table;
}
