# What ran

Each folder answers one question. Most have a README that says what was asked, what came out and what it does not show, and a folder `results` with the raw output, also of runs that failed. The numbers together are in [the results](../docs/RESULTS.md), and the short version is in [the README](../README.md).

**Three to begin with:** [an update from beginning to end](golden-2/README.md), [the attacks](attacks/README.md), and [the planted faults](faults/README.md).

In all runs on virtax the people are test programs. virtax ran in a virtual machine on a desktop PC, so the times in the output say nothing about how fast virtax is.

## On virtax

| Folder | The question |
|---|---|
| [golden-1](golden-1/README.md) | Does a sentence become an app of one's own, while others keep theirs? With the two runs for the film |
| [golden-2](golden-2/README.md) | Does an update bring the wishes along, without losing a save? |
| [golden-3](golden-3/README.md) | Does a hostile version get another person's data? |
| [attacks](attacks/README.md) | What can hostile code do, with each defence and without it? A part of them ran without virtax, and the page says which |
| [kill-switch](kill-switch/README.md) | What if our own server is killed in the middle of the switch? |
| [ten-wishes/live](ten-wishes/live/README.md) | Do ten sentences, written down before our builder existed, come out on virtax, and are they right? One run each. [What we expected](ten-wishes/live/EXPECTED.md) |
| [copy-switch](copy-switch/README.md) | The same, mostly with a test program in its place, and a copy of the live system while people save |
| [shared-branch](shared-branch/README.md) | Can somebody else use a change, in a machine of their own? |
| [everybody-home](everybody-home/README.md) | Do sleeping machines come back with the last save, and what does it cost? |
| [every-machine](every-machine/README.md) | Which machines did one run make, and does virtax's own list agree with ours? |
| [machines/tries](machines/tries/README.md) | How much storage does a sleeping machine take? |
| [power-cuts](power-cuts/README.md) | Is each answered save on the disk alone, as if the machine of the database had lost its power? |
| [what-is-left](what-is-left/README.md) | What does a machine still know about somebody who has gone? |
| [doorman](doorman/README.md) | Does the door tell two machines apart? |
| [first-call](first-call/results), [live-guest](live-guest/results) | Raw output only: does the first request of a new copy arrive, and do files, commands and pages work in a real machine? |

The first measurements of virtax itself are in [spikes/live](../spikes/live/README.md), and those with Pixelfed in [experiments](../experiments/README.md).

## Without virtax

| Folder | The question |
|---|---|
| [first-test-2](first-test-2/README.md) | Do ten wishes survive an update? Asked before our product existed. [The result](first-test-2/RESULT.md) |
| [ten-wishes](ten-wishes/README.md) | The same ten sentences through our own builder: do they come out, and are they right? |
| [fourth-wish](fourth-wish/README.md) | A wish that was chosen to come along by itself |
| [wish-okay](wish-okay/README.md) | Does the check of a wish stop the harmful ones, and only those? |
| [faults](faults/README.md) | We plant mistakes and harmless changes: which test notices what? |
| [team-app-wishes](team-app-wishes/README.md) | Wishes on our second app, with the two runs that it had on virtax |
| [team-app-update](team-app-update/README.md), [team-app-many](team-app-many/README.md) | An update of the second app, and many people at once |
| [smart-forks](smart-forks/README.md) | Is our rule for idle machines better than a fixed one? A calculation |
| [random-tables](random-tables/2026-12-25.txt) | How often does the comparison mix up two rows of a table? |
| [browser](browser/README.md) | What can a hostile page do in a real browser? |
| [empty-container](empty-container/README.md) | Do the commands of the README work on an empty computer? |

## Check us

| Here | What it does |
|---|---|
| [check-readme](check-readme) | Counts the numbers of the README again, from the raw files: `evidence/check-readme` |
| [history/check.py](history/check.py) | Looks in the output of a run for a save that somebody saw missing |
| [plans](plans) | The wishes and the faults, written down before they were tried |
| [others](others/brun-2013-figure-4.json) | The numbers of a paper that the README compares with |
| [end-it](end-it), [past-us](past-us), [break-it](break-it) | The source of three pages of [the website](../site/README.md): end our server, get a mistake past us, the attacks |
| [site](site/README.md) | The website that we had before |

**Next:** [what doesn't work](../docs/KNOWN.md), or [how each part is meant to work](../docs/README.md#one-text-for-each-part).
