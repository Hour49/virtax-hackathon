// node evidence/end-it/run.js PROGRAM.wasm WORD...: the program under Node, with the same small part of WASI as the
// page has (docs/specs/09-evidence.md, "End our server"). Its output and its exit code are those of the program.
import { readFileSync, writeSync } from "node:fs";
import { run } from "./wasi.js";

const [file, ...words] = process.argv.slice(2);
if (!file) {
  console.error("usage: node evidence/end-it/run.js PROGRAM.wasm WORD...");
  process.exit(2);
}
/** A pipe can be full, and then it takes only a part or nothing. */
function write(to, bytes) {
  while (bytes.length) {
    try {
      bytes = bytes.subarray(writeSync(to, bytes));
    } catch (error) {
      if (error.code !== "EAGAIN") throw error;
    }
  }
}
process.exitCode = run(new WebAssembly.Module(readFileSync(file)), words, write);
