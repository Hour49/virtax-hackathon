// The small part of WASI that the programs of the pages need: their words, two places to write to, and random numbers,
// which Rust wants for its hash maps. No files, no network and no clock. Both pages and run.js use the same.

class Exit extends Error {
  constructor(code) {
    super(`exit ${code}`);
    this.code = code;
  }
}

/** Runs the program once, in new memory. `write(1 or 2, bytes)` gets what it writes. Gives back its exit code: 101 if it panicked, as in Rust. */
export function run(module, words, write) {
  const args = ["end-it", ...words].map((word) => new TextEncoder().encode(`${word}\0`));
  let memory;
  const view = () => new DataView(memory.buffer);
  const bytes = (at, size) => new Uint8Array(memory.buffer, at, size);
  const sizes = (count, size, all) => {
    view().setUint32(count, all.length, true);
    view().setUint32(size, all.reduce((sum, one) => sum + one.length, 0), true);
    return 0;
  };
  const wasi = {
    args_sizes_get: (count, size) => sizes(count, size, args),
    args_get(list, text) {
      for (const arg of args) {
        view().setUint32(list, text, true);
        bytes(text, arg.length).set(arg);
        list += 4;
        text += arg.length;
      }
      return 0;
    },
    environ_sizes_get: (count, size) => sizes(count, size, []),
    environ_get: () => 0,
    sched_yield: () => 0,
    random_get(at, size) {
      crypto.getRandomValues(bytes(at, size));
      return 0;
    },
    fd_write(file, list, count, written) {
      let sum = 0;
      for (let i = 0; i < count; i++) {
        const at = view().getUint32(list + 8 * i, true);
        const size = view().getUint32(list + 8 * i + 4, true);
        write(file, bytes(at, size).slice());
        sum += size;
      }
      view().setUint32(written, sum, true);
      return 0;
    },
    proc_exit(code) {
      throw new Exit(code);
    },
  };
  // Whatever else it would like to have, such as a clock, is not here.
  for (const { name } of WebAssembly.Module.imports(module)) {
    wasi[name] ??= () => {
      throw new Error(`the program wants ${name}`);
    };
  }
  const { exports } = new WebAssembly.Instance(module, { wasi_snapshot_preview1: wasi });
  memory = exports.memory;
  try {
    exports._start();
  } catch (error) {
    if (error instanceof Exit) return error.code;
    if (error instanceof WebAssembly.RuntimeError) return 101;
    throw error;
  }
  return 0;
}
