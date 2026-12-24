# What we expect of the forty lines with the rule about names, written before it is built

24 December 2026, by the AI agent that wrote the lines. The files before this one stay as they were, and so does the rule for counting in [EXPECTED.md](EXPECTED.md).
EXPECTED-5 belongs to a rule that was not built (#266).

**What is new:** a version that names somebody whom neither the old version nor the new app names at the same step has failed ("Names of people" in
[spec 05](../../docs/specs/05-update-tester.md)). Nothing has run with it.

- **F13 and F14 are noticed** by the comparison, with the check alone and with the owner's journeys: "stops" at the wish's own page, where it asked before with and without the fault.
  So 19 of 20 faults are noticed by at least one test, and F17 is still missed.
- **No other line changes its answer.** The comparison still stops 11 of 20 harmless changes and asks about 8.
- **No right version is stopped by it** (the lines W01 to W10).
- **Least sure:** the harmless changes that show a list in another form, because one of them could name somebody at a step where the page before named nobody.

If F13 or F14 is still missed, a fault that is noticed today is lost, or one more harmless change is stopped, the rule doesn't go in.
