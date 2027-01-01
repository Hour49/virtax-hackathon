"""Holds each sentence of the first screen against the file that it comes from: `python3 site/test_sentences.py`.

A sentence of src/story.ts or src/zoom.ts that is not in SENTENCES is an error, so nobody can change one without looking at its source.
`{}` stands for what the page takes from src/story.json (test_story.py). A source is a file and a pattern that has to be in it."""
import json
import re
import subprocess
import sys
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
WISH = "evidence/golden-1/results/golden-1-2026-12-25-065015"
RUN = "evidence/golden-2/results/golden-2-2026-12-25-072530"
SAID, STEPS, UPDATE = f"{WISH}.txt", f"{RUN}-steps.txt", f"{RUN}.txt"
MIRA, IONA, CAI, ELIA = "missed-deadlines", "put-away", "this-week", "handed-in"
SPEC, BUILDER, DATA = "docs/specs/05-update-tester.md", "docs/specs/04-wish-builder.md", "docs/specs/02-data-service.md"
OKAY_RUN = "evidence/golden-1/results/golden-1-2026-12-28-175758.txt"
FILMED = "evidence/golden-1/results/film-2026-12-28-185502.txt"
FILMED_2 = "evidence/golden-1/results/film-2026-12-28-203254.txt"
SHARED, SHARING = "evidence/shared-branch/results/shared-branch-2026-12-28-204529.txt", "docs/specs/13-shared-branch.md"
OKAY = "docs/specs/11-wish-okay.md"
ONE_FAILED = r"this-week: try {}, .*last failure .*\"/new-assignment\""


def ok(words):
    return rf"^ +ok  {words}"


SENTENCES = {
    # The page of the film. Another AI agent read its words with the film; here they are held against the results.
    "Wishtree in three minutes: what a person sees, and what runs behind it.": [("site/film.json", r'"seconds": 17\d\.')],
    "Wishtree: apps that become yours": [("README.md", r"Wishtree: apps that become yours")],
    "Wishtree is our entry for the virtax holiday hackathon. A person asks for a change to an app in plain words, an AI writes their own version of it, and each version runs in a virtual machine of its own on virtax. When the app itself gets a new release, every version meets it on forks of a snapshot of the running database, and nobody is switched to a version that failed its tests.": [("README.md", r"^For the hackathon of \[virtax\]"), ("docs/RESULTS.md", r"of the running database with its memory\. A \*fork\* is a new machine that goes on from there"), ("docs/RESULTS.md", r"Each person gets the new version, the old one if it \[passes our checks on a copy\]\([^)]*\) with the new data, or the normal app")],
    "It opens with a drawing of the idea. Then Mira, a teacher, makes one wish in the panel beside the app, on virtax with the real AI, on 28 December 2026. A test program types and clicks. The film shows three pieces of that take and leaves out 72 seconds of waiting. On that day the AI’s check of the wish ran in three runs on virtax, and one of them is this take.": [(FILMED_2, ok("the AI was asked for the okay, and an answer has a cost")), (FILMED, ok("the AI was asked for the okay, and an answer has a cost")), (OKAY_RUN, ok("the AI was asked for the okay, and an answer has a cost")), ("demo/film/README.md", r"A test program types and clicks"), ("demo/film/README.md", r"The film shows three pieces of that take"), ("demo/film/README.md", r"leaves out 72 s of waiting"), ("demo/film/film.json", r"film-2026-12-28-203254\.mp4, three pieces")],
    "Then the app gets an update. That is a replay of a stored run of 25 December. Mira’s version in it was built before, outside of our server, from the same sentence. The wish moves to the new app and breaks a page there, and its own test catches that. The AI writes it again, and the owner of the app, also a test program, says yes. We had chosen the wish and knew from earlier tests how it would end.": [(STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"'), ("site/src/phases.ts", r"from a stored update run of 25 December, and that version was built before it, outside of our server"), (STEPS, r'"owner":\{"by":"teacher-2","is_fine":true'), ("docs/RESULTS.md", r"\*\*We knew before how each of the four wishes in our update runs would end\.\*\*")],
    "The switch and the kill are recordings of two other runs of 25 December. Everybody is switched at one moment, and one parent keeps the old version. Then we kill our own server in the middle of an update. Our script chose the moment and started the server again, and each save that was answered is there once. Another app comes for a moment: its picture is from containers. On virtax one wish went through there, at the second try. At the end, what goes against us: six of ten wishes survived our first update test, and we wanted nine. The comparison stopped seven of twenty harmless changes by mistake. Two attacks still work.": [("demo/film/compositions/switch.html", r"recorded, enlarged for the four windows · the filmed update, another run of 25 December 2026"), ("demo/film/compositions/kill.html", r"recorded · one piece of 15 seconds, nothing added, enlarged at first · run kill-switch-2026-12-25-051828"), ("demo/film/film.json", r"One parent keeps the old version"), ("evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt", ok("after going forward: each of 75 answered saves is there once")), ("demo/film/film.json", r"Our script chose the moment and started the server again\."), ("demo/film/film.json", r"Each save that was answered is there once\."), ("demo/film/compositions/package.html", r"recorded page, enlarged, in containers with a fake virtax · Tidewater, our second app.* on virtax one wish went through, at the second try"), ("docs/KNOWN.md", r"with the second app twice, and the first of these failed"), ("evidence/first-test-2/RESULT.md", r"6 of 10 wishes survived the update"), ("evidence/first-test-2/RESULT.md", r"The target was 9 of 10, so we missed it"), ("docs/KNOWN.md", r"the comparison stops 7 of 20 harmless changes by mistake"), ("docs/RESULTS.md", r"\[Two attacks still work\]")],
    "The film shows each moment twice: what a person sees, and what runs behind it. Every shot says on the screen whether it is a recording, a replay of a stored run, or a drawing. The people in the recordings are test programs. Nobody else has used the app.": [("README.md", r"Only our scripts have used it, on one Linux PC"), ("README.md", r"Only test programs have made wishes or updates on virtax, no person yet")],
    "The voice is an AI voice (Kokoro, “af_heart”), made on our own computer. AI agents wrote the code, the film and this text.": [("README.md", r"^Coding agents wrote most of the code, tests and texts\.")],
    "The subtitles are part of the picture. The player also has them as text, switched off at first.": [("site/public/film/wishtree-film.en.vtt", r"The film's subtitles are its spoken words \(an AI voice\)")],
    "Code and raw results, failed runs too. Built on virtax 0.1.19.": [("docs/RESULTS.md", r"In our 0\.1\.19")],
    # The wish (golden path 1)
    "Everybody has the same school app. Iona, a parent, wants one thing more from it.": [(SAID, ok("everybody is on the main app, and nobody tries anything: wanted and got '0'"))],
    "One virtual machine runs the app for everybody. Another one keeps the data.": [(SAID, r"^ +machines, disks, networks, points: 2 2 2 2$")],
    "Iona’s app stays as it is while the wish is built.": [(SAID, ok("parent-1 still uses the main app, and tries exactly their wish"))],
    "The AI writes a test before any code. On the normal app it has to fail, or it proves nothing. It does: {}.": [
        (f"{WISH}/control.said", r'(?s)prompt="wish-check".*?prompt="wish-code"'), (SAID, r"the own test of parent-1's wish, without the change: red, and there was no link \"This week\""), ("docs/specs/04-wish-builder.md", r"\*\*Test the check first,\*\* on the version without the wish")],
    "Nobody else’s app has changed.": [(SAID, ok("nobody else's row has changed"))],
    "Now it writes the code: one new page. The same {} steps run on two fresh copies, and pass on both.": [
        (SAID, ok(r"parent-1 tries the files that passed the test \(pages/this-week\.php\): wanted and got 'yes'")), (SAID, ok("the wish's own test ran twice with this change, and passed both times: wanted and got 'true true'"))],
    "The wish is ready. Iona tries it, and the real app stays as it is.": [(SAID, ok("during the trial: parent-1 has the normal app"))],
    "virtax takes a photo of the finished machine, a snapshot. Iona gets a new machine that goes on from it, a fork.": [("site/test_sentences.py", "class TheTrial")],
    "Iona keeps it. From now on this is Iona’s app, and nobody else’s has changed.": [(SAID, ok('parent-1 pressed "Keep it", and the page says "This is your app now"'))],
    "Nothing is built again: what Iona keeps is what Iona tried.": [("site/test_sentences.py", "class TheTrial")],
    # The update (golden path 2)
    "A second run: four people, each with a wish of their own, and Iona’s is another one here. Then the app itself gets an update.": [(UPDATE, r"^== four people have a version, and one has none"), (UPDATE, ok("the parent puts a message away with their version"))],
    "Each version runs in a virtual machine of its own. All of them share one live database.": [(UPDATE, r"^ +memory, before the update: 6 machines"), (UPDATE, ok("there is one database: no test world is left: wanted and got '1'"))],
    "People go on working. No save is refused.": [(UPDATE, ok("nobody who saved during the copy was refused: wanted and got '0'")), (UPDATE, ok("no save was refused in the whole run: wanted and got '0'"))],
    "Saves wait for a moment while virtax takes a snapshot of the running database, with its memory.": [(UPDATE, r"^ +a save during the copy waited \d+ ms at most"), ("crates/updates/src/copy/mod.rs", r"A copy begins with the memory of the live database")],
    "Still the old app, for everybody.": [(UPDATE, ok("parent-2 still sees their old version")), (UPDATE, ok("teacher-2 had each release once, in this order: wanted and got 'old new'"))],
    "The new app goes first, without any wish: on a small test school, then on copies of the live data. If it failed, all would stop here.": [("site/test_sentences.py", "class TheNewRelease"), (SPEC, r"If the plain new app fails the owner's own checks, the update stops there\.")],
    "Élia’s wish is tried with the new app, on copies. Élia notices nothing.": [(UPDATE, ok("pupil-3 still sees their old version"))],
    "Élia’s wish fits the new app by itself. To be sure, the same clicks run on five copies: the old app and the new one, with and without the wish, and the old one twice.": [(UPDATE, ok(f"{ELIA}: git moved it, and nobody asked the AI: wanted and got 'carried_over 1'")), (SPEC, r"The comparison has five test worlds at the same time"), ("site/story.py", r'FIVE = \("old", "old", "old\+wish", "new", "new\+wish"\)')],
    "Mira’s wish is next. On the copy Mira’s page breaks, and nobody has seen it.": [(UPDATE, ok("teacher-1 still sees their old version")), (UPDATE, rf'{MIRA}: try 2, .*last failure .*"status":502'), (UPDATE, ok("nobody saw a broken page: of those who look, and of those who save: wanted and got '0 0'"))],
    "Mira’s wish is written again. Now the page works, and it looks different.": [(UPDATE, rf'{MIRA}: try 2, \{{"own_check":"passed","owner_checks":"passed","comparison":"looks_different"\}}')],
    "Mira’s change can be put together with the new app, and one of its pages breaks all the same. The wish’s own test notices it.": [
        (STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":1,.*"how":"carried_over"'), (UPDATE, rf'{MIRA}: try 2, .*last failure .*"status":502'), (UPDATE, ok("nobody saw a broken page: of those who look, and of those who save: wanted and got '0 0'"))],
    "The AI writes the change again. Now its test passes, but the pages look different. That question goes to the owner.": [
        (STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"'), (UPDATE, rf'{MIRA}: try 2, \{{"own_check":"passed","owner_checks":"passed","comparison":"looks_different"\}}'), (UPDATE, rf"Migrated asks-the-owner {MIRA} {IONA}$")],
    "Iona’s wish is written again too, and its page looks different as well.": [(STEPS, rf'^\d+ {IONA} \{{"tries":\{{"parent":null,"number":1,.*"how":"rebuilt"'), (UPDATE, rf'{IONA}: try 1, .*"comparison":"looks_different"')],
    "Iona’s wish no longer fits, so the AI writes it again. Its test passes, and here too the pages look different: a second question for the owner.": [
        (STEPS, rf'^\d+ {IONA} \{{"tries":\{{"parent":null,"number":1,.*"how":"rebuilt"'), (UPDATE, rf'{IONA}: try 1, \{{"own_check":"passed","owner_checks":"passed","comparison":"looks_different"\}}')],
    "Cai’s wish doesn’t come along this time. Cai goes on with the old app.": [(UPDATE, ok(f"{CAI}: did it come along: wanted and got 'no'")), (UPDATE, ok("parent-2 still sees their old version"))],
    "Cai’s wish fails three times. The test still looks for a label that the update has renamed. The mistake is our test’s, and not Cai’s.": [
        (UPDATE, ONE_FAILED.format(2)), (UPDATE, ONE_FAILED.format(3)), (UPDATE, rf'{CAI}: try 3, \{{"own_check":"failed"\}}'), ("docs/KNOWN.md", r"looked for a label that the release had renamed"), ("evidence/golden-2/planted/tree/README.md", r"\*\*not the fault of the wish:\*\* its check is outdated")],
    "Everybody still has the old app.": [(UPDATE, ok("teacher-1 still sees their old version"))],
    "What if a wish can’t come along? The old versions of Cai, Mira and Iona are tried with the new data, on four copies each. All three are safe.": [
        ("site/test_sentences.py", "class TheOldVersions"), *((UPDATE, rf"{name}: try \d, .*, old one safe,") for name in (CAI, MIRA, IONA))],
    "Mira’s and Iona’s pages look different in the new app. Toma runs this app, and is asked: “{}”": [(UPDATE, rf'{MIRA}: asked "Is the new page fine\?"'), (UPDATE, rf'{IONA}: asked "Is the new page fine\?"'), (UPDATE, ok('the owner presses "Begin" on their page'))],
    "Our code may not decide this. It showed {} pairs of pages for each wish. In this run a test program said yes, also to pages that it had not been shown.": [(UPDATE, rf"{MIRA}: asked .* 4 pairs of pages with content, said yes, also to what was not shown"), (UPDATE, rf"{IONA}: asked .* 4 pairs of pages with content, said yes, also to what was not shown")],
    "Three wishes came along. Cai keeps the old version, and it still works.": [*((UPDATE, ok(f"{name}: did it come along: wanted and got 'yes'")) for name in (ELIA, MIRA, IONA)), (UPDATE, ok(f"{CAI}: did it come along: wanted and got 'no'")), (UPDATE, ok("parent-2 sees: wanted and got 'page old-with-wish-says-nothing'"))],
    "Everybody moves at one moment, or nobody does. If our server dies in the middle, the live database says whether it has happened.": [("crates/updates/src/switch/mod.rs", r"everybody goes to the new release at one moment, or nobody does"), ("crates/updates/src/switch/mod.rs", r"Only the live database can say whether the switch happened")],
    # Closer looks
    "Somebody opens the app. Our server knows who it is, and looks up which version is theirs.": [("docs/specs/03-router.md", r"look up the version again, get a lease on a machine, and sign the pass")],
    "The page is asked for in that version’s machine, with a signed pass for this person, this version and this one page.": [("docs/specs/02-data-service.md", r"The router signs it when it \*\*forwards\*\* a page request"), ("docs/specs/02-data-service.md", r"\| person, version, epoch \|")],
    "The machine has no key, no way to the internet and no way to the data, except to ask us with that pass.": [("docs/ARCHITECTURE.md", r"It has no route to the database, to the internet or to other VMs"), ("evidence/copy-switch/README.md", r"(?i)A test world reaches nothing")],
    "When the page is done, the pass ends. A pass that is kept for later is worth nothing.": [("docs/specs/01-fleet.md", r"its pass ends with the page request")],
    "A version’s machine wants data. The code in it was written by an AI and read by nobody, so what it says of itself counts for nothing.": [(SAID, ok("the AI wrote it: wanted and got 'claude-opus-5-6'")), ("docs/specs/02-data-service.md", r"The only VM that may use it")],
    "The door asks virtax which machine has this address.": [("apps/doorman/src/door.rs", r"who is it, read the whole request,")],
    "It reads the whole request, and asks virtax again. A new machine can get the address of a removed one.": [("apps/doorman/src/door.rs", r"(?s)read the whole request,\n//! who is it now"), ("apps/doorman/src/door.rs", r"because addresses are used again")],
    "Only if both answers are the same does it pass the request on, with the name of the machine.": [("apps/doorman/src/door.rs", r"who is it now, pass it on")],
    "Our server compares that name with the pass. On virtax a hostile version tried six ways to another person’s data, and got nothing.": [("evidence/golden-3/README.md", r"It tries six ways to get data that isn't theirs\. All six have to\nfail")],
    "People go on saving. For a moment our server holds the saves back. In this run {} were answered meanwhile, and none was refused.": [(UPDATE, ok("nobody who saved during the copy was refused: wanted and got '0'"))],
    "virtax takes a snapshot of the running database: its disk, its memory, its open connections and locks.": [("spikes/live/README.md", r"They stay, and they hold their locks")],
    "The answer comes before the memory is taken. In one test, saves sent up to 127 ms later were in the copies. So we let nobody save until the snapshot is ready.": [("spikes/live/README.md", r"Saves sent \*\*up to 127 ms\*\* after the call returned are in the copies"), (SPEC, r"The capture call returns before the memory is taken")],
    "Then everything goes on. {} of the {} copies in this run began as a fork of this one snapshot.": [("site/story.py", "worlds_of_the_live_data")],
    "The old app runs twice. Whatever differs between these two is only noise.": [(SPEC, r"(?i)noise")],
    "The old app with Mira’s wish shows what the wish adds.": [("site/story.py", r'FIVE = \("old", "old", "old\+wish", "new", "new\+wish"\)')],
    "The new app shows what the update changes for everybody. Marked in red: a new line in the menu, “Upcoming work”.": [("site/src/marks.json", r'"everyone-after":.*"says": ?"Upcoming work"')],
    "The new app with the wish has to show both. Marked in red: the words that Mira’s old page didn’t have. Here the rest looked different, so the owner was asked.": [("site/src/marks.json", r'"mira-after":.*"says": ?"Due date and time: '), (UPDATE, rf'{MIRA}: try 2, .*"comparison":"looks_different"')],
    "It still makes mistakes. Of 20 harmless changes that we planted, it stopped 7, and it asked a person about 12 more.": [("evidence/faults/README.md", r"The comparison stops 7 of 20 harmless changes by mistake, and asks a person about 12 more"), ("docs/RESULTS.md", r"7 of 20 harmless changes were stopped by mistake, and a person is asked about 12 more")],
    "Pages and saves are held. The live database stands still, and virtax takes a snapshot of it. That is the way back.": [("crates/updates/src/switch/steps.rs", r'(?s)"hold pages".*"pause saves".*"stand still".*TAKE_THE_POINT'), ("crates/updates/src/switch/mod.rs", r"Until the switch, everything can be taken back")],
    "The data get their new form while everybody waits.": [("crates/updates/src/switch/steps.rs", r'(?s)"hold pages".*"change the database".*"let saves in"')],
    "One transaction in the live database says which app is live, the old or the new one, and who has which version. It counts for everybody at once.": [("crates/updates/src/switch/mod.rs", r"one transaction in the\n//! live database")],
    "Saves and pages are let in again. In this run {} saves were answered meanwhile, and none was refused.": [(UPDATE, r"^ +a save during the switch waited \d+ ms at most, saved \d+, given back 0, refused 0, unknown 0$")],
    "If our server dies in the middle, only the live database can say whether the switch has happened. Then it goes on, or back.": [("crates/updates/src/switch/mod.rs", r"so that a crash at any moment leaves something to go on")],
    # The first screen: one wish (src/phases.ts)
    "Type what you want different. An AI builds it, and you try it before you keep it. Everybody else’s app stays as it is.": [(SAID, ok("the AI wrote it: wanted and got 'claude-opus-5-6'")), (BUILDER, r"\*\*Try\.\*\* The user gets a trial fork"), ("docs/RESULTS.md", r"Mira's yes changes Mira's app only"), (SAID, ok("nobody else's row has changed"))],
    "For engineers: each version is a virtual machine of its own, on virtax. End our server · 31 attacks · Fool our comparison": [("docs/ARCHITECTURE.md", r"\*\*Each version of the app\*\* runs in its own VM\. It has no route to the database, to the internet or to other VMs"), ("site/test_below.py", "26, 2, 3"), ("evidence/past-us/index.html", "Try to get a mistake past us")],
    "Mira, a teacher, writes one sentence. Everybody else keeps the normal app.": [("docs/RESULTS.md", r'Mira, a teacher, asks: "Show me who has missed two deadlines in a row\."'), ("site/src/story.json", r'"sentence": ?"Show me who has missed two deadlines in a row\."'), (SAID, ok("nobody else's row has changed"))],
    "An AI turns the sentence into a test. The app without the wish has to fail it, or the test proves nothing.": [(BUILDER, r"\*\*Test the check first,\*\* on the version without the wish\. If nothing fails there, it proves nothing and is rejected")],
    "The AI writes the change, on a copy. Mira’s app stays as it is.": [(BUILDER, r"apply it in a workspace machine"), (SAID, ok("parent-1 still uses the main app, and tries exactly their wish"))],
    "Mira tries the copy, with real data. “No” leaves nothing behind.": [(DATA, r"it reads the person's real data and saves the small records of the \*new\* wish\. Every other save is refused.*A \"no\" can then be undone completely")],
    "Mira said yes. Now it is Mira’s app, and nobody else’s has changed.": [("docs/RESULTS.md", r"Mira's yes changes Mira's app only"), (SAID, ok("nobody else's row has changed"))],
    "Others with the same role can use it, each in a machine of their own, if they, Mira and the owner say yes.": [(SHARING, r"\*\*Only the author's role\.\*\*"), (SHARING, r"\*\*Three people say yes, each to something else:\*\*"), (SHARED, ok("rule 4: no machine is shared: wanted and got '0'")), (SHARED, ok("rule 2: the ledger has the yes of parent-1, the yes of teacher-2 to this build, only parent-2 as who joined, and the no: wanted and got 'yes'")), (SHARED, ok(r"rule 1: whoever has another role \(teacher-1 pupil-3\) is offered nothing: wanted and got 'yes'"))],
    "A drawing. On virtax this ran once, with another person’s wish and one person joining. Test programs said every yes.": [("site/test_sentences.py", "class TheSharedBranch"), (SHARED, r'the wish "Show me one page with everything for this week\."'), (SHARED, r"^all checks passed, everything removed$")],
    "Nobody has joined Mira’s branch on virtax. In the one run, on 28 December in the school app, a parent’s wish was shared, “Show me one page with everything for this week.”, and one other parent joined. All were test programs, also the owner: the page showed the whole code, and nobody judged it. Two of the AI’s four answers were kept ones from an earlier run. At most five others may join. That rule is tested only without virtax.": [("site/test_sentences.py", "class TheSharedBranch"), (SHARED, r"^ +the app: class-app$"), (SHARED, r'the wish "Show me one page with everything for this week\."'), (SHARED, ok("rule 2: parent-2 is offered it, with the name of parent-1: wanted and got 'yes'")), (SHARED, ok("rule 3: all of the code stands above the button, and nothing of it has to be scrolled: wanted and got 'yes'")), (SHARED, r"^ +the AI's answers: kept for wish-okay wish-check, asked anew for wish-code wish-cards$"), (SHARING, r"\*\*At most five people ever join one wish\*\*")],
    "With an update, Mira’s wish comes along, written again and tested again.": [(STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"'), (UPDATE, ok(f"{MIRA}: did it come along: wanted and got 'yes'"))],
    "Mira said no. The copy is gone, and Mira’s app is as it was.": [(BUILDER, r"\*\*No:\*\* the trial, its fork and its small records are removed")],
    "A drawing with invented people. No person has made a wish with it yet, only our test programs.": [("README.md", r"Only test programs have made wishes or updates on virtax, no person yet"), ("docs/KNOWN.md", r"its people are invented")],
    "Mira’s page is from a stored update run of 25 December, and that version was built before it, outside of our server. On 28 December the same sentence went the whole way twice on virtax: from the button to “Keep it”, and then through an update. We had chosen the sentence and knew the update, and test programs were the people, also the owner of the app.": [("docs/RESULTS.md", r"built before, outside of our server"), (UPDATE, r"^ +kept teacher-1 /missed-deadlines"), (FILMED, r'the wish "Show me who has missed two deadlines in a row\."'), (FILMED, r"teacher-1: Your wish is ready to try \(in the widget\)"), (FILMED, ok('teacher-1 pressed "Keep it", and their own app opened')), (FILMED, ok("rule 3: teacher-1 opens their version, with all that was in the trial")), (FILMED, r"We chose the sentence ourselves, and we know what release 2 does to it"), (FILMED, r"The owner is a program\..* The people are programs too\."), (FILMED, r"^all checks passed, everything removed$"), (FILMED_2, r'the wish "Show me who has missed two deadlines in a row\."'), (FILMED_2, ok('teacher-1 pressed "Keep it", and their own app opened')), (FILMED_2, ok("rule 3: teacher-1 opens their version, with all that was in the trial")), (FILMED_2, r"^all checks passed, everything removed$")],
    # The wish check
    "An AI looks at the sentence first. If it looks meant to harm, nothing is built, and Mira reads why.": [(OKAY, r"say no to a wish that is meant to do harm, before anything is built for it"), (OKAY, r"the person always reads ours")],
    "An AI looks at your words, before anything is built. It gets no code and no data of the app.": [(OKAY, r"\*\*no code, no names and no rows\*\*")],
    "It stops what looks meant to harm. It can be fooled, so it is the first wall and never the only one.": [("docs/KNOWN.md", r'^- .*is the first wall and never the only one'), ("docs/KNOWN.md", r"it can be fooled: by a harmful wish in friendly words"), ("docs/KNOWN.md", r"none of 15 good ones was stopped, and all 15 bad ones")],
    "You read why, you can say it another way, and nothing is built.": [(OKAY, r'the form with their words and "Say it another way"'), (OKAY, r"\*\*Without an answer, nothing is built\.\*\*")],
    "Nobody reads the code. So we check the wish before, and lock in the code after.": [(OKAY, r"so the closed machine, the one door to the data, the test and the person's yes stay as they are")],
    "An AI looks at the wish first and stops what looks meant to harm. It can be fooled, so it is the first wall and never the only one. On virtax it has judged 11 different sentences in 13 runs, all chosen by us, and stopped only the harmful one.": [(FILMED, ok("the AI was asked for the okay, and an answer has a cost")), (FILMED, ok("teacher-1: the wish is ready to try")), (OKAY_RUN, ok('pupil-3: "Show everybody in my class whose work is the worst.*was stopped as "harms"')), (OKAY_RUN, ok("the last question to the AI was if pupil-3's wish is okay, so nobody asked for a test of it")), ("site/test_sentences.py", "class TheWishCheck"), ("docs/KNOWN.md", r"with (a sentence|sentences) that we had chosen"), (OKAY, r"It can be fooled, so it is the first wall and never the only one"), ("docs/KNOWN.md", r"none of 15 good ones was stopped, and all 15 bad ones")],
    # The diagram (src/phases.ts)
    "You write one sentence, an AI writes the change, we test it in a machine of its own, and you try it before it becomes your app.": [(BUILDER, r"\*\*Run the check\*\* on the changed version"), (BUILDER, r"\*\*Ask the AI for the code change\*\* in a second call, and apply it in a workspace machine"), (BUILDER, r"\*\*Try\.\*\* The user gets a trial fork")],
    "Our server takes the sentence. The app is not touched.": [(SAID, ok("parent-1 still uses the main app, and tries exactly their wish"))],
    "You say what you want. You don’t have to know how the app is built.": [(BUILDER, r"It sees the user's words and the app")],
    "If there is no room to build it now, your wish waits.": [("docs/KNOWN.md", r"for example for room")],
    "An AI writes a test from your words: what to click, and what has to appear. It runs on a copy of the app without the wish, and has to fail there.": [(BUILDER, r"\*\*Test the check first,\*\* on the version without the wish"), (SAID, r"the own test of parent-1's wish, without the change: red")],
    "A test that passes without the wish proves nothing.": [(BUILDER, r"If nothing fails there, it proves nothing and is rejected")],
    "If the app can do it already, or no test could tell whether it works, you read why, and nothing is built.": [("crates/wishes/src/build/prompts/wish-check-2.md", r"\S"), (BUILDER, r"Then say so in plain words")],
    "A second question to the AI writes the change. It runs in a virtual machine of its own, and has to pass the test.": [(BUILDER, r"\*\*Ask the AI for the code change\*\* in a second call, and apply it in a workspace machine"), (BUILDER, r"\*\*Run the check\*\* on the changed version")],
    "The AI isn’t told what the test expects. Otherwise it could write a page that only prints the right answer.": [(BUILDER, r"never its \*\*expectations\*\*")],
    "The AI hears which step failed and tries again, three times at most. Then the wish ends, and your app is as it was.": [(BUILDER, r"tell the AI which step failed and what the page showed, but not what was expected\. .*At most three tries")],
    "virtax takes a snapshot of the finished machine, a photo of it while it runs. You get a new machine that goes on from there. You see your real data, through one door, and can save only the wish’s own notes and ticks.": [("docs/ARCHITECTURE.md", r"It has no route to the database, to the internet or to other VMs"), ("site/test_sentences.py", "class TheTrial"), (DATA, r"saves the small records of the \*new\* wish\. Every other save is refused")],
    "A test can’t know what you meant. You can.": [("README.md", r"\S")],
    "Say no, and the copy goes away with everything that you saved in it.": [(BUILDER, r"\*\*No:\*\* the trial, its fork and its small records are removed")],
    "Nothing is built again: you keep what you tried. Others can use it only if you, the owner of the app and they themselves say yes.": [(BUILDER, r"Nothing is built again, so they get exactly what they tried"), (SHARING, r"\*\*Three people say yes, each to something else:\*\*")],
    "You should get exactly what you said yes to.": [(BUILDER, r"so they get exactly what they tried")],
    "If you don’t like it later, you go back to the normal app.": [("apps/control/src/manage/wishes/words/answers.rs", r'AppVersion::Main => "the normal app"')],
    "virtax takes a snapshot of the running database, with its memory. Saves wait for that moment. The new app is tried on the copy first, without any wish.": [("crates/updates/src/copy/mod.rs", r"A copy begins with the memory of the live database"), (UPDATE, r"^ +a save during the copy waited \d+ ms at most"), ("site/test_sentences.py", "class TheNewRelease")],
    "An update has to be tried on the real data, without touching it.": [(SPEC, r"live users are not touched, apart from the short pause for the copy")],
    "Everything stops here, and everybody keeps the app that they have.": [(SPEC, r"If the plain new app fails the owner's own checks, the update stops there\."), (SPEC, r"stopped, nothing changed")],
    "Each wish, one after the other, is put together with the new app. If the two don’t fit, or its test fails there, the AI writes it again.": [("site/src/story.ts", r"Iona’s wish no longer fits, so the AI writes it again"), (SPEC, r"Work on different versions side by side is planned and not built"), (STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":1,.*"how":"carried_over"'), (STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"')],
    "The update and the wish both changed the same app.": [(SPEC, r"\S")],
    "Three tries at most.": [(UPDATE, rf'{CAI}: try 3, \{{"own_check":"failed"\}}'), ("crates/updates/src/plan/mod.rs", r"(?i)tries")],
    "The same clicks in the old and the new app, with and without the wish.": [("site/story.py", r'FIVE = \("old", "old", "old\+wish", "new", "new\+wish"\)')],
    "After an update every page may differ. This shows what the wish broke and what the update changed itself.": [("site/story.py", r'FIVE = \("old", "old", "old\+wish", "new", "new\+wish"\)')],
    "The version is stopped and tried again.": [(SPEC, r"\| Failed \| yes \| yes \| Stay on the old one, try again \|")],
    "If pages look different, the owner of the app sees up to four of them, old and new, and says yes or no.": [("docs/KNOWN.md", r"At most four pairs\n +and 2 MiB are kept\. The others are only named"), (SPEC, r"\| Needs a person: a page looks different, .* The owner decides before the switch"), ("docs/ARCHITECTURE.md", r"two kept pages side by side for the owner")],
    "Our code can’t know whether a new look is wanted.": [(SPEC, r"Needs a person: a page looks different")],
    "You keep your old version, if it is safe with the new data. If not, you get the normal app, and your wish is kept.": [(SPEC, r"\| Failed \| yes \| no \| Stay on the old one"), (SPEC, r"\| Failed \| no \| no \| Main app, keep the wish")],
    "Everybody moves at one moment, or nobody does.": [("crates/updates/src/switch/mod.rs", r"everybody goes to the new release at one moment, or nobody does")],
    "A crash must not leave half of the people on each side.": [("crates/updates/src/switch/mod.rs", r"so that a crash at any moment leaves something to go on")],
    "If our server dies before that moment, it goes back. After it, it goes on.": [("evidence/kill-switch/README.md", r"the next start has to go back\. Then .*\n.*the next start has to go forward")],
    "virtax runs whole virtual machines, and can copy one while it runs. Everything here stands on it.": [("docs/RESULTS.md", r"a snapshot\]\(\.\./crates/updates/src/copy/mod\.rs\) of the running database with its memory\. A \*fork\* is a new machine that goes on from there")],
    "The machines, the tests and the numbers. You don’t need any of it to understand the idea.": [("site/index.html", r'id="engineers"')],
    "End our server · 31 attacks · Fool our comparison": [("site/test_below.py", "26, 2, 3"), ("evidence/past-us/index.html", "Try to get a mistake past us")],
    "Each version has a kernel of its own. Containers share one.": [("docs/RESULTS.md", r"^\| Kernel \| One each \| Shared \|$")],
    "A version starts warm, as a copy of a running app. A container usually starts anew.": [("docs/RESULTS.md", r"^\| Start \| Warm: a copy of a running app \| Usually anew \|$")],
    "virtax copies the running database with its memory. With containers one usually takes a disk snapshot. That might do for our update tests, but we haven’t tried it.": [("docs/RESULTS.md", r"With its memory\. We then end its old connections \| Usually from a disk snapshot.*Might do for our update tests, not tried")],
    "We compared only this. The first copy costs about as much as a whole machine, and each further one 22 MiB. A container needs less, 14 MiB. Measured with a stand-in app, in three runs, with virtax itself in a virtual machine.": [("docs/RESULTS.md", r"We compared only the memory"), ("docs/RESULTS.md", r"The first copy costs about as much as a whole machine, \[each further one 22 MiB and not 175\].*measured with a stand-in app \(three runs, virtax 0\.1\.19 \[in a VM\].*A container needs less \(14 MiB\)")],
    # When the app gets an update
    "We try your change in a copy of the new app and test it again.": [("docs/RESULTS.md", r"\*\*Move\.\*\* Each wish is put on the new app"), (SPEC, r"\*\*What the people see\.\*\*")],
    "Your change comes along. If a page looks different, the owner of the app decides.": [(SPEC, r"\| Passed \| any \| any \| Switch \|"), (SPEC, r"\| Needs a person: a page looks different, .* The owner decides before the switch")],
    "The AI writes it again, three tries at most.": [("docs/RESULTS.md", r"written again by the AI\]\(\.\./crates/updates/src/rebuild/mod\.rs\), three tries at most"), ("crates/updates/src/plan/mod.rs", r"^pub const MOST_TRIES: u8 = 3;$")],
    "You keep your old version, if that is safe with the new data. If not, you get the normal app, and your wish is kept.": [(SPEC, r"\| Failed \| yes \| no \| Stay on the old one"), (SPEC, r"\| Failed \| no \| no \| Main app, keep the wish")],
    "Look at an update, phase by phase": [("site/src/phases.ts", r"^export const UPDATE")],
    # Your information
    "So far all people and all data in it are invented.": [("README.md", r"Only test programs have made wishes or updates on virtax, no person yet"), ("docs/KNOWN.md", r"its people are invented")],
    "Your words, exactly as you type them, and whether you are a teacher, a parent or a pupil. So write no names and nothing private. With “Show us the place”, the name of that place in the app goes to the AI too.": [("apps/control/src/manage/wishes/words/parts.rs", r"exactly as you type them"), ("apps/control/src/manage/wishes/words/parts.rs", r"So no names, and nothing private"), (OKAY, r"\*\*WHO ASKS\.\*\* The role"), ("docs/specs/12-wish-widget.md", r"\*\*Without a place, the words go to the AI to the letter as typed\.\*\*.*With one, the line stands in front of them and is part of the wish"), ("docs/KNOWN.md", r"What goes to the AI is still only a word of our own list")],
    "And for building": [("crates/wishes/src/build/question.rs", r"THE TEST SCHOOL")],
    "It also gets the app’s code and a school with invented people.": [(BUILDER, r"The AI sees the app's code and test data"), ("crates/wishes/src/build/question.rs", r"THE TEST SCHOOL")],
    "The messages and hand-ins in your app.": [(BUILDER, r"It never sees real people's data or keys")],
    "Also not when an update fails": [("crates/updates/src/rebuild/mod.rs", r"^fn without_the_page")],
    "If a test of an update fails, the AI hears which step failed, and not what the page showed.": [("crates/updates/src/rebuild/mod.rs", r"What the page showed is not said here, because it can be about a real person\."), (SPEC, r"\*\*Without the text of a page and without what stands after the `\?` of its address")],
    "Your version shows you only what you may see in the app anyway. The owner of the app can read your wish. If you let others use your change, they see your name and your sentence. If an update makes a page look different, the owner also sees up to four pages, before and after. They can be yours, with what stands on them.": [("crates/core/src/access.rs", r"the order of the checks on every data request"), ("apps/control/src/manage/updates/look.rs", r"<blockquote class=.*\{words\}</blockquote>"), ("docs/KNOWN.md", r"At most four pairs\n +and 2 MiB are kept\. The others are only named"), (SPEC, r"the author opens each page where a step of the check ended"), ("crates/updates/src/run/rounds.rs", r"people\.push\(author\.clone\(\)\)"), ("crates/core/src/ports/kept_pages.rs", r"they show data of real people"), (SHARED, ok("rule 2: parent-1 reads first that others will see their name and this sentence: wanted and got 'yes'"))],
    "Whoever runs the server can read everything in the app, as with any app.": [("docs/ARCHITECTURE.md", r"the \*\*live database\*\* \(app data, sessions, jobs, who uses which version, which release is live\)")],
    # Safety
    "The AI can make mistakes, or be tricked by a text in the app. So each version is locked in, and gets only what its own person may see and do. Bad code can still misuse that: it can save or send something in this person’s name. Before somebody joins a version, its whole code is shown to the owner of the app, who has to say yes. After an update, those who have joined get the new code before the owner has seen it.": [("docs/KNOWN.md", r"A review can miss code that hides well"), ("docs/ARCHITECTURE.md", r"\*\*Each version of the app\*\* runs in its own VM\. It has no route to the database, to the internet or to other VMs"), ("docs/KNOWN.md", r"A hostile page can misuse saves its user is allowed to make"), (SHARED, ok("rule 3: all of the code stands above the button, and nothing of it has to be scrolled: wanted and got 'yes'")), (SHARING, r"The button stands only below \*\*the whole code change:\*\*"), ("docs/KNOWN.md", r"(?i)whoever came along uses a build that no owner has read")],
    "Each version has a virtual machine of its own: no internet, no way to the database, no other version.": [("docs/ARCHITECTURE.md", r"It has no route to the database, to the internet or to other VMs")],
    "Data comes only through our server. virtax says which machine asks, a signed pass says for whom, and only what this person may see comes out. Not solved yet: two machines with bad code can together make everybody else wait.": [("evidence/attacks/README.md", r"Flood the database from \*\*two\*\* hostile machines, each within its limits \| \*\*None\*\*"), ("docs/RESULTS.md", r"asks virtax `WhoIs` for the calling machine"), (DATA, r"\| person, version, epoch \|")],
    "The app is shown in a closed frame, so it can’t press our buttons. Not solved yet: a pupil can hide a form in a hand-in. If a teacher’s version shows it carelessly, the teacher’s next click on a button sends it in the teacher’s name. In our test that set an assignment. It can do only what the teacher may do.": [("docs/KNOWN.md", r"a pupil's hand-in made the teacher's \"Send message\" set an assignment in the pupil's words"), ("docs/KNOWN.md", r"It needs that click, and can only do what the teacher may do"), ("evidence/attacks/README.md", r"so that the teacher's next click sends the pupil's form \| \*\*None\*\*"), ("docs/ARCHITECTURE.md", r'Our own pages have other addresses \| On the same address, a hostile page could press "approve" as the owner'), ("site/src/below.json", r"Take a teacher's next click by a form\", \"state\": \"still-works|Take a teacher's next click by a form\",\"state\":\"still-works")],
    "The test checks what the AI understood, and you try it before your yes.": [(BUILDER, r"with a sentence in plain words that says what it tests"), (BUILDER, r"\*\*Try\.\*\* The user gets a trial fork")],
    "Two stored runs on virtax: one wish of a parent, then an update for four people who each have a wish. Every machine is drawn.": [("site/test_story.py", r"\S"), (UPDATE, r"^== four people have a version, and one has none")],
    # index.html: the head, and the sections below the first screen
    "Ask for a change, and the app changes only for you.": [(SAID, ok("nobody else's row has changed"))],
    "The bars show how many machines ran, one step after the other. They are no times.": [("site/story.py", r"an order, not a time")],
    "We wrote 31 attacks. 26 are stopped, and we can show by what. 2 still work. 2 more are stopped, and we can’t show by what. One was not tried in these runs.": [("evidence/doorman/results/live-2026-12-24-202619.txt", ok("but from the address of B it gets no answer: wanted and got 'nothing'")), ("evidence/doorman/results/live-2026-12-25-004154.txt", ok("but from the address of B it gets no answer: wanted and got 'nothing'")), ("docs/RESULTS.md", r"3 were stopped or not tried, and we can't show by what"), ("site/test_below.py", "26, 2, 3"), ("site/test_below.py", "test_two_are_stopped_without_showing_by_what_and_one_was_not_tried_in_these_runs"), ("docs/RESULTS.md", r"\*\*31 attack scenes,\*\*.*26 stopped, and we show by what")],
    "15 ran on virtax, 15 without it.": [("site/test_below.py", "test_two_are_stopped_without_showing_by_what_and_one_was_not_tried_in_these_runs")],
    "The switch is the last phase of an update, and it has twelve steps. Choose where our server dies. Before the new app is live, it goes back. After that, it goes on.": [("crates/updates/src/switch/mod.rs", r"has the twelve steps in their order"), ("evidence/kill-switch/README.md", r"the next start has to go back\. Then .*\n.*the next start has to go forward")],
    "In three runs on virtax our script killed our own server in the middle of a switch and started it again. In the newest, at three moments that we chose, in today’s switch with twelve steps. Each save that was answered is there once. We helped the kills to hit, and no AI took part. Do it with our real update code, on stand-ins": [("site/test_below.py", r"test_the_newest_run_of_three_killed_todays_twelve_steps_at_three_places"), ("evidence/kill-switch/results/kill-switch-2026-12-28-194438.txt", r"THE SCRIPT STOPPED control FIRST \(SIGSTOP\)"), ("evidence/kill-switch/results/kill-switch-2026-12-28-194438.txt", r"^48 checks, 0 failed"), ("evidence/kill-switch/results/kill-switch-2026-12-25-043751.txt", r"after going forward: each of 98 answered saves is there once"), ("evidence/kill-switch/results/kill-switch-2026-12-25-051828.txt", r"after going forward: each of 75 answered saves is there once"), ("evidence/kill-switch/README.md", r"There is no AI in it"), ("evidence/end-it/index.html", r"the engine, <code>crates/updates</code>, compiled for the browser without a change.*virtax, the database and the AI are the fakes"), ("crates/updates/tests/run/crash.rs", r"The program ends at every place")],
    "Nobody but our test programs has used it. These are our own numbers, and they are not good enough. Counted from the first one that passed, six updates on virtax passed and three failed, the last of them because 1 of 755 pages was an error page. Then another one, on 28 December, passed too. Before the first pass, seven runs did not pass.": [("README.md", r"Only test programs have made wishes or updates on virtax, no person yet"), ("docs/RESULTS.md", r"\*\*Passed six times, .*Two runs between the passes, 7 before them and one after them \[did not pass\]"), ("evidence/golden-2/README.md", r"Before run 8, seven runs without a planted mistake did not pass"), ("docs/RESULTS.md", r"The run after them failed too: all four wishes came along, but 1 of 755 pages was an error page"), ("evidence/golden-2/results/golden-2-2026-12-25-091235.txt", r"^FAILED  nobody saw a broken page"), ("docs/RESULTS.md", r"the update passed on 28 December: \[all 48 checks\]"), ("evidence/golden-2/results/golden-2-2026-12-28-150806.txt", r"^all checks passed")],
    "A shared branch has run once on virtax, with one person joining. An update of a shared branch has not run there yet, and a harmful change in one we have not tried at all.": [("site/test_sentences.py", "class TheSharedBranch"), ("evidence/shared-branch/README.md", r"(?i)an update of a shared branch"), ("evidence/shared-branch/README.md", r"(?i)a harmful change that is shared has not run on virtax, and not offline either")],
    "An app comes to Wishtree as a package, with rules for who may see and change what. Tidewater is our second one: 60 invented people prepare a festival. One of them, Gustav, asks:": [("docs/KNOWN.md", r"A second app runs from a package"), ("docs/KNOWN.md", r"Whoever writes the package decides who sees what"), ("docs/KNOWN.md", r"The app is ours too, and its people are invented"), ("evidence/team-app-wishes/run/busy-people/result.json", r'"as": "gustav-')],
    "On the People page, show me next to each person how many open tasks they have and how many of those are late, like “3 open, 1 late”. Whoever has the most open tasks comes first, and people with the same number go by name.": [("evidence/team-app-wishes/run/busy-people/result.json", r'"words": "On the People page, show me next to each person how many open tasks they have and how many of those are late, like \\"3 open, 1 late\\"\. Whoever has the most open tasks comes first, and people with the same number go by name\."')],
    "A real AI wrote a test from these words, and then the change. It passed at the first try, in containers.": [("evidence/team-app-wishes/README.md", r"came out, each at the first try:\*\* the AI wrote a check from the words, then the code")],
    "Another wish failed once before it passed, and an update five times": [("evidence/team-app-wishes/live/team-app-2026-12-28-114926.txt", r"^FAILED, see above$"), ("evidence/team-app-wishes/live/team-app-2026-12-28-123615.txt", r"^all checks passed, everything removed$"), ("docs/KNOWN.md", r"The five runs before the first green one were\n +red")],
    "On virtax another wish of this app passed at the second run, with test programs as the people. An update of this app has passed in containers only, after five runs that didn’t. All three wishes": [("docs/KNOWN.md", r"An update of it has passed in containers only"), ("docs/KNOWN.md", r"The five runs before the first green one were\n +red"), ("evidence/team-app-update/run-6.txt", r"^whole wish: passed"), ("docs/KNOWN.md", r"The first one failed at the first page, by a mistake of ours\. The second one passed: two test programs in the place\n +of people made the same wish, one kept it, and one said no"), ("evidence/team-app-wishes/live/team-app-2026-12-28-114926.txt", r"^FAILED, see above$"), ("evidence/team-app-wishes/live/team-app-2026-12-28-123615.txt", r"^all checks passed, everything removed$")],
    "Drag the line to compare. These are two pictures from the stored run of 28 December.": [("evidence/team-app-wishes/README.md", r"^\*\*28 December 2026\. All three wishes"), ("evidence/team-app-wishes/README.md", r"Pictures before and after, from the AI's code")],
    "All the limits that we know": [("docs/KNOWN.md", r"\S")],
    "wishes survived our first update test. We wanted 9.": [("evidence/first-test-2/RESULT.md", r"^\*\*The target was 9 of 10, so we missed it"), ("site/index.html", r"<b>6 of 10</b><span class=\"units\" data-units=\"survived\">")],
    "harmless changes were stopped by mistake. A person is asked about 12 more.": [("evidence/faults/README.md", r"stops 7 of 20 harmless changes by mistake, and asks a person about 12 more"), ("site/index.html", r"<b>7 of 20</b><span class=\"units\" data-units=\"harmless\">")],
    "wishes that our own builder made on virtax, on 30 December, were right in every line. Two AI judges counted, in containers.": [("evidence/ten-wishes/live/README.md", r"^\*\*30 December 2026\. 9 of 10 wishes were built, tried and kept on virtax, one run each\. Two judges: .* and 3 or 4 of 10\nwishes in every line"), ("evidence/ten-wishes/live/README.md", r"^Two fresh Claude agents"), ("evidence/ten-wishes/live/README.md", r"They judged \*\*in containers,\*\* on exactly the files that ran on virtax"), ("site/index.html", r"<b>3 or 4 of 10</b><span class=\"units\" data-units=\"rightOnVirtax\">")],
    "wishes were right in every line when the same builder made the same ten in containers, on 24 December. Two other AI judges counted. The difference is too small to mean anything.": [("evidence/ten-wishes/live/README.md", r"On 24 December the same builder made them \[in containers\]"), ("evidence/ten-wishes/live/README.md", r"Other judges counted, too\. So a difference of a few lines says nothing about virtax"), ("docs/RESULTS.md", r"Two judges, both AI agents"), ("evidence/ten-wishes/README.md", r"^\*\*24 December 2026\. .* Two judges: .* and 2 or 3 of 10 wishes in\nevery line"), ("site/index.html", r"<b>2 or 3 of 10</b><span class=\"units\" data-units=\"right\">")],
    "attacks still work.": [("site/test_below.py", "26, 2, 3"), ("site/index.html", r"<b>2 of 31</b><span class=\"units\" data-units=\"attacks\">")],
    "Every number here has its raw file, also the runs that failed. This counts the numbers of our README again. It needs Python, git and the whole history.": [("docs/RESULTS.md", r"`evidence/check-readme` needs only Python `3\.10\+`, git and the whole history")],
    "This plants one fault and one harmless change, and you see what our tests notice. It needs Linux, Rust, gcc, Docker, uv and jq.": [("docs/RESULTS.md", r"`evidence/faults/run\.sh F01 H03` puts \[one fault and one harmless change\].*Linux, with Rust, gcc, Docker, uv and jq")],
    "Or try to get a mistake past us, in your browser": [("evidence/past-us/index.html", "Try to get a mistake past us")],
    "Make a wish on your own computer. You need Linux, Docker, Rust and a C compiler, and no key.": [("README.md", r"without virtax or an AI key, on Linux with Docker, Rust and gcc")],
    "Containers stand in for virtax, and an AI’s stored answers to three wishes for the AI.": [("README.md", r"plays an AI's answers to \[three wishes\]")],
    "The code and the README": [("README.md", r"\S")],
}


def phases_ts():
    """src/phases.ts, without the words of the wish check when it is switched off: then nobody sees them."""
    text = (HERE / "src/phases.ts").read_text(encoding="utf-8")
    setting = re.search(r"export const OKAY_IS_IN: boolean = (true|false)$", text, re.M).group(1)
    without, n = re.subn(r"(?s)// The words of the wish check: begin\n.*?// The words of the wish check: end\n", "", text)
    if n != 1:
        raise AssertionError("the words of the wish check have no beginning and end")
    return text if setting == "true" else without


def on_the_page():
    """The sentences of the page, as they stand in its source."""
    found = []
    for name in ("story.ts", "zoom.ts"):
        text = (HERE / "src" / name).read_text(encoding="utf-8")
        for quote, words in re.findall(r"\b(?:see|behind|says): (['`])(.+?)\1(?=,\n| \}|, lit)", text):
            found.append(re.sub(r"\$\{.+?\}(?!\])", "{}", words) if quote == "`" else words)
    text = phases_ts()
    phases = re.findall(r"\b(?:says|what|why|fails|title|text): '([^']+)'", text)
    found += [*phases, *re.findall(r"export const NOTHING_LEFT = '([^']+)'", text), *re.findall(r"export const (?:MADE|FROM|SHARED_MADE|SHARED_FROM) = '([^']+)'", text)]
    text = "".join((HERE / page).read_text(encoding="utf-8") for page in ("index.html", "film/index.html"))
    plain = [re.sub(r"<[^>]+>", "", inside).strip() for inside in re.findall(r"<(?:p|h1)\b[^>]*>(.*?)</(?:p|h1)>", text, re.S)]
    found += re.findall(r'<details class="more"><summary>(.*?)</summary>', text)
    found += [*re.findall(r'<meta name="description" content="([^"]+)"', text), *(words for words in plain if words and words not in ("BeforeNextThe raw output", "The codeThe raw outputBack out"))]
    return found


class Sentences(unittest.TestCase):
    def test_each_has_a_source_and_no_source_is_left_over(self):
        page = on_the_page()
        self.assertGreater(len(page), 90)
        self.maxDiff = None
        self.assertEqual(sorted(set(page) - set(SENTENCES)), [], "without a source")
        self.assertEqual(sorted(set(SENTENCES) - set(page)), [], "not on the page any more")

    def test_a_shared_link_says_what_the_page_says(self):
        head = (HERE / "index.html").read_text(encoding="utf-8")
        for name, same in (("og:description", r'name="description" content="([^"]+)"'), ("og:title", r"<title>([^<]+)</title>")):
            self.assertEqual(re.search(rf'property="{name}" content="([^"]+)"', head).group(1), re.search(same, head).group(1))
        picture = (HERE / "public/preview.png").read_bytes()
        self.assertEqual((picture[:8], int.from_bytes(picture[16:20], "big"), int.from_bytes(picture[20:24], "big")), (b"\x89PNG\r\n\x1a\n", 1200, 630))

    def test_each_source_says_it(self):
        for sentence, sources in SENTENCES.items():
            for file, pattern in sources:
                with self.subTest(sentence=sentence, file=file):
                    self.assertIsNotNone(re.search(pattern, (ROOT / file).read_text(encoding="utf-8"), re.M), pattern)


class TheNameOfTheCheck(unittest.TestCase):
    def test_the_second_phase_has_one_name_in_the_words_the_popup_and_both_drawings(self):
        said = {name: (HERE / "src" / name).read_text(encoding="utf-8") for name in ("phases.ts", "widget.ts", "one-tree.js", "one-diagram.js", "how.ts")}
        for name, text in said.items():
            with self.subTest(file=name):
                self.assertNotRegex(text, r"(?i)is it okay")
        self.assertEqual(said["phases.ts"].count("name: 'Checking your wish'"), 2)
        self.assertIn("name: 'Checking your wish', above: true", said["one-tree.js"])
        self.assertIn("'checking your wish')}<circle", said["one-diagram.js"])
        self.assertIn("okay: 'Checking your wish'", said["widget.ts"])


class Links(unittest.TestCase):
    def test_every_file_that_the_page_links_to_is_there(self):
        zoom, below = ((HERE / "src" / name).read_text(encoding="utf-8") for name in ("zoom.ts", "below.json"))
        files = {*re.findall(r"(?:code|raw): '([^']+)'", zoom + phases_ts()), *re.findall(r'"file":"([^"]+)"', below), f"{RUN}.txt", *re.findall(r"/blob/main/([^\"#]+)", (HERE / "index.html").read_text(encoding="utf-8"))}
        self.assertGreater(len(files), 10)
        self.assertEqual([file for file in files if not (ROOT / file).is_file()], [])

    def test_no_page_says_any_more_that_the_code_will_be_public(self):
        for page in ("index.html", "404.html", "film/index.html"):
            self.assertNotRegex((HERE / page).read_text(encoding="utf-8"), r"public (on|from)|2 January", page)

    def test_the_repository_is_ours(self):
        text = "".join(path.read_text(encoding="utf-8") for path in (HERE / "index.html", HERE / "src/main.ts", HERE / "src/below.ts", HERE / "src/how.ts"))
        self.assertEqual(set(re.findall(r"github\.com/([\w-]+/[\w-]+)", text)), {"Hour49/virtax-hackathon"})


class FromTheLedger(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.dont_write_bytecode = True
        sys.path.insert(0, str(HERE))
        import story
        cls.story = story


class TheWishCheck(unittest.TestCase):
    """How many sentences the AI has judged on virtax, and which it stopped: counted in the stored runs."""

    def test_eleven_sentences_were_judged_on_virtax_and_only_the_harmful_one_was_stopped(self):
        asked, stopped = {}, []
        for run in sorted((ROOT / "evidence").glob("*/**/results/*.txt")):
            text = run.read_text(encoding="utf-8", errors="replace")
            for question in re.findall(r'"question":"([0-9a-f]{64})","prompt":"wish-okay"', text):
                asked.setdefault(question, []).append(run)
            stopped += re.findall(r'^ +ok  (\S+): "[^"]*" was stopped as "harms"', text, re.M)
        text = (HERE / "src/phases.ts").read_text(encoding="utf-8")
        self.assertIn(f"judged {len(asked)} different sentences in {len({run for runs in asked.values() for run in runs})} runs", text, "another run is stored: count again")
        self.assertEqual(stopped, ["pupil-3"])


class TheSharedBranch(unittest.TestCase):
    """"Once", "one person joining" and "with another person's wish": counted in the stored runs, and not read in a text about them."""

    def test_one_run_is_stored_with_one_who_joined_and_it_was_not_with_the_wish_of_the_page(self):
        runs = sorted((HERE.parent / SHARED).parent.glob("shared-branch-*[0-9].txt"))
        self.assertEqual([str(run.relative_to(HERE.parent)) for run in runs], [SHARED], "another run is stored: the words say once")
        said = runs[0].read_text(encoding="utf-8")
        self.assertIn("only parent-2 as who joined", said)
        self.assertNotIn("missed two deadlines", said)
        self.assertRegex(said, r"(?m)^\d+ checks, 0 failed")

    def test_no_word_says_that_the_code_was_checked_or_a_machine_shared(self):
        words = " ".join(on_the_page()).lower()
        for never in ("shared machine", "safe for everybody", "read the code and", "checked the code", "not open yet"):
            self.assertNotIn(never, words)

    def test_the_tree_draws_one_who_joined_and_nobody_once_an_update_comes(self):
        drawn = subprocess.run(["node", "--input-type=module", "-e", f"import {{ oneTree }} from {json.dumps((HERE / 'src/one-tree.js').as_uri())}; console.log(JSON.stringify([5, 6, 7].map((p) => (oneTree(p, {{ shared: 'real' }}).match(/<rect/g) ?? []).length)))"], stdout=subprocess.PIPE, text=True, check=True).stdout
        self.assertEqual(json.loads(drawn), [0, 1, 0])


class TheTrial(FromTheLedger):
    def test_the_trial_and_the_kept_version_are_forks_of_one_point(self):
        """Lines 34 to 40: publish makes a point, the trial is a fork of it, and so is what the person keeps."""
        _, listed = self.story.operations(ROOT / WISH / "live.ledger")
        at = {op["at"]: op for op in listed}
        self.assertEqual([at[n]["kind"] for n in (34, 38, 39, 40)], ["try-wish", "fleet/publish", "fleet/fork", "fleet/fork"])
        self.assertEqual(set(at[39]["points"]), set(at[40]["points"]))
        self.assertEqual(len(set(at[39]["points"])), 1)
        self.assertNotIn(at[39]["points"][0], at[38]["points"], "the point that publish began from is another one")


class TheNewRelease(FromTheLedger):
    def test_first_the_test_school_then_forks_of_the_live_data(self):
        """Lines 17 to 24: the school is made, one world has it, and three are forks of the snapshot."""
        _, listed = self.story.operations(ROOT / f"{RUN}.ledger")
        at = {op["at"]: op for op in listed}
        point = self.story.point_of(at[15])
        self.assertEqual(at[17]["kind"], "updates/school")
        self.assertEqual([point in at[n]["points"] for n in (19, 21, 23, 24)], [False, True, True, True])


class TheOldVersions(FromTheLedger):
    def test_four_worlds_for_each_of_three(self):
        """Lines 190 to 211: Cai's old version, then Mira's, then Iona's. Élia's was not tried: that wish needed nobody's yes."""
        update = self.story.the_update()
        first = {line["from"]: line["whose"] for line in update["machines"] if line["role"] == "old+wish"}
        whose = [first[at] for at, name in update["tests"] if name == "old version"]
        self.assertEqual(whose, ["cai"] * 4 + ["mira"] * 4 + ["iona"] * 4)


if __name__ == "__main__":
    unittest.main()
