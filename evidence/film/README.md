# The film's own pictures

Pictures that the film of [docs/DEMO.md](../../docs/DEMO.md) shows and that no other folder holds. Each has one line that says where it comes from.
The other pictures of the film are where they are made: the three drawings of the shot about virtax in [demo/drawings](../../demo/drawings/README.md),
the picture of the first test in [evidence/site/no-conflict](../site/no-conflict), and the take of the wish in [evidence/golden-1/results](../golden-1/results).

| Picture | Where it comes from |
|---|---|
| [`run-11-tree.png`](run-11-tree.png) | The owner's tree of run 11, the run with two mistakes that we planted: drawn on 24 December 2026 from that run's ledger by the owner's page `/map/tree?words` (sha256 `4d5e9892...`). `evidence/golden-2/planted/tree/draw FILE.png` makes it again; whoever drew it compared the two and found no pixel that differs. [Its README](../golden-2/planted/tree/README.md) says which cross is which |
| [`five-copies.png`](five-copies.png), [`five-copies-red.png`](five-copies-red.png) | A drawing, and it says so: [`five-copies.html`](five-copies.html) opened in a Chromium without a window at 1920x1080 on 24 December 2026, once with the word `STATE` in its `body` taken out and once with `red` in its place. Its five counts are the line `messages.create 1 1 1 1 2` of [`golden-2-2026-12-24-173307-counts.txt`](../golden-2/results/golden-2-2026-12-24-173307-counts.txt) |
| [`five-copies-change.png`](five-copies-change.png), [`five-copies-change-red.png`](five-copies-change-red.png) | The same drawing with "+ CHANGE" on the two windows where the page says "+ WISH", for a shot that comes before the film has said what a wish is. Made on 25 December 2026 by `evidence/film/draw OUT` from the same page with that one word changed (sha256 `b81c9de6...` and `2830c7ae...`) |
| [`end.png`](end.png) | The film's last four seconds: the name, the address of the page, "Built on virtax 0.1.19" and "Written by AI agents." The address of the repository comes onto it when the repository is public. It has no command and no sentence about what a person read: the README does not say that yet |
| [`title.png`](title.png) | The film's first five seconds: "Wishtree", and under it what the voice says there: "You ask, and an AI writes your own version of the app." Nobody has asked yet but test programs: in the three stored runs of [golden path 1](../golden-1/README.md) one of them asked in a sentence, and the AI wrote the change. Made on 25 December 2026 by `evidence/film/draw-words OUT` from [`words.html`](words.html), as the seven below (sha256 `d853fbfd...`). Until that day it had the README's first line under the name |
| [`code-line.png`](code-line.png), [`code-line-checks.png`](code-line-checks.png) | The line that [`plant.py`](../golden-2/planted/plant.py) put into the AI's answer for Mira's wish in run 11 ("sends-twice"), as that file has it, with its second call marked and "planted by us" on the picture. The second picture adds the two checks that this try passed: `missed-deadlines: try 2, {"own_check":"passed","owner_checks":"passed","comparison":"failed"}` in [`golden-2-2026-12-24-173307.txt`](../golden-2/results/golden-2-2026-12-24-173307.txt) |
| [`stored-sentence.png`](stored-sentence.png) | The sentence with which the comparison stopped that try, as the same line of that file has it, with "planted by us" on the picture: `journey day-of-teacher-2, step 12, on /messages: it saves something else (save 2)` |
| [`four-lines-1.png`](four-lines-1.png) to [`four-lines-4.png`](four-lines-4.png) | Four results that went against us, one more in each picture. Under each stands its file and where it ran: [first test 2](../first-test-2/RESULT.md), [the first tests on virtax](../../spikes/live/README.md), [ten wishes](../ten-wishes/README.md) and [the planted faults](../faults/README.md). The fourth picture adds: "Only a fork's memory was measured on virtax. Everything else ran in containers." |

**What they don't say.** The tree's page never says "planted": whoever shows it has to. The five copies are no picture of the run: it stored the counts and
the verdict, and not what each copy looked like. `evidence/film/draw OUT` makes the four drawings of the five copies again, in a new folder: on 25 December 2026, on the
computer that made them (Chrome for Testing 160.0.8195.19, without a window), its first two had the same bytes as the two stored on 24 December. Another
browser or other fonts may give other bytes. [`test_draw.py`](test_draw.py) tests what the command refuses, with a stand-in for the browser, and
nothing about what the drawing looks like. The tree has a command of its own.

**The pictures of words.** `evidence/film/draw-words OUT` makes the nine again, in a new folder. Before it starts the browser it compares the page with the
files that it rests on, and refuses if one of them says something else: for the title the plan's own words, the README's row about golden path 1 and the last stored run of it, the planted line letter by letter and which call is
marked, the two passed checks of that try and the sentence that stopped it, for each of the four results a sentence of its file, and for the last card the README's link to the page, its version of virtax and its heading about AI agents. So a number on these pictures can't drift away from its
file without the command saying so. Where each result ran is compared in the same way, with a sentence of its file. The line under all four is compared with
nothing: it sums up the four above it. The command does not show that the files are right. The third result has both judges' counts ("2 or 3 of the 10"); the film's
voice says "at most three". Nothing stands under line 896, where the film's subtitles are. [`test_draw_words.py`](test_draw_words.py) tests what the command
refuses, with a stand-in for the browser.
