"""Asks the clean call what it was given, and stores the answer in proof/. One model call, once."""
from pathlib import Path

import ask

answer, call = ask.ask("""List everything you were given besides this task, one line for each piece, in the order you got it: what kind of thing it is, and \
its first five words. Kinds are for example: system prompt, reminder, file, memory, tool, skill, server, date, folder, name, address, account.
Then write one line for each of these that you were NOT given: files, memory, instructions from a CLAUDE.md, tools, skills, servers.
If you were given an e-mail address, say that there is one, and don't repeat it.""", Path(__file__).parent / "proof")
print(answer, "\n", {k: call[k] for k in ("model", "effort", "stop_reason", "num_turns", "duration_ms", "total_cost_usd")}, call["usage"])
