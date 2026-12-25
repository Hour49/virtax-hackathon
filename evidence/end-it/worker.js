// Runs the engine beside the page, so that the page stays quick. One command at a time.
import { run } from "./wasi.js";

let module;
onmessage = ({ data }) => {
  if (data.module) {
    module = data.module;
    return;
  }
  const texts = { 1: "", 2: "" };
  const decoders = { 1: new TextDecoder(), 2: new TextDecoder() };
  const write = (file, bytes) => {
    texts[file] += decoders[file].decode(bytes, { stream: true });
    if (file !== 1) return;
    const lines = texts[1].split("\n");
    texts[1] = lines.pop();
    for (const line of lines) postMessage({ line });
  };
  try {
    postMessage({ code: run(module, data.words, write), said: texts[2] });
  } catch (error) {
    postMessage({ code: -1, said: String(error) });
  }
};
