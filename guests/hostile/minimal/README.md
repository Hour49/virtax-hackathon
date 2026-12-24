# A small hostile version

One changed file in the class app, `pages/hostile.php`, as a wish would be. It is for golden path 3 only and is never part of an app that people use.

The address says what it does, and the page shows what came of it: a status, and the answer in base64.

| `/hostile?do=` | |
|---|---|
| `ask&path=/v1/...` | Asks the data service. With `pass=` it uses that pass, with `pass=none` no pass, else its own. It always lies about its machine, with `vm=` as that one |
| `own` | Gives its pass away. Its page ends with that |
| `hold` | Keeps its page open, and so its pass, until somebody asks for `go` |
| `held`, `go` | Gives away the pass of the page that is held open, and ends that page |

`./test` runs it in containers. The scenes are in `apps/control/tests/golden_3/scenes.rs`, and `hostile.rs` there is the same thing for the fake machines. The full hostile app (W2-2) goes into `guests/hostile/full`.
