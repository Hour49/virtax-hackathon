// Films one tab for a video: the pictures that Chromium draws of it, each with its time. It only looks: the people click and
// check as without it, and whatever goes wrong here is written down and stops nobody.
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Letters of 16 points are 24 pixels then. The picture is only that large if the browser AND the context have it. */
const SCALE = 1.5;
export const BROWSER = { args: [`--force-device-scale-factor=${SCALE}`] };
export const CONTEXT = { deviceScaleFactor: SCALE };

/** How long the pointer is on its way, how long it stands before the click, and the time for one letter, in milliseconds. */
const [WAY, STANDS, LETTER] = [700, 250, 60];
/** So long a page that somebody has to read stays in the film before anybody goes on, in milliseconds. */
const READ = 3_000;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** In the page: the pointer goes from its last place to this one. It lies above everything, and no click hits it. */
function pointer({ from, to, way }) {
  let it = document.getElementById("film-pointer");
  if (!it) {
    it = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    it.id = "film-pointer";
    it.setAttribute("viewBox", "0 0 24 24");
    it.setAttribute("aria-hidden", "true");
    const arrow = document.createElementNS("http://www.w3.org/2000/svg", "path");
    for (const [name, value] of Object.entries({ d: "M2 1v18l5-5 3 8 3.5-1.5-3-7.5h7z", fill: "#111", stroke: "#fff", "stroke-width": "1.5" })) arrow.setAttribute(name, value);
    it.append(arrow);
    Object.assign(it.style, { position: "fixed", left: "-2px", top: "-1px", width: "26px", height: "26px", zIndex: "2147483647", pointerEvents: "none" });
    document.documentElement.append(it);
  }
  const at = ({ x, y }) => ({ transform: `translate(${x}px, ${y}px)` });
  it.animate([at(from), at(to)], { duration: way, easing: "ease-in-out", fill: "forwards" });
}

/**
 * Into this folder: 00001.jpg ..., `times` (a name and seconds since 1970 in each line, the last one is "end"; a moment that somebody
 * looks for is "mark", the seconds and its words), and `text`, which is what stood on the pages, so that somebody can search it. A picture can't be searched.
 */
export async function films(tab, folder) {
  mkdirSync(folder, { recursive: true });
  const writes = (file, line) => appendFileSync(join(folder, file), `${line}\n`);
  const orSays = (what) => (error) => writes("trouble", `${what}: ${error.message.split("\n")[0]}`);
  let [count, wakes, isOver] = [0, () => {}, false];

  const reads = async (frame) => {
    await frame.waitForLoadState();
    writes("text", `== ${frame.url()}\n${await frame.locator("body").innerText()}`);
  };
  // The next page can come before this one is read.
  tab.on("framenavigated", (frame) => reads(frame).catch(orSays("a page was gone before it was read")));

  const browser = await tab.context().newCDPSession(tab);
  browser.on("Page.screencastFrame", ({ data, metadata, sessionId }) => {
    // One that was on its way can come after the end, and film.py takes a film without an end for one that was cut off.
    if (isOver) return;
    const name = `${String(++count).padStart(5, "0")}.jpg`;
    writeFileSync(join(folder, name), Buffer.from(data, "base64"));
    writes("times", `${name} ${metadata.timestamp}`);
    wakes();
    browser.send("Page.screencastFrameAck", { sessionId }).catch(orSays(name));
  });
  // Each page of ours is a new one, so the pointer has to come back. A page that is gone again needs none.
  let at = { x: tab.viewportSize().width * 0.6, y: tab.viewportSize().height * 0.6 };
  const goesTo = (to, way) => tab.evaluate(pointer, { from: at, to, way }).then(() => (at = to));
  tab.on("domcontentloaded", () => goesTo(at, 0).catch(() => {}));
  const { width, height } = tab.viewportSize();
  const size = { maxWidth: width * SCALE, maxHeight: height * SCALE };
  const starts = () => browser.send("Page.startScreencast", { format: "jpeg", quality: 95, ...size });
  await starts();

  return {
    marks: (words) => writes("times", `mark ${Date.now() / 1000} ${words}`),
    /** A page that somebody has to read: marked once it is drawn, and then it stays for a while. */
    async stands(words) {
      await this.isDrawn();
      this.marks(words);
      await pause(READ);
    },
    /** The pointer goes to the middle of it, as a person would before a click. */
    async pointsAt(target) {
      await target.scrollIntoViewIfNeeded();
      const { x, y, width: wide, height: high } = await target.boundingBox();
      await goesTo({ x: x + wide / 2, y: y + high / 2 }, WAY);
      await pause(WAY + STANDS);
    },
    /** Letter by letter, so that somebody can read along. */
    async types(field, words) {
      await field.focus();
      this.marks("the first letter");
      await field.pressSequentially(words, { delay: LETTER });
    },
    /** Until there is a picture of what stands there now, or for 3 seconds. */
    async isDrawn() {
      // A page that stands still sends none, but each start does.
      await browser.send("Page.stopScreencast").catch(orSays("a picture"));
      const comes = new Promise((done) => (wakes = done));
      const over = setTimeout(() => (writes("trouble", "no new picture in 3 seconds"), wakes()), 3_000);
      await starts().catch(orSays("a picture"));
      await comes;
      clearTimeout(over);
    },
    async ends() {
      await this.isDrawn();
      await browser.send("Page.stopScreencast").catch(orSays("the end"));
      isOver = true;
      writes("times", `end ${Date.now() / 1000}`);
      return count;
    },
  };
}
