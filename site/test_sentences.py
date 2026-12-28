"""Holds each sentence of the first screen against the file that it comes from: `python3 site/test_sentences.py`.

A sentence of src/story.ts or src/zoom.ts that is not in SENTENCES is an error, so nobody can change one without looking at its source.
`{}` stands for what the page takes from src/story.json (test_story.py). A source is a file and a pattern that has to be in it."""
import re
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
ONE_FAILED = r"this-week: try {}, .*last failure .*\"/new-assignment\""


def ok(words):
    return rf"^ +ok  {words}"


SENTENCES = {
    # The page of the film. Its words were read by vx-read with the film; here they are held against the results.
    "Wishtree in three minutes: what a person sees, and what runs behind it.": [("site/film.json", r'"seconds": 178\.0')],
    "Wishtree: apps that become yours": [("README.md", r"^# Wishtree: apps that become yours")],
    "Wishtree is our entry for the virtax holiday hackathon. A person asks for a change to an app in plain words, an AI writes their own version of it, and each version runs in a virtual machine of its own on virtax. When the app itself gets a new release, every version meets it on forks of a snapshot of the running database, and nobody is switched to a version that failed its tests.": [("README.md", r"An entry for the hackathon of \[virtax\]"), ("README.md", r"of the running database with its memory\. A \*fork\* is a new machine that goes on from there"), ("README.md", r"Each person gets the new version, or keeps the old one if it \[passes our checks on a copy\]\([^)]*\) with the new data, or gets the normal app")],
    "In it: a wish, from one sentence to a version that is kept. An update with four wishes: one came along, two were written again, and one person kept the old version. We knew the four results of the update before, from earlier tests. In later runs, after the new release had said which label it renamed, the wish that stayed behind came along too: once in a run that failed, and on 28 December in one that passed. A hostile version that is refused. Our own server, killed in the middle of an update. A second app: its pictures are from containers. On virtax one run failed, by our mistake, and then one passed, with another wish. And three results that go against us.": [(STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"'), (STEPS, rf'^\d+ {IONA} \{{"tries":\{{"parent":null,"number":1,.*"how":"rebuilt"'), (UPDATE, ok("handed-in: did it come along: wanted and got 'yes'")), (UPDATE, ok("this-week: did it come along: wanted and got 'no'")), ("README.md", r"four wishes that had met this release before"), ("evidence/golden-2/README.md", r"release 2 names its renamed label \(#144\)"), ("evidence/golden-2/results/golden-2-2026-12-25-091235.txt", r"ok  this-week: did it come along: wanted and got 'yes'"), ("evidence/golden-2/results/golden-2-2026-12-25-091235.txt", r"^FAILED"), ("evidence/golden-2/results/golden-2-2026-12-28-150806.txt", r"ok  this-week: did it come along: wanted and got 'yes'"), ("evidence/golden-2/results/golden-2-2026-12-28-150806.txt", r"^all checks passed"), ("README.md", r"Our own server, killed twice in its switch"), ("docs/KNOWN.md", r"The first one failed at the first page, by a mistake of ours\. The second one passed")],
    "The film shows each moment twice: what a person sees, and what runs behind it. Every shot says on the screen whether it is a recording, a replay of a stored run, or a drawing. The people in the recordings are test programs. Nobody else has used the app.": [("README.md", r"Only our scripts have used it, on one Linux PC"), ("README.md", r"Only test programs have made wishes or updates on virtax, no person yet")],
    "The voice is an AI voice (Kokoro, “af_heart”), made on our own computer. AI agents wrote the code, the film and this text.": [("README.md", r"^## Written by AI agents")],
    "The subtitles are part of the picture. The player also has them as text, switched off at first.": [("site/public/film/wishtree-film.en.vtt", r"The film's subtitles are its spoken words \(an AI voice\)")],
    "Code and raw results, failed runs too (public on 2 January). Built on virtax 0.1.19.": [("site/README.md", r"The repository is public from 2 January"), ("README.md", r"In 0\.1\.19, which we use")],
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
    "It still makes mistakes. Of 20 harmless changes that we planted, it stopped 7, and it asked a person about 12 more.": [("evidence/faults/README.md", r"The comparison stops 7 of 20 harmless changes by mistake, and asks a person about 12 more"), ("README.md", r"7 of 20 harmless changes were stopped by mistake, and a person is asked about 12 more")],
    "Pages and saves are held. The live database stands still, and virtax takes a snapshot of it. That is the way back.": [("crates/updates/src/switch/steps.rs", r'(?s)"hold pages".*"pause saves".*"stand still".*TAKE_THE_POINT'), ("crates/updates/src/switch/mod.rs", r"Until the switch, everything can be taken back")],
    "The data get their new form while everybody waits.": [("crates/updates/src/switch/steps.rs", r'(?s)"hold pages".*"change the database".*"let saves in"')],
    "One transaction in the live database says which app is live, the old or the new one, and who has which version. It counts for everybody at once.": [("crates/updates/src/switch/mod.rs", r"one transaction in the\n//! live database")],
    "Saves and pages are let in again. In this run {} saves were answered meanwhile, and none was refused.": [(UPDATE, r"^ +a save during the switch waited \d+ ms at most, saved \d+, given back 0, refused 0, unknown 0$")],
    "If our server dies in the middle, only the live database can say whether the switch has happened. Then it goes on, or back.": [("crates/updates/src/switch/mod.rs", r"so that a crash at any moment leaves something to go on")],
    # The first screen: one wish (src/phases.ts)
    "An AI writes the change, and nobody reads its code. So every version runs locked in, in a virtual machine of its own, with virtax.": [(SAID, ok("the AI wrote it: wanted and got 'claude-opus-5-6'")), ("docs/ARCHITECTURE.md", r"\*\*Each version of the app\*\* runs in its own VM\. It has no route to the database, to the internet or to other VMs")],
    "Mira, a teacher, writes one sentence. Everybody else keeps the normal app.": [("README.md", r'Mira, a teacher, asks: "Show me who has missed two deadlines in a row\."'), ("site/src/story.json", r'"sentence": ?"Show me who has missed two deadlines in a row\."'), (SAID, ok("nobody else's row has changed"))],
    "An AI turns the sentence into a test. The app without the wish has to fail it, or the test proves nothing.": [(BUILDER, r"\*\*Test the check first,\*\* on the version without the wish\. If nothing fails there, it proves nothing and is rejected")],
    "The AI writes the change, on a copy. Mira’s app stays as it is.": [(BUILDER, r"apply it in a workspace machine"), (SAID, ok("parent-1 still uses the main app, and tries exactly their wish"))],
    "Mira tries the copy, with real data. “No” leaves nothing behind.": [(DATA, r"it reads the person's real data and saves the small records of the \*new\* wish\. Every other save is refused.*A \"no\" can then be undone completely")],
    "Mira said yes. Now it is Mira’s app, and nobody else’s has changed.": [("README.md", r"Mira's yes changes Mira's app only"), (SAID, ok("nobody else's row has changed"))],
    "Not open yet: others use Mira’s branch, each with a machine of their own, from the same tested start.": [("README.md", r"Sharing a version is not open yet")],
    "With an update, Mira’s wish comes along, written again and tested again.": [(STEPS, rf'^\d+ {MIRA} \{{"tries":\{{"parent":null,"number":2,.*"how":"rebuilt"'), (UPDATE, ok(f"{MIRA}: did it come along: wanted and got 'yes'"))],
    "Mira said no. The copy is gone, and Mira’s app is as it was.": [(BUILDER, r"\*\*No:\*\* the trial, its fork and its small records are removed")],
    "A drawing. Mira’s page is from a stored update run of 25 December, with test programs as the people. Mira’s version was built before that run, outside of our server.": [("README.md", r"Mira's hasn't: for our update runs it was built before, outside of our server"), (UPDATE, r"^ +kept teacher-1 /missed-deadlines"), ("README.md", r"Only test programs have made wishes or updates on virtax, no person yet")],
    # The diagram (src/phases.ts)
    "virtax runs whole virtual machines, and can copy one while it runs. Everything here stands on it.": [("README.md", r"a snapshot\]\(crates/updates/src/copy/mod\.rs\) of the running database with its memory\. A \*fork\* is a new machine that goes on from there")],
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
    "Nothing is built again: you keep what you tried.": [(BUILDER, r"Nothing is built again, so they get exactly what they tried")],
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
    # Safety
    "The AI can make mistakes, or be tricked by a text in the app. So bad code must not be able to reach anything.": [("docs/KNOWN.md", r"A review can miss code that hides well")],
    "Each version has a virtual machine of its own: no internet, no way to the database, no other version.": [("docs/ARCHITECTURE.md", r"It has no route to the database, to the internet or to other VMs")],
    "Data comes only through our server. virtax says which machine asks, a signed pass says for whom, and only what this person may see comes out. One attack here still works: two hostile versions together can hold up everybody else.": [("evidence/attacks/README.md", r"Flood the database from \*\*two\*\* hostile machines, each within its limits \| \*\*None\*\*"), ("README.md", r"asks virtax `WhoIs` for the calling machine"), (DATA, r"\| person, version, epoch \|")],
    "The app is shown in a closed frame, so it can’t press our buttons. One attack here still works: a teacher’s click sends a pupil’s form.": [("evidence/attacks/README.md", r"so that the teacher's next click sends the pupil's form \| \*\*None\*\*"), ("docs/ARCHITECTURE.md", r'Our own pages have other addresses \| On the same address, a hostile page could press "approve" as the owner'), ("site/src/below.json", r"Take a teacher's next click by a form\", \"state\": \"still-works|Take a teacher's next click by a form\",\"state\":\"still-works")],
    "The test checks what the AI understood, and you try it before your yes.": [(BUILDER, r"with a sentence in plain words that says what it tests"), (BUILDER, r"\*\*Try\.\*\* The user gets a trial fork")],
    "Two stored runs on virtax: one wish of a parent, then an update for four people who each have a wish. Every machine is drawn.": [("site/test_story.py", r"\S"), (UPDATE, r"^== four people have a version, and one has none")],
    # index.html: the head, and the sections below the first screen
    "One app, and a version of it for everybody who asks for one. Each version is tried on every update before anybody gets it.": [(SPEC, r"\*\*What the people see\.\*\*"), (UPDATE, ok("nobody saw a broken page"))],
    "Ask for a change, and the app changes only for you.": [(SAID, ok("nobody else's row has changed"))],
    "The bars show how many machines ran, one step after the other. They are no times.": [("site/story.py", r"an order, not a time")],
    "We tried 31 attacks. 26 are stopped, and we can show by what. 2 still work. 3 were stopped or not tried, and we can’t show by what.": [("README.md", r"3 were stopped or not tried, and we can't show by what"), ("site/test_below.py", "26, 2, 3"), ("README.md", r"\*\*31 attack scenes,\*\*.*26 stopped, and we show by what")],
    "15 ran on virtax, 16 without it.": [("site/test_below.py", "15, 16"), ("README.md", r"15 on virtax, 16 without it")],
    "The switch is the last phase of an update, and it has twelve steps. Choose where our server dies. Before the new app is live, it goes back. After that, it goes on.": [("crates/updates/src/switch/mod.rs", r"has the twelve steps in their order"), ("evidence/kill-switch/README.md", r"the next start has to go back\. Then .*\n.*the next start has to go forward")],
    "On virtax we killed it at two of them. The other places ran only on stand-ins. Do it with our real update code, on stand-ins": [("evidence/kill-switch/README.md", r"These are two runs, and two of the ten steps that a switch had then"), ("evidence/end-it/index.html", r"the engine, <code>crates/updates</code>, compiled for the browser without a change.*virtax, the database and the AI are the fakes"), ("crates/updates/tests/run/crash.rs", r"The program ends at every place")],
    "Nobody but our test programs has used it. These are our own numbers, and they are not good enough. Counted from the first one that passed, six updates on virtax passed and three failed, the last of them because 1 of 755 pages was an error page. Then the newest one, on 28 December, passed too.": [("README.md", r"Only test programs have made wishes or updates on virtax, no person yet"), ("README.md", r"\*\*Passed six times, .*Two runs between the passes, 7 before them and one after them \[did not pass\]"), ("README.md", r"The run after them failed too: all four wishes came along, but 1 of 755 pages was an error page"), ("evidence/golden-2/results/golden-2-2026-12-25-091235.txt", r"^FAILED  nobody saw a broken page"), ("README.md", r"the update passed on 28 December: \[all 48 checks\]"), ("evidence/golden-2/results/golden-2-2026-12-28-150806.txt", r"^all checks passed")],
    "An app comes to Wishtree as a package, with rules for who may see and change what. Tidewater is our second one: 60 invented people prepare a festival. One of them, Gustav, asks:": [("docs/KNOWN.md", r"A second app runs from a package"), ("docs/KNOWN.md", r"Whoever writes the package decides who sees what"), ("docs/KNOWN.md", r"The app is ours too, and its people are invented"), ("evidence/team-app-wishes/run/busy-people/result.json", r'"as": "gustav-')],
    "On the People page, show me next to each person how many open tasks they have and how many of those are late, like “3 open, 1 late”. Whoever has the most open tasks comes first, and people with the same number go by name.": [("evidence/team-app-wishes/run/busy-people/result.json", r'"words": "On the People page, show me next to each person how many open tasks they have and how many of those are late, like \\"3 open, 1 late\\"\. Whoever has the most open tasks comes first, and people with the same number go by name\."')],
    "A real AI wrote a test from these words, and then the change. It passed at the first try, in containers.": [("evidence/team-app-wishes/README.md", r"came out, each at the first try:\*\* the AI wrote a check from the words, then the code")],
    "Another wish failed once before it passed, and an update five times": [("evidence/team-app-wishes/live/team-app-2026-12-28-114926.txt", r"^FAILED, see above$"), ("evidence/team-app-wishes/live/team-app-2026-12-28-123615.txt", r"^all checks passed, everything removed$"), ("docs/KNOWN.md", r"The five runs before the first green one were\n +red")],
    "On virtax another wish of this app passed at the second run, with test programs as the people. An update of this app has passed in containers only, after five runs that didn’t. All three wishes": [("docs/KNOWN.md", r"An update of it has passed in containers only"), ("docs/KNOWN.md", r"The five runs before the first green one were\n +red"), ("evidence/team-app-update/run-6.txt", r"^whole wish: passed"), ("docs/KNOWN.md", r"The first one failed at the first page, by a mistake of ours\. The second one passed: two test programs in the place\n +of people made the same wish, one kept it, and one said no"), ("evidence/team-app-wishes/live/team-app-2026-12-28-114926.txt", r"^FAILED, see above$"), ("evidence/team-app-wishes/live/team-app-2026-12-28-123615.txt", r"^all checks passed, everything removed$")],
    "Drag the line to compare. These are two pictures from the stored run of 28 December.": [("evidence/team-app-wishes/README.md", r"^\*\*28 December 2026\. All three wishes"), ("evidence/team-app-wishes/README.md", r"Pictures before and after, from the AI's code")],
    "All the limits that we know": [("docs/KNOWN.md", r"\S")],
    "wishes survived our first update test. We wanted 9.": [("evidence/first-test-2/RESULT.md", r"^\*\*The target was 9 of 10, so we missed it"), ("site/index.html", r"<b>6 of 10</b><span class=\"units\" data-units=\"survived\">")],
    "harmless changes were stopped by mistake. A person is asked about 12 more.": [("evidence/faults/README.md", r"stops 7 of 20 harmless changes by mistake, and asks a person about 12 more"), ("site/index.html", r"<b>7 of 20</b><span class=\"units\" data-units=\"harmless\">")],
    "wishes from our own builder were right in every line. Two AI judges counted.": [("README.md", r"Two judges, both AI agents"), ("evidence/ten-wishes/README.md", r"Two judges: .* and 2 or 3 of 10 wishes in\nevery line"), ("site/index.html", r"<b>2 or 3 of 10</b><span class=\"units\" data-units=\"right\">")],
    "attacks still work.": [("site/test_below.py", "26, 2, 3"), ("site/index.html", r"<b>2 of 31</b><span class=\"units\" data-units=\"attacks\">")],
    "Every number here has its raw file, also the runs that failed. This counts the numbers of our README again. It needs Python, git and the whole history.": [("README.md", r"`evidence/check-readme` needs only Python `3\.10\+`, git and the whole history")],
    "This plants one fault and one harmless change, and you see what our tests notice. It needs Linux, Rust, gcc, Docker, uv and jq.": [("README.md", r"`evidence/faults/run\.sh F01 H03` puts \[one fault and one harmless change\].*Linux, with Rust, gcc, Docker, uv and jq")],
    "Or try to get a mistake past us, in your browser": [("evidence/past-us/index.html", "Try to get a mistake past us")],
    "Make a wish on your own computer. You need Linux, Docker, Rust and a C compiler, and no key. The code is public on 2 January.": [("site/README.md", r"The repository is public from 2 January"), ("README.md", r"without virtax or an AI key, on Linux with Docker, Rust and gcc")],
    "Containers stand in for virtax, and an AI’s stored answers to three wishes for the AI.": [("README.md", r"plays an AI's answers to \[three wishes\]")],
    "The code and the README": [("README.md", r"\S")],
}


def phases_ts():
    """src/phases.ts, without the words of the wish check as long as it isn't merged: they are ready, and nobody sees them."""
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
    phases = re.findall(r"\b(?:says|what|why|fails): '([^']+)'", text)
    found += [*phases, *re.findall(r"export const NOTHING_LEFT = '([^']+)'", text), *re.findall(r"export const MADE = `([^$`]+)\$", text)]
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


class Links(unittest.TestCase):
    def test_every_file_that_the_page_links_to_is_there(self):
        zoom, below = ((HERE / "src" / name).read_text(encoding="utf-8") for name in ("zoom.ts", "below.json"))
        files = {*re.findall(r"(?:code|raw): '([^']+)'", zoom + phases_ts()), *re.findall(r'"file":"([^"]+)"', below), f"{RUN}.txt", *re.findall(r"/blob/main/([^\"#]+)", (HERE / "index.html").read_text(encoding="utf-8"))}
        self.assertGreater(len(files), 10)
        self.assertEqual([file for file in files if not (ROOT / file).is_file()], [])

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
