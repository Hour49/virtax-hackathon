// Films one tab for a video: the pictures that Chromium draws of it, each with its time. It only looks: the people click and
// check as without it, and whatever goes wrong here is written down and stops nobody.
import { appendFileSync, mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Letters of 16 points are 24 pixels then. The picture is only that large if the browser AND the context have it. */
const SCALE = 1.5;
export const BROWSER = { args: [`--force-device-scale-factor=${SCALE}`] };
export const CONTEXT = { deviceScaleFactor: SCALE };

/**
 * Into this folder: 00001.jpg ..., `times` (a name and seconds since 1970 in each line, the last one is "end"), and
 * `text`, which is what stood on the pages, so that somebody can search it. A picture can't be searched.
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
  const { width, height } = tab.viewportSize();
  const size = { maxWidth: width * SCALE, maxHeight: height * SCALE };
  const starts = () => browser.send("Page.startScreencast", { format: "jpeg", quality: 95, ...size });
  await starts();

  return {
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
