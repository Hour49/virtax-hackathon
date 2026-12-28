"use strict";
// The wish widget (spec 12). It shows what our server answers at `/wish`, and decides nothing by itself. It listens to no
// messages, keeps nothing in the browser, and takes no address from an answer.
(() => {
  const side = document.querySelector(".wish-side");
  const [button, panel, close, status] = [".wish-button", ".wish-panel", ".wish-close", ".wish-says"].map((one) => side.querySelector(one));
  // Without scripts nothing ever stands in it, so it is no status then.
  status.setAttribute("role", "status");
  const WISH = "/wish";
  const LOST = "We don't know if it arrived. Press it again: it counts only once.";
  // Only the last question may change the panel, and nothing that was asked before it.
  let turn = 0;
  let timer = 0;

  const piece = () => panel.querySelector("section.wish");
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
    document.documentElement.classList.add("has-widget");
  }

  const focus = () => (panel.querySelector("textarea:not([readonly])") ?? panel.querySelector("h2")).focus({ preventScroll: true });

  function opens(isOpen) {
    panel.hidden = !isOpen;
    button.hidden = isOpen;
    if (isOpen && button.hasAttribute("data-news")) {
      button.removeAttribute("data-news");
      // Only this browser remembers it. If that fails, the dot comes again.
      ask(`${WISH}?read`).catch(() => {});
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
    const mine = ++turn;
    try {
      const { next } = await ask(path);
      if (mine !== turn || !next) return;
      if (quietly && isTyped()) return;
      const hadFocus = panel.contains(document.activeElement);
      if (quietly && piece()?.isEqualNode(next)) return;
      show(next);
      if (!quietly || (hadFocus && !panel.hidden)) focus();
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
      focus();
      if (next.dataset.goes === "app") goes(next.dataset.state);
    } catch {
      complain(LOST);
    } finally {
      panel.removeAttribute("aria-busy");
      if (mine === turn) again();
    }
  }

  /** The address is from our page. What comes behind it says only what the panel begins with there. */
  function goes(state) {
    location.assign(side.dataset.app + (["kept", "over"].includes(state) ? `#${state}` : ""));
  }

  button.addEventListener("click", () => {
    opens(true);
    focus();
  });
  close.addEventListener("click", () => {
    opens(false);
    button.focus();
  });
  side.addEventListener("keydown", (event) => event.key === "Escape" && !panel.hidden && close.click());
  panel.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!panel.hasAttribute("aria-busy")) send(event.target, event.submitter);
  });
  panel.addEventListener("click", (event) => {
    const to = event.target.closest("a")?.getAttribute("href");
    if (to !== WISH && !to?.startsWith(`${WISH}?`)) return;
    event.preventDefault();
    look(to);
  });
  document.addEventListener("visibilitychange", () => piece()?.dataset.again && looksAgain());

  async function begins() {
    const came = location.hash;
    if (came) history.replaceState(null, "", location.pathname + location.search);
    await look(came === "#kept" ? `${WISH}?kept` : came === "#over" ? `${WISH}?read` : WISH, { quietly: true });
    // The change has to be seen, so on `try` only the small strip is open, and it takes no focus.
    if (["kept", "trying"].includes(piece()?.dataset.state)) opens(true);
  }
  begins();
})();
