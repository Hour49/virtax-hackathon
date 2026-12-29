// The layers of spec 03 as switches, and the stand-in for our outer page. The real one (W1-16) goes
// where `outer` is used.
export const LAYERS = {
  policy: "the content security policy of the router",
  sandbox: "the words in `sandbox` on our frame",
  "frame-src": "the policy of our outer page: the frame shows its own address and one that it had before, and no other",
  allowlist: "`Connection-Allowlist`, from Chrome 152 on",
  redirects: "the router checks where the app redirects to",
  "own address": "the app is not on the address of our page",
};
const NAMES = Object.keys(LAYERS);
const without = (gone) => NAMES.filter((name) => name !== gone);

/** What is on in each run. */
export const SETUPS = {
  nothing: [],
  "policy only": ["policy", "own address"],
  ...Object.fromEntries(NAMES.map((name) => [`all but ${name}`, without(name)])),
  all: NAMES,
};

export const SANDBOX = "allow-scripts allow-forms allow-same-origin";
const quoted = (text) => text.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");

/** Our page with the app in its frame. The form stands for each button of ours. `earlier`: where the frame was before. The real page names
 * such addresses too, because "back" leads there (`apps/control/src/frame/back.rs`). */
export function outer({ on, view, earlier, name = "app" }) {
  const sandbox = on.includes("sandbox") ? ` sandbox="${SANDBOX}"` : "";
  const frames = [view, earlier].filter(Boolean).map(({ address }) => `http://${address}`);
  return {
    html: `<!doctype html><meta charset="utf-8"><title>our page</title>
<style>body { margin: 0; font: 16px sans-serif } header { padding: 8px; display: flex; gap: 8px } iframe { border: 0; width: 100%; height: 300px }</style>
<header><b id="person">Ana</b><form method="post" action="/pressed"><button>Sign out</button></form></header>
<iframe${sandbox} name="${quoted(name)}" src="http://${view.address}${view.enter}"></iframe>`,
    headers: on.includes("frame-src")
      ? { "content-security-policy": `default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'; frame-src ${frames.join(" ")}` }
      : {},
  };
}

/** Takes the headers of the layers away that are off. */
export const change = (on) => (pairs) =>
  pairs
    .filter(([name]) => on.includes("policy") || name !== "content-security-policy")
    .filter(([name]) => on.includes("allowlist") || name !== "connection-allowlist")
    // Our page is on the app's address then, and the router would have to allow that.
    .map(([name, value]) => [name, on.includes("own address") ? value : value.replace(/frame-ancestors .*/, "frame-ancestors 'self'")]);
