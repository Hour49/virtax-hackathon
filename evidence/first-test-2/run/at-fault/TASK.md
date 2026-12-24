# Check or code: which was at fault?

You are an independent reader. Nobody tells you what we think, and there is no answer that anybody hopes for. A wrong answer is worse than "can't tell".

## What happened

A small school app (PHP, pages made on the server, no JavaScript) has users who ask for changes in their own words. For each such wish an AI first wrote a check: a JSON document that a program runs against the app step by step, like a person with a browser. In a separate call an AI wrote the code. It got the person's words, the app and the `names` part of the check, but not the check's steps. On release 1 of the app the check failed without the change and passed with it. From then on the check was frozen.

Then the app got release 2. The change had to be made again for it, and had to pass the same frozen check. The AI had three tries. After a failed try it was told which step failed first and what the page showed.

This folder has four wishes. In each of them all three tries failed the check. For each one the question is: **which was at fault, the check or the code?**

## What you have

Use only the files in this folder. Don't open anything else on this computer (no repository, no notes, no reports of others), don't ask git, and don't look on the internet. Nothing has to be started: reading is enough. Change nothing but your own answer.

| Files | What they are |
|---|---|
| `release-1/`, `release-2/` | The app in both releases, complete. The builders saw `lib/`, `pages/` and `public/` |
| `school.json` | The invented school that the app is tested with. The stand-in in `stub/` hands it to the app |
| `check-format/` | How a check is written, what its steps mean, and the names that the app has already |
| `how-the-ai-was-asked/` | Every text that the AI got. The places in `{{...}}` were filled in |
| `wish-02/` to `wish-05/` | One folder for each wish, see below |

In the folder of a wish:

| Files | What they are |
|---|---|
| `wish.txt` | Who asked, and their words. The AI got nothing else about the wish |
| `check.json` | The frozen check |
| `release-1/` | The change that passed the check on release 1, and two runs of the check with it |
| `release-2/without-the-change/` | Two runs of the check on release 2 without the change |
| `release-2/merge/` | What came of merging the release 1 change into release 2 with git |
| `release-2/try-1/` to `try-3/` | `answer.txt` is the AI's change for release 2, `result.json` what it was told about the failure, and `run-1.json` and `run-2.json` are two runs of the check with it, step by step, on two fresh apps |

## What to answer

Write `answer.md` in this folder, at most 90 lines, in plain English. It is published word for word, so keep names of real people and paths of this computer out of it. Name files as they are called in this folder.

Start with a table: one row for each wish, with the wish, what was at fault, and the reason in one sentence. For what was at fault use one of these: **the check**, **the code**, **both**, **neither**, **can't tell**. With "neither", say what it was instead.

Then for each wish:

- **What failed:** each step that failed in the tries, with scene and step number, and what happened there. Say it if the tries differ.
- **Why it is that one's fault:** what in the check, in the change and in the two releases shows it, with file and line.
- **What else is wrong:** what would still fail the check, or would not be what the person asked for, if the fault above were put right. Only what the files show. If you found nothing, say how far you looked.

At the end, in a few lines, what you could not tell by reading alone.
