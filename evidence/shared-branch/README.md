# A shared branch: somebody else uses the change, in a machine of their own

One person keeps a wish, and somebody with the same role uses it too. The one who made it, the owner and the one who joins each say yes. The change is shared, and the machine never is
([spec 13](../../docs/specs/13-shared-branch.md)).

```bash
SHARED=yes evidence/golden-1/live.sh             # on virtax, with the AI
python3 evidence/golden-1/test_then_shared.py    # the rules, each with made-up worlds that break it. Seconds, no virtax
```

How the script works, and the rehearsal without virtax, are in [golden path 1](../golden-1/README.md#somebody-else-uses-the-change-spec-13).

## The run of 28 December 2026

**Run on virtax once, and passed,** at commit `50d5b60a`, from 20:45:29 UTC, with virtax 0.1.19: 62 checks of the script and 20 in Chromium, 0 failed
([output](results/shared-branch-2026-12-28-204529.txt), [the wish with its test and code](results/shared-branch-2026-12-28-204529-wishes.json)).
It counts apart from the five runs of golden path 1. All the people in it are test programs, the owner too.

| Person | What they did |
|---|---|
| Iona (`parent-1`) | Made the wish "Show me one page with everything for this week.", tried it and kept it. Then said yes to letting others use it |
| Toma (`teacher-2`), the owner | Opened the page with the code, pressed yes, and in the end took it back |
| Cai (`parent-2`), a parent too | Was offered the change, tried it, kept it and used it |
| `teacher-1` and `pupil-3` | Were offered nothing. Each sent a made-up request for the change, with the right form field |

- **Nobody was offered anything before both had said yes.** Iona's yes alone offered nothing to Cai. Before it, our page said that others will see Iona's name and sentence. [That page](results/shared-branch-2026-12-28-204529/shots/05-parent-1-lets-others.png).
- **The owner's page showed the whole code above the button,** each file as it is in the ledger, to the byte, and nothing of it had to be scrolled in a box. A program pressed yes, so nobody judged this code. [The page](results/shared-branch-2026-12-28-204529/shots/06-teacher-2-reads.png).
- **Another role got nothing.** The made-up requests of the teacher and the pupil got the answer for a change that doesn't exist, and nobody's version changed.
- **Two machines, and none of them shared.** Iona and Cai used the same build and the same tested files, to the byte. Each had a machine, a network and a disk of their own, in our ledger and in virtax's own list.
  From inside each of the two machines its own app and our doorman answered, and nothing at the other's app. The script asked at port 80 only, where the app listens.
- **Each saw their own child.** Iona's page has a child of Iona's and none of Cai's, and the other way round. [Cai's app](results/shared-branch-2026-12-28-204529/shots/10-parent-2-uses-it-too.png).
- **Nothing was built again,** and nobody asked the AI after Iona's yes.
- **After the owner took it back,** Cai's next page was the normal app, and [said why](results/shared-branch-2026-12-28-204529/shots/12-parent-2-after-the-no.png). Cai found no way back in the list, and a made-up request to go back got the answer for a change that doesn't exist. Iona [kept the version](results/shared-branch-2026-12-28-204529/shots/13-parent-1-keeps-theirs.png).

**The AI:** two questions were asked anew, for the code and for the cards, 0.31 dollars at list prices (163,752 and 150,016 micro-dollars, which nobody paid). The answers to "Is it okay?" and about the test are kept ones of
[the fifth run of golden path 1](../golden-1/README.md#the-fifth-run-28-december-2026-with-is-it-okay), because those questions are the same to the letter. So this is no further run of "Is it okay?".
The wish's own test failed without the change and passed twice with it, and the owner's checks passed.

**The computer:** a VM on a busy desktop PC (AMD Ryzen 7 9800X3D), load 0.51 at the start. The line `beside` in the output says what else could run there. The times in the output are not for publishing.

## What the run does not show

- **How often it works.** It is one run, with one wish and one who joined. We had chosen the sentence, and it had been built before.
- **Real people.** Nobody but test programs said yes, and nobody judged the code.
- **An update:** an update of a shared branch has not run on virtax. It ends the owner's yes until somebody has read the new code, and that was tested offline only.
- **An attack:** a harmful change that is shared has not run on virtax, and not offline either. Two things that stand against one have tests: the rule about roles, and that the owner's page shows the whole code. What one still gains is in [KNOWN.md](../../docs/KNOWN.md#the-pages-for-people-pixelfed-and-what-has-run-on-virtax).
- **More than one who joins.** "At most five" is our rule, and was tested offline only.
- **A save through the shared change.** Its one new page only reads.
- **The panel beside the app.** The wish and each yes went over our own pages.
- **Another app.** It was the class app. In an app package nobody can share a wish.
- **That the missing machine proves the rule about roles.** The output says that no machine had started for the teacher and the pupil. One starts only when somebody opens a trial, so that would be so without the rule too. The missing offer, the answers to their requests and the unchanged rows show it.

## The kept files

All are in [the folder of the run](results/shared-branch-2026-12-28-204529): what the people saw at eight moments (`shared-*.json`), the ledger, the AI's answers and costs, what `control` and our doorman said, and 13 pictures.
We looked at all the pictures. They show only the part of each page that fits into the window. Left out is one empty file, `live.ledger.in-use`, which only marks that the ledger is open.
The script looked for its keys in the stored files, and we looked once more: there are none.
