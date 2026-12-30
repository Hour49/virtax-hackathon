# First tries

Code that we wrote to learn something, and then did not use. The product is in [apps](../apps/README.md) and [crates](../crates/README.md).

[**live**](live/README.md) has the first questions that we asked virtax, on 24 December 2026: can it tell two copies apart, how much memory does one more copy take, and what does a copy of a running database know? The raw files are in [live/results](live/results).

Three answers changed what we built:

- virtax answers before the memory of a snapshot is taken. So saves wait until the snapshot is ready.
- A copy wakes up with the connections and locks of people who are not there. So we end those first.
- A new machine can get the address of a removed one. So the doorman asks virtax twice, before and after it reads a request.

The numbers for each are in [live](live/README.md), with what may be said about them and what not.

**Next:** [what the product does with it](../docs/RESULTS.md#what-virtax-does-here).
