// The page "End our server" (docs/specs/09-evidence.md). The engine is end-it.wasm. It says lines of JSON, and this
// file draws them.

const NAMES = { "pupil-1": "Ana", "pupil-2": "Dorian", "pupil-3": "Élia" };
const LETTERS = { none: "n", old: "o", new: "w", lost: "x" };
/** How high a bar is. Not one of them has the height of another. */
const HEIGHTS = { none: 0.06, untried: 0.2, old: 0.42, new: 0.72, lost: 1 };
/** "Try every place" asks for every hundredth place at once. So a worker is soon free again for a click. */
const STRIDE = 100;

const $ = (selector) => document.querySelector(selector);
const slot = (name) => $(`[data-part=${name}]`);
const main = $("main"), strip = $("[data-strip]"), mark = $("[data-mark]"), all = $("[data-all]"), off = $("[data-off]");
const hint = $("#hint"), sweep = $("[data-sweep]"), result = $("[data-result]");

let pool;
/** `[number, when, what]` for each place. */
let places = [];
let parts = [];
/** How the end at each place went, by its number. */
const hows = new Map();
/** The place on which the keyboard stands. */
let chosen = 1;
/** The two marked places, and the one that is marked now. */
let firstMark, marked;
/** Another rule begins another round. What an old round still says is not shown. */
let round = 0;
let lastEnd = 0;

// The engine

/** Some workers, and the commands that wait for one. */
class Pool {
  constructor(module, size) {
    this.waiting = [];
    this.free = Array.from({ length: size }, () => new Worker("worker.js", { type: "module" }));
    /** Fails when a worker does. It listens from the beginning: one that can't be loaded says so only once. */
    this.broken = new Promise((_, fail) => {
      for (const worker of this.free) worker.onerror = (error) => fail(new Error(error.message || "a worker did not start"));
    });
    for (const worker of this.free) worker.postMessage({ module });
  }

  /** Gives `{ code, said }` when the program has ended. A click goes before what waits already. */
  ask(words, onLine, { isClick = false } = {}) {
    const answer = new Promise((done) => {
      this.waiting[isClick ? "unshift" : "push"]({ words, onLine, done });
      this.next();
    });
    return Promise.race([answer, this.broken]);
  }

  /** What waits is not asked any more. */
  forget() {
    this.waiting = [];
  }

  next() {
    if (!this.free.length || !this.waiting.length) return;
    const worker = this.free.pop(), { words, onLine, done } = this.waiting.shift();
    worker.onmessage = ({ data }) => {
      if (data.line !== undefined) return onLine(data.line);
      this.free.push(worker);
      done(data);
      this.next();
    };
    worker.postMessage({ words });
  }
}

const withRule = (...words) => (off.checked ? [...words, "off"] : words);

/** The message of a check that failed, from what Rust says about it. */
function whatFailed(said) {
  const lines = said.split("\n").map((line) => line.trim()).filter(Boolean);
  const message = lines.slice(lines.findIndex((line) => line.includes("panicked at")) + 1);
  return message.filter((line) => !line.startsWith("note:")).join(" ").slice(0, 300) || "the program ended with an error";
}

// Words

const b = (...inside) => element("b", ...inside);
const bad = (...inside) => {
  const it = b(...inside);
  it.className = "bad";
  return it;
};

function element(name, ...inside) {
  const it = document.createElement(name);
  it.append(...inside);
  return it;
}

const many = (count, one, more = `${one}s`) => `${count.toLocaleString("en")} ${count === 1 ? one : more}`;
/** The words of the front page: the app before the update and after it, a snapshot, and copies for the tests. The engine says release, point and world. */
const APPS = { "release-1": "the old app", "release-2": "the new app" };
const appOf = (id) => APPS[id] ?? id;
const STEPS = { "take the point": "take the snapshot", "wait for the point": "wait for the snapshot", copy_world: "make a test copy" };
const stepOf = (step) => STEPS[step] ?? step;
const copies = (count) => many(count, "test copy", "test copies");

function where([, when, what]) {
  const name = `“${stepOf(what).replaceAll("_", " ")}”`;
  return {
    before: `just before the call ${name}`,
    after: `the call ${name} was done, and our server had not heard so`,
    "step-before": `before the step ${name}`,
    "step-started": `the step ${name} was written down as begun, and nothing was done yet`,
    "step-acted": `the step ${name} was done, and not written down yet`,
    "step-recorded": `right after the step ${name}`,
  }[when] ?? `${when} ${name}`;
}

const went = { none: "No update had begun, so nothing changes.", old: "It went back, and the old app is live as before.", new: "It went on, and the new app is live." };
const saved = (count) => (count === 1 ? "The 1 save that got an answer is there." : `All ${count} saves that got an answer are there.`);

/** What the repair did, from the places that it passed. A line stands there only if it happened. */
function whatItDid(repair) {
  const times = (when, what) => repair.filter((one) => one[0] === when && one[1] === what).length;
  const steps = (when) => [...new Set(repair.filter((one) => one[0] === when).map((one) => one[1]))].filter((step) => step !== "begin");
  const lines = [];
  const add = (count, text) => count && lines.push(text);
  add(times("after", "go_back"), "Put the live database back to the snapshot");
  const back = steps("undo-recorded"), did = steps("step-recorded");
  add(back.length, `Took back: ${back.map(stepOf).join(", ")}`);
  const worlds = times("after", "copy_world"), tries = times("after", "one_try"), checks = times("after", "run"), removed = times("after", "retire");
  add(worlds, `Made ${copies(worlds)} from a snapshot`);
  add(tries, `Built wishes again, in ${many(tries, "try", "tries")}, and ran ${many(checks, "check")}`);
  add(did.includes("switch"), "Switched everybody to the new app");
  add(!did.includes("switch") && did.length, `Finished: ${did.map(stepOf).join(", ")}`);
  add(removed, `Cleared up ${many(removed, "time")}`);
  lines.push(`It could have died at ${many(repair.length, "more place")} here`);
  return lines;
}

function whatTheyHave([person, version, release], live) {
  const on = appOf(release);
  const has = version === "main" ? `the normal app, ${on.replace(/app$/, "one")}`
    : release === live ? `their version on ${on}`
    : live === "release-2" ? `their old version on ${on}, tested with the new data`
    : bad(`a version for ${on}, which is not live`);
  const line = element("span", b(NAMES[person] ?? person), " has ", has);
  line.dataset.person = person;
  return line;
}

// The strip

/** Four parts by the steps that the engine names itself. The switch gets half of the width. */
function partsOf(list) {
  const last = (when, what) => list.findLastIndex((one) => one[1] === when && one[2] === what);
  const begins = [
    ["copy", "copy", 0.16, 0],
    ["move and compare each wish", "move", 0.24, last("step-recorded", "remove the school's machine") + 1],
    ["switch", "switch", 0.5, last("step-before", "begin")],
    ["clear up", "clear", 0.1, last("step-before", "let pages in and clear up")],
  ];
  let left = 0;
  return begins.map(([name, short, share, from], at) => {
    const part = { name, short, share, from, to: begins[at + 1]?.[3] ?? list.length, left };
    left += share;
    return part;
  });
}

/** Where the bar of the place after the first `index` ones begins, as a part of the width. */
function edge(index) {
  const part = parts.find((one) => index < one.to) ?? parts.at(-1);
  return part.left + (part.share * (index - part.from)) / (part.to - part.from);
}

const middle = (place) => (edge(place - 1) + edge(place)) / 2;
const colour = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

function draw() {
  strip.dataset.bars = places.map(([number]) => LETTERS[hows.get(number)] ?? ".").join("");
  const scale = devicePixelRatio || 1, wide = strip.clientWidth, high = strip.clientHeight;
  strip.width = Math.round(wide * scale);
  strip.height = Math.round(high * scale);
  const pen = strip.getContext("2d");
  pen.scale(scale, scale);
  const colours = { untried: colour("--soft"), none: colour("--off"), old: colour("--text"), new: colour("--strong"), lost: colour("--bad") };
  for (const [number] of places) {
    const how = hows.get(number) ?? "untried", x = edge(number - 1) * wide, size = edge(number) * wide - x;
    const tall = (high - 10) * HEIGHTS[how];
    pen.fillStyle = colours[how];
    pen.globalAlpha = how === "untried" ? 0.45 : 1;
    pen.fillRect(x, high - tall, Math.max(size - (size > 3 ? 1.5 : 0.2), 0.8), tall);
  }
  pen.globalAlpha = 1;
  if (!result.hidden) {
    const x = middle(Number(result.dataset.result)) * wide;
    pen.fillStyle = colour("--text");
    pen.fillRect(x - 0.75, 0, 1.5, high);
  }
  placeMark();
}

function placeMark() {
  mark.hidden = !marked;
  if (!marked) return;
  mark.dataset.mark = marked;
  mark.textContent = marked === firstMark ? "Press here: just before the switch" : "Now press here: one bar further";
  const room = mark.parentElement.clientWidth, wide = mark.offsetWidth, x = middle(marked) * room;
  const left = Math.max(0, Math.min(room - wide, x - wide / 2));
  mark.style.left = `${left}px`;
  mark.style.setProperty("--tip", `${x - left}px`);
}

function choose(place) {
  chosen = Math.max(1, Math.min(places.length, place));
  strip.setAttribute("aria-valuenow", chosen);
  strip.setAttribute("aria-valuetext", `Place ${chosen} of ${places.length}: ${where(places[chosen - 1])}`);
}

// One end

async function endAt(place) {
  choose(place);
  const mine = ++lastEnd, now = chosen;
  let line = "";
  const end = await pool.ask(withRule("at", String(now)), (one) => (line += one), { isClick: true });
  if (mine !== lastEnd) return;
  if (end.code === 0) showEnd(JSON.parse(line));
  else showFailed(now, whatFailed(end.said));
  if (now === marked) {
    marked = now === firstMark ? now + 1 : undefined;
    if (!marked && document.activeElement === mark) strip.focus();
  }
  draw();
}

function showResult(place, how, sentence, died, repair, after) {
  hows.set(place, how);
  hint.hidden = true;
  result.dataset.result = place;
  result.dataset.how = how;
  slot("sentence").replaceChildren(b(`Place ${place} of ${places.length}: `), `${where(places[place - 1])}. `, ...sentence);
  for (const [id, lines] of Object.entries({ died, repair, after })) slot(id).replaceChildren(...lines.map((one) => element("li", one)));
  result.hidden = false;
}

function showEnd({ place, how, died, repair, after, saves }) {
  const lost = saves.lost.length, waited = saves.tried - saves.answered;
  const gone = `${many(lost, "save")} that got an answer ${lost === 1 ? "is" : "are"} gone.`;
  const people = after.people.map((one) => whatTheyHave(one, after.release));
  const count = element("span", `${many(saves.answered, "save")} answered, `, lost ? bad(`${lost} lost`) : "every one is there");
  const worlds = `${many(after.machines, "app machine")}, ${copies(after.test_worlds)}, ${many(after.snapshots, "snapshot")}`;
  showResult(place, lost ? "lost" : how, lost ? [bad(gone), ` ${went[how]}`] : [b(went[how]), ` ${saved(saves.answered)}`], [
    `Live: ${appOf(died.release)}`,
    `${many(died.machines, "app machine")}, ${copies(died.test_worlds)}, ${many(died.snapshots, "snapshot")}`,
    died.half_done.length ? `Half done: ${died.half_done.map((one) => one.replace("updates/", "the ")).join(", ")}` : "Nothing was half done",
  ], whatItDid(repair), [...people, count, ...(waited ? [`${waited} more ${waited === 1 ? "was" : "were"} told to wait, because saves were paused`] : []), `Left: ${worlds}`]);
}

function showFailed(place, why) {
  showResult(place, "lost", [bad("A check of our crash tests failed: "), why], ["The program ended at this check."], ["Not known"], ["Not known"]);
}

// Every place

async function tryAll() {
  const mine = round, count = { none: 0, old: 0, new: 0, lost: 0 }, failed = [];
  let answered = 0, lost = 0, isDrawn = true;
  all.disabled = true;
  lastEnd += 1;
  hows.clear();
  sweep.hidden = result.hidden = true;
  hint.hidden = false;
  hint.textContent = "Our server dies at every place ...";
  draw();

  const tried = (place, how) => {
    hows.set(place, how);
    count[how] += 1;
    if (!isDrawn) return;
    isDrawn = false;
    requestAnimationFrame(() => {
      isDrawn = true;
      // A late picture must not write over the last sentence.
      if (mine !== round || !all.disabled) return;
      hint.textContent = `Our server died at ${Object.values(count).reduce((a, one) => a + one)} of ${places.length} places ...`;
      draw();
    });
  };
  const piece = async (first) => {
    for (let next = first; next <= places.length; next += STRIDE) {
      const end = await pool.ask(withRule("from", String(next), String(STRIDE)), (line) => {
        if (mine !== round) return;
        const [place, how, itsAnswered, itsLost] = JSON.parse(line);
        answered += itsAnswered;
        lost += itsLost;
        tried(place, itsLost ? "lost" : how);
        next = place + STRIDE;
      });
      if (mine !== round || end.code === 0) return;
      // The check of one place ended the program. The others are still to be tried.
      failed.push([next, whatFailed(end.said)]);
      tried(next, "lost");
    }
  };
  await Promise.all(Array.from({ length: Math.min(STRIDE, places.length) }, (_, at) => piece(at + 1)));
  if (mine !== round) return;
  all.disabled = false;
  Object.assign(sweep.dataset, { sweep: places.length, answered, lost });
  sweep.replaceChildren(...sentenceOfAll(count, answered, lost, failed.sort((one, other) => one[0] - other[0])));
  hint.hidden = true;
  sweep.hidden = false;
  draw();
}

function sentenceOfAll(count, answered, lost, failed) {
  const all = `Our server died ${many(places.length, "time")}, once at each place. `;
  const total = answered.toLocaleString("en"), wrong = [];
  if (failed.length) wrong.push(bad(`At ${many(failed.length, "place")} a check of our crash tests failed,`), ` first at place ${failed[0][0]}: ${failed[0][1]}. `);
  if (lost) wrong.push(bad(`${many(lost, "save")} of ${total} that got an answer ${lost === 1 ? "is" : "are"} gone, after an end at ${count.lost - failed.length} of the places.`), " Press a red bar.");
  if (wrong.length) return [all, ...wrong];
  return [all, `It went back to the old app ${many(count.old, "time")}, went on to the new one ${many(count.new, "time")}, and ${many(count.none, "time")} no update had begun. `, b(`All ${total} saves that got an answer are there.`)];
}

// The page

function begin() {
  round += 1;
  lastEnd += 1;
  pool.forget();
  hows.clear();
  marked = firstMark;
  all.disabled = false;
  sweep.hidden = result.hidden = true;
  hint.hidden = false;
  hint.replaceChildren(...(off.checked
    ? [bad("The rule is off."), " Saves now get through while the snapshot is taken and everybody is switched."]
    : [`There are ${places.length} places in this update where our server can die.`]));
  draw();
}

function fails(error) {
  // What the other workers still say is not shown.
  round += 1;
  lastEnd += 1;
  pool?.forget();
  main.dataset.engine = "failed";
  mark.hidden = true;
  all.disabled = off.disabled = true;
  strip.setAttribute("aria-disabled", "true");
  sweep.hidden = result.hidden = true;
  hint.hidden = false;
  hint.replaceChildren(bad("The engine could not be started, so there is nothing to press here."), ` ${error.message ?? error}`);
}

function listen() {
  const ends = (place) => endAt(place).catch(fails);
  strip.addEventListener("click", (event) => ends(places.findIndex(([number]) => event.offsetX < edge(number) * strip.clientWidth) + 1 || places.length));
  strip.addEventListener("keydown", (event) => {
    const to = { ArrowRight: chosen + 1, ArrowUp: chosen + 1, ArrowLeft: chosen - 1, ArrowDown: chosen - 1, PageUp: chosen - 25, PageDown: chosen + 25, Home: 1, End: places.length }[event.key];
    if (to === undefined || event.ctrlKey || event.altKey || event.metaKey) return;
    event.preventDefault();
    ends(to);
  });
  mark.addEventListener("click", () => ends(marked));
  all.addEventListener("click", () => tryAll().catch(fails));
  off.addEventListener("change", begin);
  new ResizeObserver(draw).observe(strip);
}

async function start() {
  const answer = await fetch("end-it.wasm");
  if (!answer.ok) throw new Error(`end-it.wasm: ${answer.status}`);
  const module = await WebAssembly.compile(await answer.arrayBuffer());
  pool = new Pool(module, Math.max(2, Math.min(8, (navigator.hardwareConcurrency || 2) - 1)));
  const list = [];
  const end = await pool.ask(["places"], (line) => list.push(JSON.parse(line)));
  if (end.code !== 0 || !list.length) throw new Error(whatFailed(end.said));
  places = list;
  parts = partsOf(places);
  firstMark = places.findLast(([, when, what]) => when === "before" && what === "switch")[0];
  $("#parts").replaceChildren(...parts.map(({ name, short, share }) => {
    const [long, little] = [element("b", name), element("b", short)];
    long.className = "long";
    little.className = "short";
    const part = element("span", long, little);
    part.style.width = `${100 * share}%`;
    part.title = name;
    return part;
  }));
  strip.setAttribute("aria-valuemax", places.length);
  choose(firstMark);
  listen();
  off.disabled = false;
  begin();
  // A worker that never started would only be missed later, without a network.
  // Not over pool.free itself: asking takes a worker out of it.
  await Promise.all(Array.from({ length: pool.free.length }, () => pool.ask(["at", String(places.length + 1)], () => {})));
  main.dataset.engine = "ready";
}

start().catch(fails);
