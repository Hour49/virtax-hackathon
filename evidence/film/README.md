# The film's own pictures

Pictures that the film of [docs/DEMO.md](../../docs/DEMO.md) shows and that no other folder holds. Each has one line that says where it comes from.
The other pictures of the film are where they are made: the three drawings of the shot about virtax in [demo/drawings](../../demo/drawings/README.md),
the picture of the first test in [evidence/site/no-conflict](../site/no-conflict), and the take of the wish in [evidence/golden-1/results](../golden-1/results).

| Picture | Where it comes from |
|---|---|
| [`run-11-tree.png`](run-11-tree.png) | The owner's tree of run 11, the run with two mistakes that we planted: drawn on 24 December 2026 from that run's ledger by the owner's page `/map/tree?words` (sha256 `4d5e9892...`). `evidence/golden-2/planted/tree/draw FILE.png` makes it again; whoever drew it compared the two and found no pixel that differs. [Its README](../golden-2/planted/tree/README.md) says which cross is which |
| [`five-copies.png`](five-copies.png), [`five-copies-red.png`](five-copies-red.png) | A drawing, and it says so: [`five-copies.html`](five-copies.html) opened in a Chromium without a window at 1920x1080 on 24 December 2026, once with the word `STATE` in its `body` taken out and once with `red` in its place. Its five counts are the line `messages.create 1 1 1 1 2` of [`golden-2-2026-12-24-173307-counts.txt`](../golden-2/results/golden-2-2026-12-24-173307-counts.txt) |

**What they don't say.** The tree's page never says "planted": whoever shows it has to. The five copies are no picture of the run: it stored the counts and
the verdict, and not what each copy looked like. No command in the repository makes the two drawings again; the tree has one.
