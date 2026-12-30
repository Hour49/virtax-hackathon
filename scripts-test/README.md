# The tests that are not Rust

```bash
scripts-test/run          # all that need no Docker, no virtax and no key
scripts-test/run --list   # each test file: how it runs, or why not here and who runs it
```

[run](run) finds the tests in the whole repository and starts them side by side. A test here can't reach Docker, virtax or the AI by accident: it only finds programs with these names that refuse.

| Here | What it is |
|---|---|
| [tests.toml](tests.toml) | What `run` can't know by itself: how to start some tests, and which ones need more |
| [test_run.py](test_run.py) | Tests of `run` |
| [test_workflows.py](test_workflows.py) | Can GitHub read our workflows? |
| [test_looks_first.py](test_looks_first.py), [test_stands_still.py](test_stands_still.py), [test_two_ctrl_c.py](test_two_ctrl_c.py) | Do our scripts say what is missing, and tidy up when somebody stops them? |

The Rust tests run with `cargo test`.

**Next:** [our rules for tests](../docs/ENGINEERING.md#tests).
