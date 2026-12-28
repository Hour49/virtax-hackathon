"use strict";
// The wish widget (spec 12). It shows what our server answers at `/wish`, and decides nothing by itself. It listens to no
// messages, keeps nothing in the browser, and takes no address from an answer.
(() => {
  const side = document.querySelector(".wish-side");
  const [button, panel, close, status] = [".wish-button", ".wish-panel", ".wish-close", ".wish-says"].map((one) => side.querySelector(one));
  // Without scripts nothing ever stands in it, so it is no status then.
  status.setAttribute("role", "status");
  // Each question names the frame that stands beside the panel. The address is from our page.
  const app = document.querySelector("iframe");
  const view = new URL(app.src).hostname.split(".")[0];
  const WISH = `/wish?view=${view}`;
  const LOST = "We don't know if it arrived. Press it again: it counts only once.";
  // Only the last question may change the panel, and nothing that was asked before it.
  let turn = 0;
  let timer = 0;
  // A version knows where the strip appears, and could have a "Next" of its own there. So "Keep it" counts only after it was in
  // sight for this long, in one piece. Starting value.
  const SIGHT = 500;
  let sight = 0;
  // What they have typed so far, for the next field: on the way to a place, no field is there for a while.
  let typedSoFar = "";
  // The second frame, while they point at a place: a copy of their page in which the names are links of ours.
  let copy = null;

  const piece = () => panel.querySelector("section.wish");
  const isBusy = () => panel.hasAttribute("aria-busy");
  const isTyped = () => [...panel.querySelectorAll("textarea")].some((one) => one.value !== one.defaultValue);

  async function ask(path, form) {
    const answer = await fetch(path, form ? { method: "POST", body: form, redirect: "error" } : { redirect: "error" });
    // A document that runs nothing and loads nothing.
    const page = new DOMParser().parseFromString(await answer.text(), "text/html");
    return { next: page.querySelector("section.wish"), title: page.querySelector("h1")?.textContent };
  }

  function again() {
    clearTimeout(timer);
    const seconds = Number(piece()?.dataset.again);
    if (seconds > 0) timer = setTimeout(looksAgain, seconds * 1000);
  }

  // Nobody asks for a tab that nobody sees. `visibilitychange` goes on with it.
  function looksAgain() {
    if (!document.hidden) look(WISH, { quietly: true });
  }

  /** The strip has just come into sight, or it is out of it. */
  function seesAnew() {
    clearTimeout(sight);
    const keep = panel.querySelector('form[action="/trial/yes"] button');
    keep?.setAttribute("aria-disabled", "true");
    if (keep && !panel.hidden && !document.hidden) sight = setTimeout(() => keep.removeAttribute("aria-disabled"), SIGHT);
  }

  /** Each code opens one copy, and it stands there until the panel is about something else. */
  function points({ state, code }) {
    if (code || !["point", "note"].includes(state)) {
      copy?.remove();
      copy = null;
    }
    if (!code) return;
    copy = document.createElement("iframe");
    copy.className = "wish-copy";
    copy.title = "A copy of this page. The names in it are links";
    // No scripts, and no forms.
    copy.setAttribute("sandbox", "allow-same-origin");
    // It has loaded something, and more than that nobody hears here. Our server knows what it was.
    copy.addEventListener("load", () => look(`${WISH}&pointed`));
    copy.src = `${side.dataset.point}/_enter?code=${encodeURIComponent(code)}`;
    app.after(copy);
  }

  function show(next) {
    const before = piece();
    const { state, button: words } = next.dataset;
    if (before && before.dataset.state !== state) status.textContent = words;
    button.querySelector("span").textContent = words;
    button.dataset.state = state;
    button.toggleAttribute("data-news", "news" in next.dataset);
    if (before) before.replaceWith(next);
    else panel.append(next);
    side.hidden = false;
    points(next.dataset);
    seesAnew();
    document.documentElement.classList.add("has-widget");
  }

  const focus = () => (panel.querySelector("textarea:not([readonly])") ?? panel.querySelector("h2")).focus({ preventScroll: true });

  function opens(isOpen) {
    panel.hidden = !isOpen;
    button.hidden = isOpen;
    seesAnew();
    if (isOpen && button.hasAttribute("data-news")) {
      button.removeAttribute("data-news");
      // Only this browser remembers it. If that fails, the dot comes again.
      ask(`${WISH}&read`).catch(() => {});
    }
  }

  /** What went wrong, above the form that still has every word in it. */
  function complain(words) {
    let line = panel.querySelector(".problem");
    if (!line) {
      line = document.createElement("p");
      line.className = "problem";
      piece().querySelector("h2").after(line);
    }
    line.setAttribute("role", "alert");
    line.textContent = words;
  }

  /** `quietly`: nobody asked for it, so nothing that they do is disturbed. */
  async function look(path, { quietly = false } = {}) {
    // The answer to the form is the one that counts, and it would be replaced.
    if (isBusy()) return;
    const mine = ++turn;
    try {
      const { next } = await ask(path);
      if (mine !== turn || !next) return;
      // Nothing was clicked yet.
      if (next.dataset.state === "point" && !next.dataset.code) return;
      if (quietly && isTyped()) return;
      const hadFocus = panel.contains(document.activeElement);
      typedSoFar = panel.querySelector("textarea:not([readonly])")?.value ?? typedSoFar;
      if (quietly && piece()?.isEqualNode(next)) return;
      show(next);
      const field = panel.querySelector("textarea:not([readonly])");
      // On `app`, words of before can stand there already, and what they have typed since is newer.
      if (!quietly && field && typedSoFar && (side.dataset.point || !field.value)) field.value = typedSoFar;
      if (!quietly || (hadFocus && !panel.hidden)) focus();
      goes(next.dataset);
    } catch {
      if (mine === turn && !quietly) complain("We can't reach our server right now. Please try again.");
    } finally {
      if (mine === turn) again();
    }
  }

  async function send(form, pressed) {
    const mine = ++turn;
    clearTimeout(timer);
    panel.setAttribute("aria-busy", "true");
    try {
      const { next, title } = await ask(form.getAttribute("action"), new URLSearchParams(new FormData(form, pressed)));
      if (!next) return complain(title ?? LOST);
      show(next);
      typedSoFar = "";
      focus();
      goes(next.dataset);
    } catch {
      complain(LOST);
    } finally {
      panel.removeAttribute("aria-busy");
      if (mine === turn) again();
    }
  }

  /** If the frame has to show something else now. The address is from our page. What comes behind it says only what the panel begins with there. */
  function goes({ goes: to, state }) {
    if (to === "app") location.assign(side.dataset.app + (["kept", "over"].includes(state) ? `#${state}` : ""));
    if (to === "try") location.assign("/");
  }

  button.addEventListener("click", () => {
    opens(true);
    focus();
  });
  close.addEventListener("click", () => {
    opens(false);
    button.focus();
    // The copy would stand there and nobody would know why. It is "Stop", then.
    if (copy) look(WISH);
  });
  side.addEventListener("keydown", (event) => event.key === "Escape" && !panel.hidden && close.click());
  panel.addEventListener("submit", (event) => {
    event.preventDefault();
    if (event.target.querySelector("[aria-disabled]")) return;
    if (!isBusy()) send(event.target, event.submitter);
  });
  panel.addEventListener("click", (event) => {
    const to = event.target.closest("a")?.getAttribute("href");
    if (!to?.startsWith("/wish?")) return;
    event.preventDefault();
    if (isBusy()) return;
    // Whatever they want now, it isn't in this copy any more. And what it still loads must not come in between.
    points({});
    look(to);
  });
  document.addEventListener("visibilitychange", () => {
    seesAnew();
    if (piece()?.dataset.again) looksAgain();
  });

  async function begins() {
    const came = location.hash;
    if (came) history.replaceState(null, "", location.pathname + location.search);
    await look(came === "#kept" ? `${WISH}&kept` : came === "#over" ? `${WISH}&read` : WISH, { quietly: true });
    // The change has to be seen, so on `try` only the small strip is open, and it takes no focus.
    if (["kept", "trying"].includes(piece()?.dataset.state)) opens(true);
  }
  const began = begins();
  // The first answer can be from before the app was there. Then they could not keep the change on `try`, and not point on `app`.
  app.addEventListener("load", async () => {
    await began;
    const waits = piece()?.dataset.state === "trying" && !panel.querySelector('form[action="/trial/yes"]');
    if (waits) look(WISH, { quietly: true });
    if (cantPoint()) offersToPoint().catch(() => {});
  });

  const POINTS = 'a[href$="&point"]';
  function cantPoint() {
    const form = panel.querySelector('form[action="/wish"]');
    return form && !panel.querySelector(POINTS) ? form : null;
  }

  /** Only the link comes in, so what they are typing stays as it is. */
  async function offersToPoint() {
    const { next } = await ask(WISH);
    const line = next?.querySelector(POINTS)?.closest("p");
    if (line) cantPoint()?.after(line);
  }
})();
