// The page "Try to get a mistake past us" (docs/specs/09-evidence.md). The comparison is past-us.wasm: a command goes in, one
// line of JSON comes out. This file shows the recorded pages, notes what somebody changes in the last one, and says what the
// comparison says.

const SAYS = { same: "Same", asks: "A person decides", unsure: "Not finished", failed: "Stopped" };
/** For every reason in `crates/updates/src/compare/types.rs`: `Look`, `Gap` and `Fault`. test_page.py looks for a missing one. */
const WHY = {
  asks: {
    LooksDifferent: "The wish touches this part of the page, and here it does not make the same difference as in the old app. The owner looks at both and says yes or no.",
    Noise: "The old app already differs from itself here, so our code can't tell what the wish did.",
    ReadInPieces: "This version reads a list in smaller pieces, and our code can't tell if they are all of it. The two pages can look the same. So the owner is told, looks at both and says yes or no.",
  },
  unsure: {
    CheckUnknown: "Nobody knows what the test of the wish says about this version.",
    NothingToCompare: "There is no step that could be compared.",
    MissingStep: "One of the five apps never got to this step.",
    CutOffRun: "One of the five runs was cut off before its end.",
    FullRun: "The pages of one run are over our limit together, so it was cut off. The next time it would be, too.",
    MissingRun: "One of the five runs is not there.",
    ControlsDiffer: "The old app did something else the second time. So nobody knows what the version has to do here.",
    TooMuch: "A page is over a limit of our page reader, and not only the one of this version.",
    Unreadable: "A page is no readable text, and not only the one of this version.",
    NotShown: "An answer is of a kind that our router does not show, and not only the one of this version.",
    NoAnswer: "No answer came in time, and not only from this version.",
    SilentVersion: "Only this version gave no answer in time. That can be a hiccup, so an update tries it again.",
    BadRenames: "Our own list of what the release renamed is wrong. Testing again does not help.",
    BadSelector: "Our own list of the parts that all pages share is wrong. Testing again does not help.",
  },
  failed: {
    CheckFailed: "The test of the wish fails on this version.",
    Headers: "The answer has other headers, and the wish did not change them before.",
    Styles: "A style file is not the one of the new app, and the wish did not change it before.",
    Content: "Something is different in a part of the page that the wish did not touch before.",
    Names: "The page names a person whom neither the old version nor the new app names here. The source counts, too.",
    Reads: "It reads something else than the new app and the wish explain.",
    Saves: "It saves something else than the new app and the wish explain, or more, or less.",
    Status: "The answer has another status than the new app and the wish explain.",
    Way: "This step can't be done any more, or it still can although the new app took it away.",
    TooMuch: "Only this version has a page with more parts, or parts deeper inside each other, than our page reader takes.",
    Unreadable: "Only this version has a page that is no readable text.",
    NotShown: "Only this version gives an answer of a kind that our router does not show.",
  },
};
const NOTICED = "Our comparison noticed your change.";
const PAST = "You got it past this comparison.";
const ASKED_ANYWAY = "Our comparison did not notice your change. A person is asked here with and without it.";
/** What we know about two of the three buttons. */
const KNOWN = {
  twice: "We planted this mistake in an update on virtax, too: the message is saved twice. Both checks let it through there, and the comparison stopped it.",
  harmless: "This is a false alarm of ours. This version reads the same data as before, but pupil by pupil and not all at once. Its page is the same, so nobody can see it there.",
};
const LAST = "new_with_wish", FIELDS = "input, textarea, select";

const $ = (selector) => document.querySelector(selector);
const $$ = (selector) => [...document.querySelectorAll(selector)];
const main = $("main"), hint = $("#hint"), answer = $("[data-answer]"), source = $("[data-source]"), list = $("#operations");
const frames = Object.fromEntries($$("[data-world]").map((frame) => [frame.dataset.world, frame]));

/** Carries out one command: `{ code, said, line }`. */
let ask;
/** The two steps as they were recorded, by their number. */
const recorded = {};
/** What the comparison says without a change. */
let usual;
/** What the last page is now, by the number of its step: its source, and its reads and saves. */
const now = {};
let chosen = 1;
/** The source of the shown last page as a document. Whatever is typed goes into it. */
let model;
/** Each change and each question begins another round. The answer of an old one is not shown. */
let round = 0;

// The comparison

function worker(module) {
  const one = new Worker("worker.js", { type: "module" });
  const waiting = [];
  let line;
  one.onmessage = ({ data }) => {
    if (data.line !== undefined) line = data.line;
    else {
      waiting.shift()({ ...data, line });
      line = undefined;
    }
  };
  const broken = new Promise((_, fail) => (one.onerror = (error) => fail(new Error(error.message || "it did not start"))));
  // Whoever asks hears of it.
  broken.catch(() => {});
  one.postMessage({ module });
  return (...words) => {
    const said = new Promise((done) => waiting.push(done));
    one.postMessage({ words });
    return Promise.race([said, broken]);
  };
}

/** The first line of what the program wrote, without its name. */
const firstLine = (said) => said.split("\n")[0].replace(/^past-us: /, "");

function changes() {
  return [1, 2].flatMap((step) => {
    const { html, operations } = now[step], change = { step };
    if (html !== recorded[step].html[LAST]) change.html = html;
    const isRecorded = operations.length === recorded[step].operations.length && operations.every((one, at) => one.recorded === at + 1 && !Object.keys(one.set).length);
    if (!isRecorded) change.operations = operations.map(({ recorded, set }) => (Object.keys(set).length ? { recorded, set } : { recorded }));
    return Object.keys(change).length > 1 ? [change] : [];
  });
}

/** Asks, and shows the answer if nothing was changed meanwhile. `known` is one of our own buttons. */
async function compare(known) {
  const mine = takeAway();
  const changed = changes(), isH10 = known === "harmless";
  const words = isH10 ? ["compare", "harmless"] : changed.length ? ["compare", JSON.stringify(changed)] : ["compare"];
  hint.textContent = "Comparing ...";
  const said = await ask(...words).catch((error) => ({ code: -1, said: String(error) }));
  if (mine !== round) return;
  hint.textContent = usualHint();
  let program;
  try {
    program = said.code === 0 ? JSON.parse(said.line) : undefined;
  } catch {
    // Half a line is no answer.
  }
  if (program) show(program, isH10 ? [2] : changed.map(({ step }) => step), KNOWN[known]);
  else showNone(said);
}

// The answer

function element(name, marks, ...inside) {
  const it = document.createElement(name);
  for (const [mark, value] of Object.entries(marks)) if (value !== undefined) it.setAttribute(mark, value);
  it.append(...inside);
  return it;
}

/** The answer goes away: it is about something else now. */
function takeAway() {
  answer.hidden = true;
  answer.replaceChildren();
  hint.textContent = usualHint();
  return ++round;
}

const reasonOf = ({ says, why }) => WHY[says]?.[why] ?? `The reason is called ${why}, and this page has no words for it.`;

/** A step was noticed if its verdict or its reason is another one than without the change. The place doesn't count. */
function noticed(step, { says, why }) {
  const before = usual.steps[step - 1];
  const isNoticed = says !== before.says || why !== before.why;
  const words = isNoticed ? NOTICED : says === "same" ? PAST : ASKED_ANYWAY;
  return element("p", { class: isNoticed ? "noticed" : "past", "data-noticed": isNoticed ? "yes" : "no", "data-about": step }, element("b", {}, `Step ${step}: ${words}`));
}

function verdict(step, one) {
  const reason = one.says === "same" ? "This version does here what the four other pages let us expect." : reasonOf(one);
  return element("p", { class: `verdict ${one.says}`, "data-verdict": step, "data-says": one.says, "data-why": one.why }, element("b", {}, `Step ${step}: ${SAYS[one.says]}.`), ` ${reason}`);
}

/** Somebody has filled something into a form of the last page. Its document knows nothing of that, and nothing was saved. */
function isFormFilled() {
  const usually = (list) => [...list.options].find((one) => one.defaultSelected) ?? list.options[0];
  return [...frames[LAST].contentDocument.querySelectorAll(FIELDS)].some((one) =>
    one.localName === "select" ? one.selectedIndex !== (usually(one)?.index ?? -1) : one.value !== one.defaultValue || Boolean(one.checked) !== Boolean(one.defaultChecked));
}

/** On a laptop its place is under the end of the window, and a press would seem to do nothing. */
function showAnswer() {
  answer.hidden = false;
  answer.scrollIntoView({ block: "nearest" });
}

function show({ overall, steps }, changed, known) {
  const isFilled = isFormFilled(), unchanged = isFilled ? "Nothing that counts is changed." : "Nothing is changed.";
  const about = changed.length ? changed.map((step) => noticed(step, steps[step - 1]))
    : [element("p", { "data-noticed": "unchanged" }, `${unchanged} This is what it says about the pages as they were recorded.`)];
  if (isFilled) about.push(element("p", { class: "known" }, "What you filled into the form was not sent, so it doesn't count. The message of this page had been sent already: change it under “What this page saves and reads”."));
  // The worst one can be about the version as a whole, and then it stands at no step.
  const whole = overall.step === null && overall.says !== "same" ? [element("p", { class: `verdict ${overall.says}` }, element("b", {}, `The version as a whole: ${SAYS[overall.says]}.`), ` ${reasonOf(overall)}`)] : [];
  answer.dataset.answer = overall.says;
  answer.replaceChildren(...about, ...(known ? [element("p", { class: "known" }, known)] : []), ...whole, ...steps.map((one, at) => verdict(at + 1, one)));
  showAnswer();
}

/** The program refused the change, or it broke. Neither is a verdict. */
function showNone({ code, said }) {
  const why = code === 2 ? `${firstLine(said)}.` : "The comparison itself broke. That is a fault of ours, and it says nothing about your change.";
  answer.dataset.answer = "none";
  answer.replaceChildren(element("p", { class: "none" }, element("b", {}, "We could not compare this."), ` ${why}`), element("p", {}, "Your change is still there."));
  showAnswer();
}

// The pages

const read = (html) => new DOMParser().parseFromString(html, "text/html");

/** A document as text. Between its `<` and `>`, a doctype and a comment have only what stands here. */
function written(page) {
  return [...page.childNodes].map((node) => node.outerHTML ?? (node.nodeType === Node.COMMENT_NODE ? `<!--${node.data}-->` : `<!doctype ${node.name}>`)).join("");
}

/** Chromium shows every line break of the source where a text is "plaintext-only", and the page gets twice as long. This
 * takes that away, and with it that a paste is plain there: `onlyText` sees to it. Firefox needs neither. */
const TYPED_INTO = "body { -webkit-user-modify: read-write }";

/** An empty page that follows the standards, as those of the class app do, and has the styles of its world. */
async function prepare(frame) {
  const page = frame.contentDocument;
  page.open();
  page.write("<!doctype html><html><head></head><body></body></html>");
  page.close();
  const { CSSStyleSheet } = page.defaultView;
  const style = (text) => {
    const one = new CSSStyleSheet();
    one.replaceSync(text);
    return one;
  };
  const styles = frame.dataset.styles.split(" ").map(async (name) => style(await (await get(name)).text()));
  page.adoptedStyleSheets = [style(TYPED_INTO), ...(await Promise.all(styles))];
}

/** Shows this page in a frame, without what is in its head. The frame is never loaded again. Gives back the page as a document. */
function paint(frame, html) {
  const from = read(html), to = frame.contentDocument;
  for (const { name } of [...to.documentElement.attributes]) to.documentElement.removeAttribute(name);
  for (const { name, value } of from.documentElement.attributes) to.documentElement.setAttribute(name, value);
  to.body.replaceWith(to.importNode(from.body, true));
  return from;
}

function paintLast() {
  model = paint(frames[LAST], now[chosen].html);
  const { body } = frames[LAST].contentDocument;
  body.spellcheck = false;
  $("[data-form]").hidden = !body.querySelector(FIELDS);
  try {
    body.contentEditable = "plaintext-only";
  } catch {
    // An older browser.
    body.contentEditable = "true";
  }
  // Only what somebody types is a change, and not what stands here now.
  typing.takeRecords();
}

/** In the last page something was typed. An observer sees it in a page without scripts, too. */
const typing = new MutationObserver(() => {
  model.body.innerHTML = frames[LAST].contentDocument.body.innerHTML;
  const page = recorded[chosen].html[LAST], html = written(model);
  // A word that is typed and taken away again leaves the recorded page, and not our way to write it.
  now[chosen].html = html === written(read(page)) ? page : html;
  source.value = now[chosen].html;
  takeAway();
});

/** What is pasted or dropped comes in without its looks, and nothing gets bold. */
function onlyText(event) {
  if (event.inputType.startsWith("format")) event.preventDefault();
  if (!/^insertFrom(Paste|Drop)$/.test(event.inputType)) return;
  const text = event.dataTransfer?.getData("text/plain");
  event.preventDefault();
  if (text) frames[LAST].contentDocument.execCommand("insertText", false, text);
}

function choose(step) {
  chosen = step;
  for (const button of $$("[data-step]")) button.setAttribute("aria-pressed", String(Number(button.dataset.step) === step));
  for (const [world, frame] of Object.entries(frames)) if (world !== LAST) paint(frame, recorded[step].html[world]);
  showLast();
}

function showLast() {
  paintLast();
  source.value = now[chosen].html;
  showOperations();
}

/** Everything as it was recorded. */
function reset() {
  for (const step of [1, 2]) now[step] = { html: recorded[step].html[LAST], operations: recorded[step].operations.map(({ number }) => ({ recorded: number, set: {} })) };
}

// What it saves and reads

function showOperations() {
  const { operations } = now[chosen];
  list.replaceChildren(...operations.map((one, at) => line(one, at)));
  if (!operations.length) list.append(element("li", {}, "Nothing any more."));
}

function line(one, at) {
  const { kind, operation, fields } = recorded[chosen].operations[one.recorded - 1];
  const button = (mark, words, press) => {
    const it = element("button", { type: "button", class: "quiet small-button", [mark]: "", "aria-label": `${words}: ${operation}, number ${at + 1}` }, words);
    it.addEventListener("click", () => {
      press(now[chosen].operations);
      showOperations();
      takeAway();
      // The button that was pressed is gone. Whoever uses the keyboard goes on at the same line.
      (list.querySelectorAll(`[${mark}]`)[at] ?? [...list.querySelectorAll(`[${mark}]`)].at(-1) ?? $("[data-compare]")).focus();
    });
    return it;
  };
  const inputs = kind === "write" ? fields.map((field) => {
    const input = element("input", { type: "text", "data-set": field, placeholder: "as recorded", autocomplete: "off" });
    input.value = one.set[field] ?? "";
    input.addEventListener("input", () => {
      if (input.value) one.set[field] = input.value;
      else delete one.set[field];
      takeAway();
    });
    return element("label", {}, `${field}: `, input);
  }) : [];
  return element("li", { "data-operation": at + 1, "data-kind": kind },
    element("span", { class: "what" }, element("b", {}, kind === "write" ? "Saves" : "Reads"), " ", element("code", {}, operation)),
    button("data-again", "Once more", (all) => all.splice(at + 1, 0, { ...one, set: { ...one.set } })),
    button("data-leave-out", "Leave it out", (all) => all.splice(at, 1)),
    ...(inputs.length ? [element("div", { class: "fields" }, ...inputs)] : []));
}

// The page itself

const usualHint = () => "Type into the last page, or change what it saves and reads. Then press “Compare”.";

function press(known) {
  reset();
  if (known === "twice") {
    const { operations } = now[1], save = recorded[1].operations.findIndex(({ kind }) => kind === "write");
    operations.splice(save + 1, 0, { ...operations[save], set: {} });
  }
  choose({ twice: 1, harmless: 2 }[known] ?? chosen);
  compare(known);
}

function listen() {
  for (const button of $$("[data-step]")) button.addEventListener("click", () => choose(Number(button.dataset.step)));
  for (const button of $$("[data-try]")) button.addEventListener("click", () => press(button.dataset.try));
  $("[data-compare]").addEventListener("click", () => compare());
  $("[data-open-source]").addEventListener("click", ({ currentTarget }) => {
    source.hidden = !source.hidden;
    currentTarget.setAttribute("aria-expanded", String(!source.hidden));
    currentTarget.textContent = source.hidden ? "Show its source" : "Hide its source";
  });
  source.addEventListener("input", () => {
    now[chosen].html = source.value;
    paintLast();
    takeAway();
  });
}

async function get(name) {
  const file = await fetch(name);
  if (!file.ok) throw new Error(`${name}: ${file.status}`);
  return file;
}

async function start() {
  const program = await get("past-us.wasm");
  ask = worker(await WebAssembly.compile(await program.arrayBuffer()));
  const answers = [];
  for (const word of ["shown", "compare"]) {
    const { code, line, said } = await ask(word);
    if (code !== 0) throw new Error(code === 2 ? firstLine(said) : "it broke");
    answers.push(JSON.parse(line));
  }
  const [{ steps }, first] = answers;
  usual = first;
  for (const step of steps) recorded[step.number] = step;
  // Until then a browser may still put another empty page into a frame.
  if (document.readyState !== "complete") await new Promise((done) => addEventListener("load", done, { once: true }));
  await Promise.all(Object.values(frames).map(prepare));
  reset();
  typing.observe(frames[LAST].contentDocument, { subtree: true, childList: true, characterData: true });
  frames[LAST].contentDocument.addEventListener("beforeinput", onlyText);
  // A link that can't be edited would lead the frame away, and then there is no last page any more.
  frames[LAST].contentDocument.addEventListener("click", (event) => event.target.closest?.("a, area") && event.preventDefault(), true);
  choose(1);
  listen();
  hint.textContent = usualHint();
  for (const button of $$("button[disabled]")) button.disabled = false;
  main.dataset.engine = "ready";
}

start().catch((error) => {
  main.dataset.engine = "failed";
  hint.replaceChildren(element("b", { class: "bad" }, "The comparison could not be started, so there is no answer here."), ` ${error.message ?? error}`);
});
