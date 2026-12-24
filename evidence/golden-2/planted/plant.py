#!/usr/bin/env python3
"""plant.py ANSWER FAULT > NEW_ANSWER: a real answer of the AI, with one mistake more. Its wish stays as it was."""
import json
import sys

FAULTS = {
    # The wish's own check writes no message, and the owner's only looks whether the text is there.
    "sends-twice": ("pages/messages.php",
        "        save_or_error(fn() => $api->sendMessage($body), '/messages', $errors);",
        "        save_or_error(fn() => [$api->sendMessage($body), $api->sendMessage($body)], '/messages', $errors);"),
    # The wish is about messages. The owner's check looks for a task on this page, and not where it stands.
    "wrong-order": ("lib/upcoming.php",
        "    usort($future, fn(array $a, array $b): int => [$a['due_at'], $a['id']] <=> [$b['due_at'], $b['id']]);",
        "    usort($future, fn(array $a, array $b): int => [$b['due_at'], $b['id']] <=> [$a['due_at'], $a['id']]);"),
}
answer, fault = sys.argv[1:]
kept = json.load(open(answer, encoding="utf-8"))
file, old, new = FAULTS[fault]
head, done, rest = kept["text"].rpartition("\nDONE")
assert done and not rest.strip(), "the answer does not end with DONE"
kept["text"] = f"{head}\nFILE {file}\nSEARCH\n{old}\nREPLACE\n{new}\nEND{done}{rest}"
json.dump(kept, sys.stdout, ensure_ascii=False, separators=(",", ":"))
