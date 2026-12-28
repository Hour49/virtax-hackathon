# 13. A shared branch: others use your change, each in a machine of their own

**Job:** let up to five other people use a change that one person has kept, without sharing a machine.
**Code:** `crates/sharing` (new files), `apps/control/src/manage/shared` (new folder), one question in the router. **Needs:** 01 to 05, and the widget ([12](12-wish-widget.md)), which is merged first.

**State, 28 December 2026: a plan. Nothing of it is built.** Shared machines ([06](06-sharing.md)) stay closed. This is the smaller way, and nothing of it leads there.

## The way

```text
 Mira keeps the change -> Mira: "Let others use it too" -> the owner reads the code: yes
                       -> Ben: "Try it" -> Ben: "Keep it" -> Ben has an own machine
```

**The branch is shared, the machine is not.** Ben's machine is a fork of the clean point of Mira's version, which no person has used. `Serves::Private { version, person, epoch }` is all that it needs, and it exists.

## Rules

1. **Only the author's role.** A pupil's change is offered to pupils only. **This is a wall and no nicety:** if a teacher used a pupil's hostile version, it could send that pupil other pupils' work as a message, and the door would allow it, because a teacher may do that. Both roles are read from the live database at the offer, at the start of the trial, and at the yes. A role that is missing or can't be read is a no.
2. **Three people say yes, each to something else:**
   - **The author,** to showing their name and their sentence. A sentence can be private.
   - **The owner,** to exactly this build, after seeing its code change. The click carries the build hash that the page showed, and any other is refused. It has to be somebody from `owners` who is neither the author, nor has ever joined, nor uses it now.
   - **Whoever joins,** after trying it.
3. **What can be opened:** a wish that its author has kept, built on the normal app, with a build for the live release, that can start. In the class app only: we have not thought through what the roles of an app package may send to each other.
4. **At most five people ever join one wish** (starting value), because an update tests the records of each of them in two worlds of their own. Two clicks at the same moment can make it six. That costs time and opens nothing.
5. **Everybody starts with empty small records.** They belong to person and wish, so nobody sees the author's. Nothing is copied.
6. **Nobody builds on top.** Whoever uses somebody else's change reads why in place of the form, as today.
7. **It never touches `VersionRecord::sharing` or the table `approvals`.** The router and the fleet read those two, and together they open a shared machine. The version stays `Private`.

## What is stored

`SharedWish` gets one more field, `open`, left out when there is none. So the ledger file keeps its format. The row has the wish itself as its only named one, and `joined` as today, which is what lets people come back (`may_return`).

| In `open` | Set by | Counts for |
|---|---|---|
| `offered` | the author, who can take it away again | the wish, also after an update: name and sentence stay the same |
| `approved`: build, by whom, when | the owner | this build only |
| `taken_back`: by whom, when | any owner | the wish, for ever |

**It is open** if `offered` is set, `taken_back` is not, and `approved` names the build of the newest kept version of the family for the live release. One function says so, and everybody asks it. Each click is one write that names what it has read. If that has changed, nothing happens, and the person sees the page of now.

## Trying and keeping

- One decision, `offer`: facts in, answer out, used for the list, the start and the yes. **A made-up request gets the same answer as the page.**
- The trial and the answers are the writes that exist (`StartTrial` without `copies`, `Accept`, `EndTrial`). After the start we look again, and if it is no longer open, the trial ends. The form of the answer names the trial by its epoch, so an old page can't answer a later one.
- Nobody starts one while a wish of their own is open or another trial runs. It takes the lock that `/wish` and `/use` take.
- A trial saves only its own small records, as today. So before the yes nothing can be sent or handed in with somebody else's change.
- **Before the yes they read:** "An AI wrote this from Mira's sentence, and somebody who runs this app has looked at it. It sees what you see here, and it can save things in your name."
- Their app of before stays in their list, and they can go back at any time.

## Taking it back

| Who | What happens |
|---|---|
| The author stops | Nobody new. Whoever uses it keeps it |
| The owner takes it back | Nobody new, and everybody but the author gets the normal app at their next page, with "This change was taken back" and a button to the normal app. It is final |

The owner's no is **one write and one question in the router:** does this person use a wish that isn't theirs, and was it taken back? Then it is the normal app, also for a trial. If the ledger doesn't answer, it is an error page and never the version. `may_return` asks the same. So a crash leaves nothing half done. A page that is being made at that moment gets its answer.

**The author leaves:** the version stays while somebody uses it, and updates carry it on. If the author is no longer in the school, their role is missing, so nobody new gets it.

## An update

It is what it is today: one new build for all who use it, tested once, with the records of each of them, and one switch. Afterwards:

- Whoever came along uses the new build. **The owner's yes counted for the old one,** so nobody new gets it until the owner has read the new code.
- **If the records of one person are lost, the new build fails for all of them,** the author too. They keep the old one if it is safe, or get the normal app.
- The comparison looks as the author and as the people in its check, and not as those who joined.

## Pages

All of them work without scripts, on `manage`, each button with its own form field (`deed_field`).

**In the widget** (agreed with its author on 28 December, and valid once spec 12 is approved) the first two stand in its slots `others` and `share`. We give finished markup, all of it escaped, without a script, a style or an `id`, or nothing at all. `others` is below the form for a wish, never in the closed button, and empty while a wish is open. `share` is on the line of their own change that is in use. The widget sends a form to the address that it stands on (`app` or `try`), so our buttons have to count from there too. How `Frame` checks that is in spec 12, and we add no check of our own beside it.

| Page | Who | What |
|---|---|---|
| `/others` | everybody | Under "Use it too?", a line for each change that is open to them: "Mira made this:", the sentence, "Try it". We know nobody's pronoun, so no text guesses one |
| "Let others use it too" | the author, at their app | First a question: "They will see your name and this sentence." Then how it stands: waiting, open, stopped, taken back |
| `/trial/yes`, `/trial/no` | whoever tries | As for an own wish, with "Mira wished for". Without the AI's cards and without "build it again" |
| `/sharing` | the owner | Plain: who, the sentence, the code change as it is stored, how many use it, "Open it", "Take it back" |

The bar says "Mira's change" and not "Your version", and a change that they joined is in "Which app do you use?".

## What a hostile version still gains

In each new person's machine it reads and saves as that person. It can hand in work or write to a teacher in a pupil's name. Between teachers of one class, an assignment is a way from one to the other. The owner's look at the code lowers this and does not remove it. A role that changes after the yes is not looked at again. This goes into KNOWN.md with the code.

## What we say

"Mira's change became a branch that others use. Each of them has a machine of their own, from the same tested start." Beside it: a person approved it, the same role only, and where it ran. **"On virtax" only after the run of 30 December.** Never "shared machine" or "safe for everybody". Until the merge, the tree keeps its dashed line.

## Done when

- [ ] **First: a pupil's change is never offered to a teacher or a parent,** and a made-up request with a right form field gets a no at the start and at the yes. Red with the rule off.
- [ ] Mira opens it, another person approves, Ben tries and keeps it, and Cleo stays on the normal app. Ben and Mira have two machines on two networks, and neither sees the other's ticks.
- [ ] No row ever says `Shared`, `approvals` stays empty, and no machine is `Serves::Shared`. Each yes that is missing, or is for another build, keeps it closed. The author, and whoever joined, can't approve.
- [ ] After the owner's no, Ben's next page is the normal app, also after a crash right behind the write. Mira keeps the change. Without an answer of the ledger, nobody gets the version.
- [ ] An update takes both along in one switch, and a third person is offered nothing until the new yes.
- [ ] On virtax, once: two people on one version, the teacher's made-up request, and the owner's no.
