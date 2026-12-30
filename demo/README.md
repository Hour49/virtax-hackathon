# The demo, and the film

**Try it yourself,** on Linux with Docker, Rust and a C compiler, without virtax and without a key:

```bash
demo/start
```

It starts the school app, with three invented people to choose from, and prints its address. It plays the stored answers of an AI to three wishes, and really tests them. Any other wish comes back. Containers stand in for the machines of virtax, so it shows nothing about isolation, memory or speed. [How to go through it](../docs/specs/09-evidence.md#the-demo-without-virtax), and [its limits](../docs/KNOWN.md#the-ai-and-our-tests).

| Here | What it is |
|---|---|
| [start](start) | Starts the demo. `--check` checks that it works, and ends. The program is [apps/demo](../apps/demo) |
| [test](test) | Tests the demo with real containers |
| [film](film/README.md) | The film: its source, and which stored run each scene comes from |
| [record](record/README.md) | The tools with which we recorded the runs for it |
| [drawings](drawings/README.md) | Three drawings from an earlier cut: where virtax surprised us |

**Next:** [the plan of the film](../docs/DEMO.md#the-story), or [what ran on real virtax](../evidence/README.md).
