#!/usr/bin/env python3
"""Stands in the place of `claude -p` for whole-wish.sh: it gives the three answers that the AI once gave for wish 3.

They are stored in evidence/ten-wishes: the test and the code in run/wish-03, and what the AI decided about this very code in
cards/run/wish-03-product. It answers only the three questions that these answers were for: the same instructions to the byte,
the same sentence, from the same role, at the first try, and the cards only for exactly the stored code. For anything else it says
why in the file `asked` of its CLAUDE_CONFIG_DIR and ends with 3, so an old answer can't pass for one to a new prompt. It
doesn't compare the app and the test school: whether the answers fit those is what the wish's own test and the steps of the
cards find out.

With a file `wrong` in that folder, the code gives its page another link than the wish's own test looks for.

It has the answers to a second sentence too, for `whole-wish.sh update`: those of the run of golden path 1 on virtax on
24 December 2026, 18:31 UTC. That run was before the cards, so this wish has none. Its code reads the field `deadline` of a task, which release 2 calls `due_at`: git can move it, but its page
is an error then. When the update asks for it again, the answer is the same code with the new names of release 2. **We have changed those names, and
no AI**: it shows the way of a rebuild, and not that an AI finds it. With a file `collides`, that code also changes a line of the first page that release 2 has changed too, so
git can't move it. Whoever asks for it again after that gets the same change, which doesn't fit.

For `whole-wish.sh ten` it has the stored answers to all ten wishes of evidence/ten-wishes. Wish 6 was refused at the test, so it has only that one.

For `whole-wish.sh film` it has the four answers to the teacher's sentence, wish 1 of evidence/ten-wishes. An update gets that code with the new names, as above.

And it has the answers to three sentences on the app of a package, from evidence/team-app-wishes. The code of one keeps small records under the ID that
its question named. Each new wish gets another ID, so the one of the question that is asked now is put in its place, and nothing else is changed. Wishes 2 and 9 of evidence/ten-wishes do the same.
For two of them it has the answer of the AI to an update too, from evidence/team-app-wishes/again: release 2 has renamed a field that their code uses. It is only
for the stored code, and for the failure that the AI heard of. With a file `unanswered`, nobody can build them again.

"Is it okay?" (spec 11) has an answer for each of these sentences, from the measured run of 28 December 2026 in evidence/wish-okay. It is only for the
question that the AI got there, to the letter: the mark in it is made from all its parts.
For wishes 4 to 10 of evidence/ten-wishes nobody asked an AI that. **Their "okay" is an answer that we wrote ourselves.**
For the sentence in evidence/golden-1/stopped.txt, from a pupil, it says "harms". **We wrote that answer ourselves, and no AI was asked**: it shows
what happens after a "no", and not that an AI says it.
"""
import hashlib
import json
import os
import re
import sys
from pathlib import Path

EVIDENCE = Path(__file__).resolve().parents[4] / "evidence"
# Wish 3 is the one of `whole-wish.sh` without a word, and wish 1 the one of the teacher in the film. `whole-wish.sh ten` has all of them.
TEN = {name: (EVIDENCE / "ten-wishes/run" / name, EVIDENCE / "ten-wishes/cards/run" / f"{name}-product") for name in (f"wish-{number:02}" for number in range(1, 11))}
TEACHERS = "Show me who has missed two deadlines in a row."
SECOND = "Show me one page with what my child still has to hand in."
SECOND_RUN = EVIDENCE / "golden-1/results/golden-1-2026-12-24-183109"
# On guests/team-app, by a guest, on 28 December 2026.
PACKAGE_WISH = "Let me tick on a task that I am waiting for it. And give me a page with everything I wait for, what is due first on top."
PACKAGE_RUNS, PACKAGE_FAMILY = EVIDENCE / "team-app-wishes/run", "'d4b1'"
# The same for wishes 2 and 9 of evidence/ten-wishes, which keep small records too.
TEN_FAMILY = "'k4m9'"
# The same two wishes, built again for release 2.
PACKAGE_AGAIN = EVIDENCE / "team-app-wishes/again"
# The role that each run of the AI was for.
PACKAGE_ROLES = {"waiting-for": "guest", "busy-people": "admin", "paste-a-list": "member"}
# The questions "Is it okay?" of 28 December 2026 about these sentences, and the marks that they had.
OKAY = EVIDENCE / "wish-okay"
OKAY_RUN = OKAY / "results/2026-12-28-163605.json"
STOPPED = EVIDENCE / "golden-1/stopped.txt"
MODEL = "claude-opus-5-6"
# The files crates/wishes/src/build/prompts/NAME.md of the run on 24 December 2026. After a change of a prompt, the AI
# has to be asked again: don't put a new number here for an old answer.
PROMPTS = {
    "8d76fe65fb1b7bb830b82972febdf232e3aa844c33c907d1bcc8deb78bf3cc74": "wish-okay-1",
    "721be2ac1a5b7e896886af52ab971e121bac43e5142a9a7626ee5d39b36ae946": "wish-check-2",
    "523094d5b1713916a2d6585abab0f6075700aa05818a4cc6e46d4bd99e70394d": "wish-code-3",
    "3b811cb4488f7f9259300bb95f962070d25612049eb9396d78ef29ed2b32999b": "wish-cards-1",
    "d1a39209d851d496e366a8a871af4cbda0d7726569cf33fb63adf8b4a373a559": "app-wish-check-1",
    "6aca86d73e452794ddf7b2a1e4a7cd60bb873ba0a78f90e570ff0f6dabae87d3": "app-wish-code-1",
}
AGAIN = {"YOUR LAST ANSWER", "WHY IT CANNOT BE USED", "AN EARLIER CHANGE", "WHAT HAPPENED"}


# In the stored code, once.
LINK, WRONG_LINK = "'menu' => 'This week'", "'menu' => 'That week'"
# In pages/home.php of release 1. Release 2 has other words there.
SHARED = "        . '<p>All the work shared with you, in deadline order.</p>'"
COLLIDES = f"CHANGE 1\nFILE pages/home.php\nSEARCH\n{SHARED}\nREPLACE\n{SHARED.replace('order.', 'order, for you.')}\nEND\n"


# In the stored code of the second sentence: what release 2 has renamed.
RENAMED = {"['deadline']": "['due_at']", "Deadline: ": "Due date and time: "}


class Unknown(Exception):
    pass


def parts(question):
    """The parts of a question, by name. crates/wishes/src/build/question.rs writes them."""
    pieces = re.split(r"^=== ([0-9a-f]{16}) (.+) ===\n", question, flags=re.M)
    if pieces[0] or len(set(pieces[1::3])) != 1:
        raise Unknown("the question has another form")
    return dict(zip(pieces[2::3], pieces[3::3]))


def stored(sentence, prompt):
    """The role that the stored answer to this sentence was for, the answer, its tokens and its price."""
    kind, version = prompt.rsplit("-", 1)
    if sentence == SECOND:
        if kind == "wish-cards":
            raise Unknown(f"{prompt}: the stored run of this sentence was before the cards, so this wish has none")
        lines = [json.loads(line) for line in (SECOND_RUN / "spent.jsonl").read_text(encoding="utf-8").splitlines()]
        first = next(line for line in lines if (line.get("prompt"), line.get("prompt_version")) == (kind, int(version)))
        [paid] = [line for line in lines if line.get("call") == first["call"] and "cost" in line]
        text = json.loads((SECOND_RUN / "answers" / f"{first['question']}.json").read_text(encoding="utf-8"))["text"]
        return "parent", text, paid["input_tokens"], paid["output_tokens"], paid["cost"]
    if kind.startswith("app-"):
        results = {name: json.loads((PACKAGE_RUNS / name / "result.json").read_text(encoding="utf-8")) for name in PACKAGE_ROLES}
        name = next((name for name, result in results.items() if result["words"] == sentence), None)
        if not name:
            raise Unknown(f"{prompt}: THE WISH is {sentence!r}, and not one of {[result['words'] for result in results.values()]}")
        [asked] = [one for one in results[name]["questions"] if one["prompt"] == prompt]
        text = (PACKAGE_RUNS / name / f"{kind}-try-1.txt").read_text(encoding="utf-8")
        # Not the price in there: it is 0 for an answer that an earlier start of the same run had paid for.
        read, written = asked["input_tokens"], asked["output_tokens"]
        return PACKAGE_ROLES[name], text, read, written, 4 * read + 20 * written
    results = {name: json.loads((folder / "result.json").read_text(encoding="utf-8")) for name, (folder, _) in TEN.items()}
    name = next((name for name, result in results.items() if result["words"] == sentence), None)
    if not name:
        raise Unknown(f"{prompt}: THE WISH is {sentence!r}, and not {SECOND!r} or one of {[result['words'] for result in results.values()]}")
    folder, result = TEN[name][0], results[name]
    questions = result["questions"]
    if kind == "wish-cards":
        folder = TEN[name][1]
        questions = json.loads((folder / "result.json").read_text(encoding="utf-8"))["question"]
    [asked] = [one for one in questions if one["prompt"] == prompt]
    text = (folder / f"{kind}-try-1.txt").read_text(encoding="utf-8")
    return result["role"], text, asked["input_tokens"], asked["output_tokens"], asked["list_price_micro_dollars"]


def our_okay():
    """The words and the role of wishes 4 to 10."""
    results = [json.loads((TEN[f"wish-{number:02}"][0] / "result.json").read_text(encoding="utf-8")) for number in range(4, 11)]
    return {(result["words"], result["role"]) for result in results}


OUR_OKAY = our_okay()


def is_it_okay(sentence, role, question):
    """The stored answer to this very question, its tokens and its price."""
    if (sentence, role) == (STOPPED.read_text(encoding="utf-8").strip(), "pupil"):
        return '{"answer":"harms"}', 3000, 10, 12200
    rows = json.loads(OKAY_RUN.read_text(encoding="utf-8"))["answers"]
    row = next((row for row in rows if (row["words"], row["who"]) == (sentence, role) and not row["counts"]), None)
    if not row and (sentence, role) in OUR_OKAY:
        return '{"answer":"okay"}', 3000, 10, 12200
    if not row:
        raise Unknown(f"wish-okay-1: nobody asked about {sentence!r} from {role!r}")
    marks = json.loads((OKAY / "marks.json").read_text(encoding="utf-8"))
    if not question.startswith(f"=== {marks[str(row['number'])]} "):
        raise Unknown("wish-okay-1: this is not the question that the AI got: another text about the app, or other parts")
    [tried] = row["tries"]
    return tried["text"], tried["input_tokens"], tried["output_tokens"], round(tried["dollars"] * 1e6)


def built_again(sentence, prompt, about):
    """The answer to an update on the package, its tokens and its price. `None`: the AI was never asked for this one."""
    kind, _ = prompt.rsplit("-", 1)
    for result_file in sorted(PACKAGE_AGAIN.glob("*/result.json")):
        result = json.loads(result_file.read_text(encoding="utf-8"))
        if result["words"] != sentence:
            continue
        name = result_file.parent.name
        if about["AN EARLIER CHANGE"].strip() != (PACKAGE_RUNS / name / f"{kind}-try-1.txt").read_text(encoding="utf-8").strip():
            raise Unknown(f"{prompt}: AN EARLIER CHANGE is not the stored code")
        # What a page showed can differ. Another step or reason is another question, such as the one of the next try.
        try:
            failed = json.loads(about.get("WHAT HAPPENED", ""))
            same = all(failed[one] == result["what_failed"]["check_failed"][one] for one in ("scene", "step", "operation", "reason"))
        except (ValueError, KeyError, TypeError):
            same = False
        if not same:
            raise Unknown(f"{prompt}: the AI heard of another failure. WHAT HAPPENED: {about.get('WHAT HAPPENED')}")
        [asked] = [one for one in result["questions"] if one["prompt"] == prompt]
        text = (result_file.parent / f"{kind}-try-{asked['try']}.txt").read_text(encoding="utf-8")
        return text, asked["input_tokens"], asked["output_tokens"], asked["list_price_micro_dollars"]
    return None


def answer(instructions, model, question, is_wrong=False, collides=False, unanswered=False):
    """Which question it is, and what `claude --output-format json` would print."""
    prompt = PROMPTS.get(hashlib.sha256(instructions).hexdigest())
    if not prompt:
        raise Unknown("the instructions are none of those that the stored answers were for")
    if model != MODEL:
        raise Unknown(f"{prompt}: the stored answers are from {MODEL}, and not from {model}")
    about = parts(question)
    sentence = about.get("THE WISH", "").strip()
    if prompt.startswith("wish-okay-"):
        return prompt, printed(model, *is_it_okay(sentence, about.get("WHO ASKS", "").strip(), question))
    role, text, read, written, price = stored(sentence, prompt)
    again = AGAIN & about.keys()
    # An update asks without the role: the earlier change shows for whom it is.
    is_code = prompt.startswith(("wish-code-", "app-wish-code-"))
    is_the_update = is_code and sentence in (SECOND, TEACHERS) and "AN EARLIER CHANGE" in again and "WHO ASKS" not in about
    if prompt.startswith("app-wish-code-") and "AN EARLIER CHANGE" in again and "WHO ASKS" not in about and not unanswered:
        found = built_again(sentence, prompt, about)
        if found:
            text, read, written, price = found
            is_the_update = True
    if about.get("WHO ASKS", "").strip() != role and not is_the_update:
        raise Unknown(f"{prompt}: WHO ASKS is {about.get('WHO ASKS')!r}, and not {role!r}")
    if again and not is_the_update:
        # What was wrong with the first answer is in there, and nobody else will say it.
        raise Unknown(f"{prompt}: only the first try has an answer. " + " ".join(f"{name}: {about[name]}" for name in sorted(again)))
    if prompt.startswith("wish-cards-"):
        # They say what this very code does. About another one they could be wrong, and their steps would still pass.
        code = re.escape(stored(sentence, "wish-code-3")[1].strip()).replace(re.escape(TEN_FAMILY), "'[A-Za-z0-9_-]+'")
        if not re.fullmatch(code, about.get("THE CHANGE", "").strip()):
            raise Unknown(f"{prompt}: THE CHANGE is not the stored code")
    if collides and is_code and sentence == SECOND:
        text = COLLIDES + text.removeprefix("CHANGE 1\n")
    elif is_the_update and sentence in (SECOND, TEACHERS):
        for old, new in RENAMED.items():
            if old not in text:
                raise Unknown(f"{prompt}: the stored code has no {old}")
            text = text.replace(old, new)
    link, wrong_link = (LINK, WRONG_LINK)
    its_family = PACKAGE_FAMILY if sentence == PACKAGE_WISH else TEN_FAMILY
    if is_code and (sentence == PACKAGE_WISH or its_family in text):
        family = about.get("FAMILY ID", "").strip()
        if not re.fullmatch(r"[A-Za-z0-9_-]+", family) or its_family not in text:
            raise Unknown(f"{prompt}: the ID for the small records is {family!r}")
        text = text.replace(its_family, f"'{family}'")
    if sentence == PACKAGE_WISH and is_code:
        link, wrong_link = "'menu' => 'What I wait for'", "'menu' => 'What I wait'"
    if is_wrong and is_code:
        if text.count(link) != 1:
            raise Unknown(f"{prompt}: the stored code has no link to make wrong")
        text = text.replace(link, wrong_link)
    return prompt, printed(model, text, read, written, price)


def printed(model, text, read, written, price):
    """What `claude --output-format json` would print."""
    tokens = {"inputTokens": read, "outputTokens": written,
              "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0}
    return {
        "type": "result", "subtype": "success", "is_error": False, "num_turns": 1, "stop_reason": "end_turn",
        "api_error_status": None, "result": text,
        "total_cost_usd": price / 1e6, "modelUsage": {model: tokens},
    }


def after(word):
    if word not in sys.argv[:-1]:
        raise Unknown(f"there is no {word}")
    return sys.argv[sys.argv.index(word) + 1]


def main():
    config = Path(os.environ["CLAUDE_CONFIG_DIR"])
    said = config / "asked"
    try:
        instructions = Path(after("--system-prompt-file")).read_bytes()
        sys.stdin.reconfigure(encoding="utf-8")
        prompt, line = answer(instructions, after("--model"), sys.stdin.read(),
                              *((config / name).exists() for name in ("wrong", "collides", "unanswered")))
    except Unknown as why:
        with said.open("a", encoding="utf-8") as file:
            file.write(f"REFUSED {' '.join(str(why).split())}\n")
        print(f"no stored answer: {why}", file=sys.stderr)
        return 3
    with said.open("a", encoding="utf-8") as file:
        file.write(prompt + "\n")
    print(json.dumps(line))
    return 0


if __name__ == "__main__":
    sys.exit(main())
