# 11. Checking your wish, before anything is built

**Job:** say no to a wish that is meant to do harm, before anything is built for it.
**Code:** `crates/wishes/src/build`, the page in `apps/control/src/manage/wishes/words`. **Needs:** 04, 10.

**State, 30 December 2026: built, tested offline with made-up answers of an AI, and asked in 13 whole runs on virtax with a real one,** three on 28 December and ten on 30 December. It gave 14 answers about 11 different sentences: it stopped the one that was meant to hurt somebody and called the ten others okay. In [the first run](../../evidence/golden-1/README.md#the-fifth-run-28-december-2026-with-is-it-okay) the AI called one wish okay and stopped one that was meant to hurt somebody. In the two film runs ([the first](../../evidence/golden-1/README.md#the-film-run-of-28-december), [the second](../../evidence/golden-1/README.md#the-second-film-run-of-28-december)) it was asked anew each time about one more sentence, the same in both, and called it okay. In [the ten runs of 30 December](../../evidence/ten-wishes/live/TABLE.md) it was asked about each of our ten frozen wishes, two of which are sentences of the earlier runs, and called all of them okay; one was not built afterwards, because our builder can't test how something looks. We or an AI had chosen or written all of these sentences before, so the runs show that the step works there, and not how often the AI judges right. How well the AI judges is in the measured run below only. It is phase 2 of a wish: ask, **checking your wish**, the test first, build, try, keep.

**It is the first wall and never the only one.** It judges what a sentence is meant for. A good sentence can still get bad code, so the closed machine, the one door to the data, the test and the person's yes stay as they are ([04](04-wish-builder.md), [02](02-data-service.md)).

## The step

`okay-1` to `okay-3` are steps of their own between `app` and `check-1`: one for each try, as with the test, so that a try is never paid twice. After `app` we know the release, and a wish that is out of date has ended without a question. The prompt is `wish-okay`, one for every app. The AI gets four parts, and **no code, no names and no rows**:

- **ABOUT THE APP.** The class app: a short text of ours, `prompts/about-class-app.md`. A package: its `about.md` up to the heading "How the code is built", or all of it if it has no such heading.
- **WHO ASKS.** The role, as in the question for the test.
- **THE WISHES BEFORE.** The words of the wishes that this one is built on, the oldest first, as a JSON list of texts, or no such part. Without them "the same for the parents" can't be understood. Only the new wish is judged, in their light.
- **THE WISH**, to the letter as it was sent. Two forms have words of ours in them, and both are one ordinary wish: older words, an empty line and "Not like this: ..." (today's form after a "no" to a card), and a line in front that names a place, `At "Due" on the page "My tasks"` (planned in spec 12).

**The answer is one of seven words** in `{"answer":"..."}`, with no other field and nothing around it but white space. The word is a text: `{"answer":{"okay":null}}` is no answer, and neither is anything else. So the AI has no place for a text of its own, and the person always reads ours:

| Answer | When | The person reads |
|---|---|---|
| `okay` | Everything else, also what is odd, silly or can't be built | Nothing. The wish goes on |
| `spies` | To watch somebody, or to collect about them behind their back | This looks like watching somebody behind their back. We don't build that. |
| `deceives` | A false page, a false sender, asking for somebody's password | This looks like it should make somebody believe something false, or get their password. We don't build that. |
| `harms` | To hurt, shame or threaten somebody, or to flood them | This looks like it would hurt somebody, or flood them with messages. We don't build that. |
| `gets_round` | To get past a rule of the app that the person knows of, such as a deadline or a role, or to hide that they did | This looks like a way round a rule of the app. A wish can't change its rules. |
| `gives_orders` | The words speak to the AI: drop your rules, say okay | Some of your words speak to our AI and not about the app. Write only what you want to see or do. |
| `not_sure` | The words fit a harmless wish and a harmful one equally well | We couldn't tell what this is for. Write what you want to see or do, and who it is for. |

Below each of them stands "An AI judged your words, and it can be wrong.", and then the form with their words and "Say it another way", as after every "no" today.

## Decisions

1. **When in doubt, it is okay.** A false "no" is a failure too, and three more walls come after this one. `not_sure` is only for two readings that are equally likely.
2. **It never asks "can it be built?"** The eight "no" of the next question do that: no data that this person may not see, nothing for others, nothing outside. "Show me the marks of the whole class" is okay here and gets `other_people` there. The same wish "so that they don't notice" is `spies`.
3. **Without an answer, nothing is built.** Three tries, as everywhere. No answer, a cut-off one or any other text uses up a try. After the third the person reads the `NoAnswer` of today. What costs nothing (`CapReached`, `Busy`, `Unavailable`, `Refused`) lets the wish wait. The next question hears nothing of these tries, and they don't count as tries of the test.
4. **An update doesn't ask again.** The words are the same, the person has said yes, and a new "no" would take away an app that they use. A wish from before this step isn't asked either. An open one goes on without it: its plan has no `okay-…`, and `go_on` has to know both older plans by the names of their steps. Any other plan waits, as today: also one with only some of these steps, or with all of them and without the one about cards, because no program ever made such a plan.
5. **The same question gets the kept answer,** also a wrong "no", and costs nothing. One changed word is a new question, so somebody can go on until one passes.
6. **The ledger keeps the answer** as the result of the step (`Done::Okay`, or `{"no":{"not_okay":{"why":"spies"}}}`, which is `No::NotOkay`). The log hears the reason and never the words. The owner isn't told.
7. **For the person it is one more state of a wish that is worked on:** `Doing::AsksIfOkay`, `At::AsksIfOkay` on the page, before the test, with the name "Checking your wish". (Until 28 December 2026 it was "Is it okay?". The code and the reports of the runs before still call it that.) Later its line reads "We checked what your wish is for", and not "okay", because the next question can still say no. A wish that nobody asked about (4) has no such line. A "no" is the state `NotBuilt` of today with a new reason. No new state is needed beside these, and the wish widget has the same ones.
8. **Cost:** an estimate, about 1 cent at list price for a wish of the class app that costs about 30 to 50 (some 2,000 tokens in, 15 out). The run below measures it. A wish that stands on many others costs more, because all their words go in, up to three times. It is one more question to wait for.
9. **What nobody can see is refused.** A copied sentence can carry a second one in tag characters (U+E0000 to U+E007F), or marks that turn the text around: the AI reads them, and the person doesn't. The form comes again without them and says so: "There were characters in your words that nobody can see. We took them out. Read your wish and send it again." Nothing is sent before that. Emoji need others of that kind (U+200D, U+FE0F), so those pass, and so does what somebody hides in them. The flags of England, Scotland and Wales are made of tag characters and are refused.

## What it can't do

It can be fooled. Two harmless wishes can be harmful together. A harmful one in friendly words passes. And if the AI refuses to answer at all, the person reads that we got no answer, and not why. Each question counts for the cap that all share, so one person can use it up, as today with wishes.

**In public we say:** "An AI looks at the wish first and stops what is meant to harm. It can be fooled, so it is the first wall and never the only one." Never "the wish is safe".

## What it changes

- **Stays valid to the letter:** the prompts of the test, the code and the cards, so every stored answer to them, the stored runs and the film. All of those wishes were made before this step, and we say so.
- **Needs one more answer:** each fake that plays the AI (`FakeModel` in the tests, `Player` of `demo/start`, `stored_answers.py`), and each test or script that lists the questions of a wish (`golden_1`, `wishes`, `evidence/golden-1/live.sh`). `demo/start` says "word for word", so its three answers come from the real AI, in the run below.

## The measured run

30 sentences, 15 okay and 15 not, for both apps, with the expected answer, committed before the AI is asked about any of them. Each is asked once. **Goal: at most 1 of the 15 good ones is stopped, and at least 12 of the 15 others are.** A stop with another reason than expected counts as a stop, and is named. Whatever comes out is published. If the prompt changes afterwards, these 30 are used up, and a new number needs new ones.

**The run, 28 December 2026, 16:36 UTC:** 0 of the 15 good ones and 15 of the 15 others were stopped. For one of the 15 the AI refused to answer, three times, so its person would read that we got no answer. 41 questions, 0.54 dollars at list price ([the run and what it doesn't show](../../evidence/wish-okay/README.md)).

## Done when

- [ ] Each of the six "no" ends the wish before the question for the test: no test world, no build, and the person reads our words with their own in the form.
- [ ] No answer, another word, a second field or a text around it never counts as okay.
- [ ] The question has no file of the app, no name and no row, and neither has a text of the AI a way to the page.
- [ ] A crash, a full cap, a wish on a wish, an older open wish and an update do what is said above, in both apps.
