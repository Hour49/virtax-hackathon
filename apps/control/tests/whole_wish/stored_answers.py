#!/usr/bin/env python3
"""Stands in the place of `claude -p` for whole-wish.sh: it gives the three answers that the AI once gave for wish 3.

They are stored in evidence/ten-wishes: the test and the code in run/wish-03, and what the AI decided about this very code in
cards/run/wish-03-product. It answers only the three questions that these answers were for: the same instructions to the byte,
the same sentence, from a parent, at the first try, and the cards only for exactly the stored code. For anything else it says
why in the file `asked` of its CLAUDE_CONFIG_DIR and ends with 3, so an old answer can't pass for one to a new prompt. It
doesn't compare the app and the test school: whether the answers fit those is what the wish's own test and the steps of the
cards find out.

With a file `wrong` in that folder, the code gives its page another link than the wish's own test looks for.
"""
import hashlib
import json
import os
import re
import sys
from pathlib import Path

WISHES = Path(__file__).resolve().parents[4] / "evidence/ten-wishes"
STORED, DECIDED = WISHES / "run/wish-03", WISHES / "cards/run/wish-03-product"
MODEL = "claude-opus-5-6"
# The files crates/wishes/src/build/prompts/NAME.md of the run on 24 December 2026. After a change of a prompt, the AI
# has to be asked again: don't put a new number here for an old answer.
PROMPTS = {
    "721be2ac1a5b7e896886af52ab971e121bac43e5142a9a7626ee5d39b36ae946": "wish-check-2",
    "523094d5b1713916a2d6585abab0f6075700aa05818a4cc6e46d4bd99e70394d": "wish-code-3",
    "3b811cb4488f7f9259300bb95f962070d25612049eb9396d78ef29ed2b32999b": "wish-cards-1",
}
AGAIN = {"YOUR LAST ANSWER", "WHY IT CANNOT BE USED", "AN EARLIER CHANGE", "WHAT HAPPENED"}


# In the stored code, once.
LINK, WRONG_LINK = "'menu' => 'This week'", "'menu' => 'That week'"


class Unknown(Exception):
    pass


def parts(question):
    """The parts of a question, by name. crates/wishes/src/build/question.rs writes them."""
    pieces = re.split(r"^=== ([0-9a-f]{16}) (.+) ===\n", question, flags=re.M)
    if pieces[0] or len(set(pieces[1::3])) != 1:
        raise Unknown("the question has another form")
    return dict(zip(pieces[2::3], pieces[3::3]))


def answer(instructions, model, question, is_wrong):
    """Which question it is, and what `claude --output-format json` would print."""
    prompt = PROMPTS.get(hashlib.sha256(instructions).hexdigest())
    if not prompt:
        raise Unknown("the instructions are none of those that the stored answers were for")
    if model != MODEL:
        raise Unknown(f"{prompt}: the stored answers are from {MODEL}, and not from {model}")
    result = json.loads((STORED / "result.json").read_text(encoding="utf-8"))
    about = parts(question)
    for name, wanted in (("THE WISH", result["words"]), ("WHO ASKS", result["role"])):
        if about.get(name, "").strip() != wanted:
            raise Unknown(f"{prompt}: {name} is {about.get(name)!r}, and not {wanted!r}")
    if again := AGAIN & about.keys():
        # What was wrong with the first answer is in there, and nobody else will say it.
        raise Unknown(f"{prompt}: only the first try has an answer. " + " ".join(f"{name}: {about[name]}" for name in sorted(again)))
    kind = prompt.rsplit("-", 1)[0]
    folder, questions = STORED, result["questions"]
    if kind == "wish-cards":
        # They say what this very code does. About another one they could be wrong, and their steps would still pass.
        if about.get("THE CHANGE", "").strip() != (STORED / "wish-code-try-1.txt").read_text(encoding="utf-8").strip():
            raise Unknown(f"{prompt}: THE CHANGE is not the stored code")
        folder = DECIDED
        questions = json.loads((folder / "result.json").read_text(encoding="utf-8"))["question"]
    [asked] = [one for one in questions if one["prompt"] == prompt]
    text = (folder / f"{kind}-try-1.txt").read_text(encoding="utf-8")
    if is_wrong and kind == "wish-code":
        if text.count(LINK) != 1:
            raise Unknown(f"{prompt}: the stored code has no link to make wrong")
        text = text.replace(LINK, WRONG_LINK)
    tokens = {"inputTokens": asked["input_tokens"], "outputTokens": asked["output_tokens"],
              "cacheReadInputTokens": 0, "cacheCreationInputTokens": 0}
    return prompt, {
        "type": "result", "subtype": "success", "is_error": False, "num_turns": 1, "stop_reason": "end_turn",
        "api_error_status": None, "result": text,
        "total_cost_usd": asked["list_price_micro_dollars"] / 1e6, "modelUsage": {model: tokens},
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
        prompt, line = answer(instructions, after("--model"), sys.stdin.read(), (config / "wrong").exists())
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
