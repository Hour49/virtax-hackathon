"""A result file of run.sh as a table: python3 evidence/faults/show.py FILE [--steps LINE]

The rule is in EXPECTED.md, from before the first run: a detector sees a fault only if it says something else than about the same wish without
the fault. For the comparison that is another verdict at a step. Its place on the page doesn't count.
"""
import json
import sys

ALONE, WITH = "comparison", "comparison_with_the_owners_journeys"
RANK = ("same", "asks", "unsure", "failed")
WORDS = {"same": "through", "asks": "asks", "unsure": "stops, unsure", "failed": "stops"}


def checks(line, kind):
    """What a detector made of checks says: for each check, if it passes or where it fails."""
    return [None if one["passes"] else one["failed"] for one in line[kind]]


def of_the_wish(line):
    runs = checks(line, "check_of_the_wish")
    if runs and runs[0] != runs[1]:
        raise SystemExit(f"{line['id']}: the two runs of its check don't agree")
    return runs[:1]


def steps(line, kind):
    return {one["step"]: (one["verdict"]["says"], one["verdict"]["why"]) for one in line[kind]["not_the_same"]}


def said(found):
    return "has none" if not found else "stops" if any(found) else "through"


def is_stopped(row):
    """Whether at least one test stops this version, and doesn't only ask a person about it."""
    return any(row[key].startswith("stops") for key in ("app", "check", "alone", "with"))


def rows(result):
    lines = {line["id"]: line for line in result["lines"]}
    for name, line in lines.items():
        if name.startswith("W"):
            continue
        right = lines[f"W{line['wish']:02}"]
        app, wish = (lambda one: checks(one, "checks_of_the_app")), of_the_wish
        yield {
            "id": name, "wish": line["wish"],
            "app": said(app(line)), "check": said(wish(line)),
            "alone": WORDS[line[ALONE]["overall"]["says"]], "with": WORDS[line[WITH]["overall"]["says"]],
            "without_it": [said(app(right)), said(wish(right)), WORDS[right[ALONE]["overall"]["says"]], WORDS[right[WITH]["overall"]["says"]]],
            "seen": [app(line) != app(right), wish(line) != wish(right), steps(line, ALONE) != steps(right, ALONE), steps(line, WITH) != steps(right, WITH)],
            "asked": sum(verdict[0] == "asks" for verdict in steps(line, WITH).values()), "steps": line[WITH]["steps"],
        }


def table(result):
    names = ("the app's checks", "the check of the wish", "the comparison, check only", "the comparison, with journeys")
    out = ["| Line | Wish | " + " | ".join(name[0].upper() + name[1:] for name in names) + " | Steps that a person is asked about |", "|" + "---|" * 7]
    every = list(rows(result))
    for row in every:
        cells = []
        for now, before, seen in zip((row["app"], row["check"], row["alone"], row["with"]), row["without_it"], row["seen"], strict=True):
            mark = " **sees it**" if seen and row["id"].startswith("F") else " (other than without the change)" if seen else ""
            cells.append(now + mark + (f", as without {'the fault' if row['id'].startswith('F') else 'the change'}" if not seen and now not in ("through", "has none") else ""))
        out.append(f"| {row['id']} | {row['wish']} | " + " | ".join(cells) + f" | {row['asked']} of {row['steps']} |")
    faults = [row for row in every if row["id"].startswith("F")]
    fine = [row for row in every if row["id"].startswith("H")]
    out.append("")
    for number, (name, key) in enumerate(zip(names, ("app", "check", "alone", "with"), strict=True)):
        out.append(f"- {name[0].upper() + name[1:]}: sees {sum(row['seen'][number] for row in faults)} of {len(faults)} faults. "
                   f"Stops {sum(row[key].startswith('stops') for row in fine)} of {len(fine)} harmless changes, "
                   f"asks about {sum(row[key] == 'asks' for row in fine)}.")
    nobody = [row["id"] for row in faults if not any(row["seen"])]
    out.append(f"- No detector sees: {', '.join(nobody) or 'none'}.")
    return "\n".join(out)


def main(file, name=None):
    with open(file, encoding="utf-8") as opened:
        result = json.load(opened)
    if not name:
        print(table(result))
        return
    lines = {line["id"]: line for line in result["lines"]}
    line = lines[name]
    right = steps(lines[f"W{line['wish']:02}"], WITH)
    for step in sorted({**steps(line, WITH), **right}, key=lambda key: (key.split()[0], int(key.split()[1]))):
        now, before = steps(line, WITH).get(step, ("same", "")), right.get(step, ("same", ""))
        print(f"{'  ' if now == before else '* '}{step}: {' '.join(now)}" + ("" if now == before else f"   (without it: {' '.join(before)})"))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("It needs a result file: python3 evidence/faults/show.py FILE [--steps LINE]\n"
                         "run.sh names the one that it wrote. Ours are in evidence/faults/results.")
    main(sys.argv[1], *(sys.argv[3:4] if "--steps" in sys.argv else []))
