// One of the ten wishes of evidence/plans/wishes.md on virtax: the people of live.sh with WISH=N. people.js starts it when both have signed in.
// Nobody knows before what the AI builds, so nothing here says if the wish is right. Its person opens the pages of their role before the wish, in the
// trial and after the yes, and each page or link that only the wish has. What stood there goes into FOLDER/pages-*.json, with pictures.
// What has to hold: their own app shows what the trial showed, and somebody with the same role has the same pages as before, all the time.
import assert from "node:assert/strict";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

/** Where people of this role read something. Task 5 has steps, and task 1 is old. */
const PAGES = {
  teacher: ["/", "/assignments", "/assignment?id=5", "/submissions", "/new-assignment", "/messages"],
  pupil: ["/", "/assignments", "/assignment?id=5", "/assignment?id=1", "/messages"],
  parent: ["/", "/assignments", "/assignment?id=5", "/messages"],
};
/** So many pages that only the wish has are opened. A list can have a link in each row. */
const MOST_NEW = 8;
const FORM = "after the form with a second task on one day";

/** What a person can read and use on this page. The clock of the school goes on, so its time is left out. */
export function reads() {
  const plain = (text) => text.replace(/\s+/g, " ").trim();
  const fields = [...document.querySelectorAll("input:not([type=hidden]), select, textarea")];
  return {
    text: document.body.innerText.replace(/School time: .*/g, "School time: (now)"),
    links: [...document.querySelectorAll("a[href]")].map((one) => [plain(one.innerText), one.getAttribute("href")]),
    buttons: [...document.querySelectorAll("button")].map((one) => plain(one.innerText)),
    fields: fields.map((one) => [plain(one.labels?.[0]?.innerText ?? ""), one.type, one.type === "checkbox" ? String(one.checked) : one.value]),
  };
}

/** The addresses of the app that a link leads to, without the ones that these pages have too. */
export function newLinks(pages, known) {
  const of = (all) => Object.values(all).flatMap((page) => page.links.map(([, address]) => address.split("#")[0]));
  const old = new Set([...of(known), ...Object.keys(known)]);
  return [...new Set(of(pages))].filter((address) => address.startsWith("/") && !old.has(address));
}

/** The pages that are not the same in both. */
export const differs = (one, other) =>
  [...new Set([...Object.keys(one), ...Object.keys(other)])].filter((name) => JSON.stringify(one[name]) !== JSON.stringify(other[name]));

export async function oneOfTheTen({ number, yes, stays, app, folder, label, OURS, NOT_BUILT, ...tools }) {
  const { goes, loads, moment, ok, mayNotHave, tonight, looksWhileItIsBuilt, strangersGetNothing } = tools;
  const role = yes.name.split("-")[0];
  assert.ok(PAGES[role] && stays.name.startsWith(`${role}-`), "both people need the same role");

  const opens = async (who, frame, address) => {
    const whole = new URL(address, frame.url()).href;
    await loads(
      () => Promise.all([frame.waitForNavigation(), frame.evaluate((to) => location.assign(to), whole)]),
      () => frame.goto(whole),
    );
    await who.hasTheApp(frame, (heading) => !OURS.includes(heading));
    return frame.evaluate(reads);
  };
  /** Every page of the role, and with `known` those that only the wish has. With `name`, each gets a picture. */
  const walks = async (who, tab, known, name) => {
    await tab.setViewportSize({ width: 1280, height: 1600 });
    // In the tab of the trial, `sees` has left the first page already.
    const frame = await (tab === who.wishing ? who.frameOf(tab) : who.inside(tab));
    const pages = {};
    const visits = async (address) => {
      pages[address] = await opens(who, frame, address);
      if (name) await who.picture(tab, `${name}${address.replace(/[^a-z0-9]+/gi, "-").slice(0, 40)}`);
    };
    for (const address of PAGES[role]) await visits(address);
    for (let opened = 0; known; opened++) {
      const next = newLinks(pages, known).find((address) => !Object.hasOwn(pages, address));
      if (!next) break;
      if (opened === MOST_NEW) {
        console.log(`            the wish has more than ${MOST_NEW} new pages. The others were not opened`);
        break;
      }
      await visits(next);
    }
    if (known && number === 10) pages[FORM] = await fillsTheForm(frame, name);
    return pages;
  };
  const inANewTab = async (who, ...more) => {
    const tab = await who.tab();
    await goes(tab, app);
    const pages = await walks(who, tab, ...more);
    await tab.close();
    return pages;
  };
  const keeps = (name, what) => writeFileSync(join(folder, `pages-${name}.json`), `${JSON.stringify(what, null, 1)}\n`);

  // Wish 10 shows nothing before somebody sets a second task for one day.
  const day = new Date(Date.parse(`${await tonight()}Z`) + 20 * 86_400_000).toISOString().slice(0, 10);
  const first = "Count the clouds";
  const fillsTheForm = async (frame, name) => {
    await opens(yes, frame, "/new-assignment");
    await frame.getByLabel("Class", { exact: true }).selectOption("class-7a");
    await frame.getByLabel("Title", { exact: true }).fill("Count the stars");
    await frame.getByLabel("Instructions", { exact: true }).fill("Write down what you see.");
    await frame.getByLabel("Deadline", { exact: true }).fill(`${day}T09:30`);
    await Promise.all([frame.waitForNavigation(), frame.getByRole("button", { name: "Set assignment", exact: true }).click()]);
    await yes.hasTheApp(frame, (heading) => !OURS.includes(heading));
    await yes.picture(frame.page(), `${name}-form`);
    return frame.evaluate(reads);
  };
  if (number === 10) {
    const tab = await yes.tab();
    await goes(tab, app);
    await yes.sets(await yes.inside(tab), "class-7a", first, `${day}T16:00`);
    await tab.close();
  }

  const before = await inANewTab(yes);
  const theirs = await inANewTab(stays);
  keeps("before", before);
  await stays.remembersOurPages();
  const staysTheSame = async (marks, when) => {
    await stays.hasTheNormalApp(marks, when);
    const other = differs(theirs, await inANewTab(stays));
    mayNotHave(other.length, `${stays.name} has other pages than before the wish, ${when}: ${other}`);
    ok(`${when}: all ${Object.keys(theirs).length} pages of ${stays.name}, also a ${role}, are as before the wish`);
  };
  await yes.hasTheNormalApp([], "before");
  await staysTheSame([], "before");
  await moment("before");

  await yes.sendsTheWish();
  // Each result is stored as soon as it is known, and only then comes what can end this run.
  let marks = [];
  await looksWhileItIsBuilt(yes, NOT_BUILT, async () => {
    if (yes.isBuilt) marks = JSON.parse(await moment(`ready ${yes.name}`));
    else await moment(`not-built ${yes.name} ${yes.told}`);
  });
  if (!yes.isBuilt) {
    await staysTheSame([], "after the wish that was not built");
    await yes.hasTheNormalApp([], "after the wish that was not built");
    return;
  }
  await staysTheSame(marks, "when it is ready");

  // `control` starts the machine of the trial when somebody opens it.
  await yes.opensTheTrial(marks, () => moment(`opened ${yes.name}`));
  const tried = await walks(yes, yes.wishing, before, "trial");
  keeps("trial", tried);
  const changed = differs(before, tried).filter((name) => name !== FORM);
  // A save is refused in a trial, so only the wish can name the first task there.
  if (tried[FORM]?.text.includes(first)) changed.push(FORM);
  console.log(`            what a program can see of the wish in the trial: ${changed.length ? changed.join(", ") : "nothing"}`);
  await staysTheSame(marks, "during the trial");
  await strangersGetNothing(yes, marks);
  await moment(`tried ${yes.name}`);

  await yes.decides("Yes, keep it", "Keep it", "This is your app now");
  await moment(`kept ${yes.name} ${JSON.stringify(changed)}`);
  const own = await yes.opensTheApp(marks, "own");
  assert.deepEqual(own, { label, seen: yes.tried });
  const kept = await inANewTab(yes, before, "own");
  keeps("own", kept);
  // What a save says in a trial and after it is not the same.
  const other = differs(tried, kept).filter((name) => name !== FORM);
  assert.deepEqual(other, [], "their own app shows something else than the trial did");
  ok(`after the yes: ${yes.name} has their version, our bar says so, and ${Object.keys(kept).length} pages of it are as in the trial`);
  await staysTheSame(marks, "after the yes");
  await moment(`yes ${yes.name}`);
}
