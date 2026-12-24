// The addresses of spec 03 on this computer: a front that sends `app` and `manage` to a stand-in for
// our outer page, and every other label to the real router (`apps/control/tests/frame/serve`), behind
// which the fakes run. The front also takes single layers of protection away.
import { spawn } from "node:child_process";
import { once } from "node:events";
import http from "node:http";
import { createInterface } from "node:readline";

// The same folder as cargo's.
const TARGET = process.env.CARGO_TARGET_DIR ?? new URL("../../target", import.meta.url).pathname;
const PROGRAM = `${TARGET}/debug/examples/frame-stage`;
// Node would refuse big cookies before the router sees them.
const MOST_HEADER_BYTES = 4 << 20;
const MOST_REQUESTS = 3_000;
const OURS = ["app", "try", "manage"];

/** The program with the router: one JSON line in, one line back, in order. */
class Program {
  constructor(host, scripts) {
    this.child = spawn(PROGRAM, [host, ...(scripts ? ["scripts"] : [])], { stdio: ["pipe", "pipe", "inherit"] });
    this.waiting = [];
    this.first = new Promise((done, fail) => this.waiting.push({ done, fail }));
    createInterface({ input: this.child.stdout }).on("line", (line) => this.waiting.shift().done(JSON.parse(line)));
    const ended = () => this.waiting.splice(0).forEach(({ fail }) => fail(new Error("the program with the router has ended")));
    this.child.on("exit", ended).on("error", ended);
  }
  ask(command) {
    return new Promise((done, fail) => {
      this.waiting.push({ done, fail });
      this.child.stdin.write(`${JSON.stringify(command)}\n`);
    });
  }
}

const pairs = (raw) => raw.flatMap((name, i) => (i % 2 ? [] : [[name.toLowerCase(), raw[i + 1]]]));

/**
 * @param name what comes after the label, without a port: `localhost` or `v.localhost`
 * @param outer `(label, path) => { html, headers } | undefined`: our page around the frame. Without it,
 * the real one of `apps/control/src/frame` answers `app` and `try`, and the owner's page `manage`.
 * @param around `(label, path) => { change, instead }`: `change` gets and returns the router's headers as
 * pairs, `instead` is an answer that the router doesn't get to see
 * @param scripts the app is one that has scripts. The class app has none, and then the browser runs none
 */
export async function startStage({ name, outer, around = () => ({}), scripts = false }) {
  const seen = [];
  const waiting = new Set();
  const note = (one) => {
    seen.push(one);
    // A page that asks without end would use up the ports of this computer.
    if (seen.length > MOST_REQUESTS) throw new Error(`too many requests, the last one: ${one.method} ${one.label}${one.path} ${one.status}`);
    for (const wait of waiting) if (wait.fits(one)) (waiting.delete(wait), wait.done(one));
  };
  let router;

  const front = http.createServer({ maxHeaderSize: MOST_HEADER_BYTES }, (request, response) => {
    const label = (request.headers.host ?? "").split(".")[0];
    const { method, url: path, headers } = request;
    const { change = (all) => all, instead } = around(label, path);
    if (!outer && OURS.includes(label)) {
      real(request, response, label);
      return;
    }
    const ours = instead ?? outer?.(label, path);
    if (ours || OURS.includes(label)) {
      note({ label, method, path, headers, status: ours?.status ?? 200 });
      response.writeHead(ours?.status ?? (ours ? 200 : 404), { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", ...ours?.headers });
      response.end(ours?.html);
      return;
    }
    const onward = http.request({ host: "127.0.0.1", port: router, method, path, headers: request.rawHeaders, setHost: false }, (answer) => {
      response.writeHead(answer.statusCode, change(pairs(answer.rawHeaders)).flat());
      answer.pipe(response);
      note({ label, method, path, headers, status: answer.statusCode });
    });
    onward.on("error", (error) => {
      response.destroy();
      note({ label, method, path, headers, status: error.code });
    });
    request.pipe(onward);
  });
  const real = async (request, response, label) => {
    const { method, url: path } = request;
    const body = (await request.setEncoding("utf8").toArray()).join("");
    const { status, headers, html } = await program.ask({ do: "ask", method, path, headers: pairs(request.rawHeaders), body });
    response.writeHead(status, headers.flat());
    response.end(html);
    note({ label, method, path, headers: request.headers, status });
  };
  front.listen(0, "127.0.0.1");
  await once(front, "listening");

  const host = `${name}:${front.address().port}`;
  const program = new Program(host, scripts);
  router = (await program.first).port;
  return {
    host,
    seen,
    ask: (command) => program.ask(command),
    page: (path, body, more = {}) => program.ask({ do: "page", path, body, ...more }),
    view: (person) => program.ask({ do: "view", person }),
    /** The first request that fits, also if it was there before. */
    until: (fits) => new Promise((done) => {
      const before = seen.find(fits);
      if (before) done(before);
      else waiting.add({ fits, done });
    }),
    end() {
      program.child.stdin.end();
      front.closeAllConnections();
      front.close();
    },
  };
}
