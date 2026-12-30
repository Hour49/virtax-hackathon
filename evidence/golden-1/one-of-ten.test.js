// node --test evidence/golden-1/one-of-ten.test.js: what one-of-ten.js does when something breaks, with made-up people and pages. No browser.
import assert from "node:assert/strict";
import { mkdtempSync, readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { differs, newLinks, oneOfTheTen } from "./one-of-ten.js";

const page = (text, ...links) => ({ text, links: links.map((one) => [one, one]), buttons: [], fields: [] });
const APP = { "/": page("home", "/assignments", "/messages"), "/assignments": page("tasks", "/assignment?id=5"), "/assignment?id=5": page("a task"), "/messages": page("messages") };
const WISHED = { ...APP, "/": page("home", "/assignments", "/messages", "/this-week"), "/this-week": page("this week") };

/** Runs a wish of a parent. `isBuilt`, the pages of the trial and of the own app after it, and the moment `when` at which somebody else's app is broken. */
async function runs({ isBuilt = true, trial = WISHED, own = WISHED, breaksAt } = {}) {
  const moments = [];
  const world = { now: APP };
  const tab = (pages) => {
    let at = "/";
    const frame = {
      url: () => `http://app.test${at}`,
      waitForNavigation: async () => {},
      evaluate: async (what, to) => {
        if (to) return void (at = new URL(to).pathname + new URL(to).search);
        assert.ok(pages[at], `${at} is an error page`);
        return structuredClone(pages[at]);
      },
    };
    return { frame, setViewportSize: async () => {}, close: async () => {} };
  };
  const person = (name, pages) => ({
    name,
    tab: async () => tab(pages()),
    inside: async (its) => its.frame,
    frameOf: async (its) => its.frame,
    hasTheApp: async () => {},
    picture: async () => {},
    remembersOurPages: async () => {},
    hasTheNormalApp: async (marks, when) => assert.notEqual(when, breaksAt, `broken: ${when}`),
  });
  const yes = person("parent-1", () => world.now);
  Object.assign(yes, {
    isBuilt,
    told: "We didn't build this wish. It only looks.",
    sendsTheWish: async () => {},
    opensTheTrial: async (marks, isOpened) => {
      await isOpened();
      yes.wishing = tab(trial);
      yes.tried = ["This week"];
    },
    decides: async () => void (world.now = own),
    opensTheApp: async () => ({ label: "Your version", seen: ["This week"] }),
  });
  const tools = {
    goes: async () => {},
    loads: (begin) => begin(),
    moment: async (name) => (moments.push(name), '["This week"]'),
    ok: () => {},
    mayNotHave: (isThere, what) => assert.ok(!isThere, what),
    tonight: async () => "2026-12-31T23:59",
    // As in people.js: the wish ends, and a look of somebody else is still under way.
    looksWhileItIsBuilt: async (who, orElse, isOver) => {
      await isOver();
      assert.notEqual(breaksAt, "the last look", "broken: the last look");
    },
    strangersGetNothing: async () => {},
  };
  const folder = mkdtempSync(join(tmpdir(), "one-of-ten-"));
  const stays = person("parent-2", () => APP);
  const error = await oneOfTheTen({ number: 3, yes, stays, app: "", folder, label: "Your version", OURS: [], NOT_BUILT: "", ...tools }).then(
    () => "",
    (why) => why.message,
  );
  return { moments, error, files: readdirSync(folder).sort() };
}

test("a wish goes through all its moments, and what its pages said is stored", async () => {
  const { moments, error, files } = await runs();
  assert.equal(error, "");
  assert.deepEqual(moments, ["before", "ready parent-1", "opened parent-1", "tried parent-1", 'kept parent-1 ["/","/this-week"]', "yes parent-1"]);
  assert.deepEqual(files, ["pages-before.json", "pages-own.json", "pages-trial.json"]);
});

test("the yes is told before anything that can end the run after it", async () => {
  const other = await runs({ breaksAt: "after the yes" });
  assert.match(other.error, /broken: after the yes/);
  assert.equal(other.moments.at(-1), 'kept parent-1 ["/","/this-week"]');
  const changed = await runs({ own: { ...WISHED, "/this-week": page("something else") } });
  assert.match(changed.error, /something else than the trial/);
  assert.equal(changed.moments.at(-1), 'kept parent-1 ["/","/this-week"]');
});

test("a wish that was not built is told, with the words of the page, before anything that can end the run", async () => {
  const { moments, error } = await runs({ isBuilt: false, breaksAt: "after the wish that was not built" });
  assert.match(error, /broken/);
  assert.deepEqual(moments, ["before", "not-built parent-1 We didn't build this wish. It only looks."]);
});

test("a last look of somebody else that breaks takes no result away", async () => {
  for (const [isBuilt, told] of [[true, "ready parent-1"], [false, "not-built parent-1 We didn't build this wish. It only looks."]]) {
    const { moments, error } = await runs({ isBuilt, breaksAt: "the last look" });
    assert.match(error, /broken: the last look/);
    assert.deepEqual(moments, ["before", told]);
  }
});

test("a trial that breaks comes after the moment at which the wish was ready", async () => {
  const { moments, error } = await runs({ trial: { ...WISHED, "/messages": undefined } });
  assert.match(error, /error page/);
  assert.deepEqual(moments, ["before", "ready parent-1", "opened parent-1"]);
});

test("a page of somebody else that changes is found", async () => {
  assert.deepEqual(differs(APP, { ...APP, "/messages": page("one more") }), ["/messages"]);
  assert.deepEqual(differs(APP, structuredClone(APP)), []);
  assert.deepEqual(newLinks(WISHED, APP), ["/this-week"]);
});
