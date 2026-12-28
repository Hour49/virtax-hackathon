// Somebody else uses the change that its author has kept (spec 13): the people of live.sh with SHARED=yes. people.js starts it after the author's yes.
// They click what stands on our pages without scripts, and at eight moments they only tell what they saw, as "@ shared MOMENT JSON". then-shared.sh
// knows what is right. The six checks here are the ones that people.js has for each wish.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { request } from "node:http";

const [OTHERS, TRY, SHARING, USE] = ["/others", "/others/try", "/sharing", "/use"];
/** No version has this ID. */
const NOBODYS = "0".repeat(32);
const plain = (text) => text.replace(/\s+/g, " ").trim();
const seen = async (tab, response) => ({ status: response.status(), text: plain(await tab.locator("body").innerText()), html: await tab.content() });
const clicks = async (tab, button) => (await Promise.all([tab.waitForNavigation(), button.click()]))[0];
const presses = (tab, name) => clicks(tab, tab.getByRole("button", { name, exact: true }));

/** In the page of the owner: what stands there of the code, and where. `<strong>U+00A0</strong>` is ours, and stands for that character. */
function code() {
  const text = (node) =>
    [...node.childNodes].map((one) => (one.nodeName === "STRONG" ? String.fromCodePoint(parseInt(one.textContent.slice(2), 16)) : one.textContent)).join("");
  const [button, boxes, files] = [[...document.querySelectorAll("button")].find((one) => one.textContent === "Open it"), [...document.querySelectorAll("pre.code")], []];
  for (const heading of document.querySelectorAll("h3")) {
    const [, kind, file] = text(heading).match(/^(New|Changed): (.*)$/s) ?? [];
    if (!kind) continue;
    const its = [];
    for (let next = heading.nextElementSibling; next && !["H2", "H3"].includes(next.nodeName); next = next.nextElementSibling) if (next.matches("pre.code")) its.push(text(next));
    files.push(kind === "New" ? { file, goes: null, comes: its[0] } : { file, goes: its[0], comes: its[1] });
  }
  return {
    build: button?.form.elements.build?.value ?? "",
    files,
    boxes: boxes.length,
    boxes_above: boxes.filter((one) => button && one.getBoundingClientRect().bottom <= button.getBoundingClientRect().top).length,
    scrolls: boxes.filter((one) => one.scrollHeight > one.clientHeight || one.scrollWidth > one.clientWidth).length,
  };
}

export async function othersUseItToo({ author, joins, owner, teacher, pupil, marks, app, label, labelled, goes, moment, ok, rowsFor }) {
  const manage = labelled("manage");
  const tells = (name, said) => moment(`shared ${name} ${JSON.stringify(said)}`);
  const opens = async (who, path) => {
    const tab = await who.tab();
    const page = await seen(tab, await goes(tab, labelled("manage", path)));
    await tab.close();
    return page;
  };
  const each = async (people, path) => Object.fromEntries(await Promise.all(people.map(async (who) => [who.name, await opens(who, path)])));
  /** The hidden field of our forms follows from the cookie of this browser (`deed_form` in apps/control/src/frame/manage.rs). */
  const field = async (who, deed) => {
    const key = (await who.context.cookies(manage)).find((one) => one.name === "__Host-session");
    assert.ok(key, `${who.name} has no session on manage`);
    return { key: `${key.name}=${key.value}`, id: createHash("sha256").update(`deed at manage ${key.value} ${deed}`).digest("hex") };
  };
  /** A form that stands on no page of theirs, with the right field. Otherwise only our form check would answer. */
  const madeUp = async (who, path, deed, version) => {
    const { key, id } = await field(who, `${deed} ${version}`);
    const { host, origin, port } = new URL(manage);
    const body = new URLSearchParams({ _form_id: id, version }).toString();
    const headers = { host, origin, cookie: key, "content-type": "application/x-www-form-urlencoded", "content-length": Buffer.byteLength(body) };
    return new Promise((done, failed) => {
      const sent = request({ host: "127.0.0.1", port, path, method: "POST", headers }, async (answer) => {
        let html = "";
        for await (const part of answer.setEncoding("utf8")) html += part;
        done({ status: answer.statusCode, text: plain(html.replace(/<(style|script)\b.*?<\/\1>/gs, " ").replace(/<[^>]*>/g, " ")) });
      });
      sent.on("error", failed).end(body);
    });
  };

  await tells("before", { others: await each([joins, teacher, pupil], OTHERS) });

  const own = await author.tab();
  await goes(own, labelled("manage", OTHERS));
  const question = await Promise.all([own.waitForNavigation(), own.getByRole("link", { name: "Let others use it too", exact: true }).click()]);
  const version = new URL(own.url()).searchParams.get("version");
  const asked = await seen(own, question[0]);
  await author.picture(own, "lets-others");
  await presses(own, "Let others use it too");
  await own.close();
  await tells("offered", { question: asked, others: await each([joins], OTHERS), owners_page: await each([author, joins, teacher, pupil], SHARING) });

  const reads = await owner.tab();
  const page = await seen(reads, await goes(reads, labelled("manage", SHARING)));
  await owner.picture(reads, "reads");
  await tells("read", { page, ...(await reads.evaluate(code)) });
  const opened = await seen(reads, await presses(reads, "Open it"));

  const offer = await joins.tab();
  const offered = await seen(offer, await goes(offer, labelled("manage", OTHERS)));
  await joins.picture(offer, "is-offered");
  const form = offer.locator(`form[action="${TRY}"] [name="_form_id"]`);
  const others = { [joins.name]: offered, ...(await each([teacher, pupil], OTHERS)) };
  const computed = (await field(joins, `try ${version}`)).id;
  const made = {};
  for (const who of [teacher, pupil]) made[who.name] = { this: await madeUp(who, TRY, "try", version), nobodys: await madeUp(who, TRY, "try", NOBODYS) };
  await tells("opened", { page: opened, others, field: { computed, on_the_page: (await form.count()) ? await form.first().inputValue() : "" }, made_up: made });

  await presses(offer, `Try it: ${author.words}`);
  const rows = await rowsFor(joins);
  const trial = await joins.tab();
  await goes(trial, labelled("try"));
  assert.deepEqual(await joins.sees(trial, marks), author.tried);
  await joins.picture(trial, "tries");
  joins.hasTheRows(rows, "during the trial of somebody else's change");
  await joins.hasTheNormalApp(marks, "during the trial of somebody else's change");
  await tells("tries", {});

  const keep = await seen(offer, await goes(offer, labelled("manage", "/trial/yes")));
  await joins.picture(offer, "reads-what-it-can-do");
  await presses(offer, "Keep it");
  const has = await joins.opensTheApp(marks, "uses-it-too");
  await author.opensTheApp(marks);
  for (const who of [teacher, pupil]) await who.hasTheNormalApp(marks, "after somebody else's yes to a change");
  await tells("joined", { question: keep, label: has.label, pages: { [author.name]: author.read, [joins.name]: joins.read } });

  const back = await seen(reads, await presses(reads, "Take it back"));
  await owner.picture(reads, "took-it-back");
  const next = await joins.tab();
  const opensIt = async () => {
    await goes(next, app);
    return { label: plain(await next.locator(".whose").innerText()), text: plain(await next.locator("body").innerText()) };
  };
  const after = await opensIt();
  await joins.picture(next, "after-the-no");
  await tells("taken-back", {
    page: back,
    app: after,
    list: await opens(joins, "/?app"),
    made_up: { try: await madeUp(joins, TRY, "try", version) },
  });

  // First to the normal app: our server ends a request to go where somebody already is, before it asks who may go there.
  await goes(offer, labelled("manage", "/?app"));
  await clicks(offer, offer.locator(`form[action="${USE}"]`).filter({ has: offer.locator('[name="version"][value="main"]') }).getByRole("button"));
  const goesBack = { this: await madeUp(joins, USE, "use", version), nobodys: await madeUp(joins, USE, "use", NOBODYS) };
  await tells("goes-back", { made_up: goesBack, app: await opensIt() });
  for (const tab of [offer, trial, next, reads]) await tab.close();

  const kept = await author.opensTheApp(marks, "keeps-theirs");
  assert.deepEqual([kept.label, kept.seen], [label, author.tried]);
  ok(`after the owner's no: ${author.name} has their version, with all that was in the trial, and our bar says so`);
  await pupil.hasTheNormalApp(marks, "after the owner's no");
}
