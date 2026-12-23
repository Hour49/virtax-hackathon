> Research result for [spec 04](../specs/04-wish-builder.md), December 2026. Ideas only, no copied code. What we decided is in the spec. It can differ from this text.

# R-4. Wish builder: patches, checks, check format

Research done 2026-12-23. Nothing here was run by us. Repo facts are from the GitHub and crates.io APIs on that day.

## 1. The answer

The AI should write its code change as plain-text search-and-replace blocks (not a unified diff, and not code inside JSON); our own Rust code applies them on the host with a strict "matches exactly once" rule, all or nothing, and stores a unified diff that we compute ourselves. The check stays a JSON document, run by a small HTTP-plus-HTML runner of our own (no browser, because the class app is built on the server), and it is written and frozen before the patch is judged. A check is accepted per expectation: at least one must fail on the base and pass on the version, none may fail on the version, two runs must agree, and we record how many edit blocks the check notices when each is taken out.

## 2. Best options

| Option | What it does | Licence | Alive | Fit |
|---|---|---|---|---|
| [Aider](https://github.com/Aider-AI/aider) edit formats ([docs](https://aider.chat/docs/more/edit-formats.html)) | Search/replace blocks per file, applied with a ladder of matching rules, failures sent back to the model | Apache-2.0 | 50k stars, last release v0.86.0 on 2025-08-09, last push 2026-05: slowing | **Idea yes.** Python, so no dependency. Same format is used by [Agentless](https://arxiv.org/abs/2407.01489) (sec. 3.2) |
| [Hurl](https://github.com/Orange-OpenSource/hurl) | Text files of HTTP requests with asserts on status, headers, cookies and [XPath on HTML, with counts and negation](https://hurl.dev/docs/asserting-response.html) | Apache-2.0 | 19k stars, 8.1.0 on 2026-10-28, pushed today | **Idea yes, dependency no.** Rust, but needs native libcurl and libxml2, makes its own connections (ours must go through `Dialer`), and its format is not JSON |
| [Chrome Recorder / puppeteer replay](https://github.com/puppeteer/replay) JSON flows ([schema](https://github.com/puppeteer/replay/blob/main/src/Schema.ts)) | A JSON list of browser steps; an assertion is "wait for element" with a count and an operator (at least, exactly, at most), attributes and several alternative selectors | Apache-2.0 | 1.4k stars, pushed today | **Idea yes.** Needs Chrome and Node. It also has a "wait for JavaScript expression" step: a program inside the data, which D6 forbids |

Also read: OpenAI Codex [`apply-patch`](https://github.com/openai/codex/tree/main/codex-rs/apply-patch) (Rust, Apache-2.0, its own patch format, matching ladder), [Playwright aria snapshots](https://playwright.dev/docs/aria-snapshots) (partial, order-sensitive matching with whitespace normalised), [Maestro](https://github.com/mobile-dev-inc/Maestro) (YAML flows, needs a device or browser), [Infection](https://github.com/infection/infection) (PHP mutation testing; needs PHPUnit tests we don't have).

## 3. State of the art, and how far we follow it

**Patch format.** [Diff-XYZ](https://arxiv.org/abs/2510.12487) compared formats on 1,000 real commits: search-replace was best for the larger models on most tasks, unified diff with relaxed headers close behind, and no format helped small models. Aider found that models are unreliable with line numbers, that permissive application matters (switching it off gave 9 times more edit errors on its benchmark), and that [code wrapped in JSON scores worse than code in plain text](https://aider.chat/2024/08/14/code-in-json.html), also with strict schemas (2024 models). Anthropic's own [edit tool](https://platform.claude.com/docs/en/agents-and-tools/tool-use/text-editor-tool) uses the same idea and tells implementers to refuse a replacement that matches several places. Follow fully: it is a day of work.

**Repair.** Agents feed the exact failure back and cap the rounds ([SWE-agent](https://arxiv.org/abs/2405.15793) discards an edit that fails the linter and shows the error with the lines around it). Agentless samples up to 40 patches and votes; too expensive for us. Follow the first, skip the second.

**Is the check good?** The standard is fail-to-pass: [SWT-bench](https://arxiv.org/abs/2406.12952) accepts a test set if at least one test fails before and passes after, and none fails after. Keeping only fixes that pass such self-written tests raised SWE-agent's precision to 47.8% ("Code repair and test generation"): useful, and still wrong more than half the time. [PatchDiff](https://arxiv.org/abs/2503.15223) found 29.6% of test-passing patches behave differently from the human fix. Meta adds "passes repeatedly" as a flakiness filter ([TestGen-LLM](https://arxiv.org/abs/2402.09171)) and uses mutants to prove a test catches something ([ACH](https://arxiv.org/abs/2501.12862); 25% of its AI-written mutants were trivially equivalent). Follow: fail-to-pass per expectation, repeat runs, and a mechanical mutant (take out one edit block) instead of AI-written mutants. The four-way comparison in 05 stays the second line.

## 4. Our version, step by step

1. **One reply, three parts, in this order:** the sentence, the check (JSON), then the edits as delimited plain text. Each edit names a file and gives a SEARCH text and a REPLACE text; a new file is given whole. The check comes first so the code is written to meet it.
2. **Check the check before spending more:** validate it against the schema, then run it on a fresh fork of the base. If no expectation fails there, reject it now.
3. **Apply on the host** (pure function in `wishes`): read each file through `Workspace`, work on copies in memory, write only if every block applied. Path rule: relative, inside the app folder, no `..`, allowed extensions only, limits on files and lines. Matching ladder, as in Codex's [`seek_sequence`](https://github.com/openai/codex/blob/main/codex-rs/apply-patch/src/seek_sequence.rs): exact, then ignoring trailing spaces, then ignoring indentation. In every pass the text must match **exactly one** place. No similarity matching (Aider has its own switched off) and no trying other files.
4. **Fast fail:** `php -l` on each changed file inside the VM. It is a hint for the repair loop; the check is the judge.
5. **Store** our own unified diff (base against result, made with [`similar`](https://crates.io/crates/similar), Apache-2.0), the base release and the hashes of the result files. For updates, [`diffy`](https://crates.io/crates/diffy) (MIT or Apache-2.0) offers a three-way merge: old base, patched file, new base. A clean merge is the carry-over; a conflict goes to the AI.
6. **Run the check** on the version, from outside: requests through `Dialer` with a cookie jar, pages parsed with [`scraper`](https://crates.io/crates/scraper) (ISC). Every run gets a fresh fork and a fresh test database. Run base and version twice each; different results mean a flaky check, which is rejected.
7. **Judge per expectation:** *discriminating* (fails on base, passes on version) or *guard* (passes on both). Accept with at least one discriminating expectation and none failing on the version.
8. **Strength score:** for each edit block, build the version without it and run the check. Blocks the check does not notice are listed for the user and the owner ("not tested: ..."). It is a number, not a gate, because a styling-only block is a legitimate survivor.
9. **Repair, at most three rounds:** send back the failed block with the real lines near it, the lint message, or the failed expectation with what was found (cut to a fixed length, marked as data). Only the edits may change. The check changes only if it failed in step 2.

**Check format v1** (W0-3): `version`, then a list of scenes, each with `as` (a test user) and `steps`. Steps: `open`, `submit` (find a form on the current page by selector, fill named fields, keep its hidden fields so CSRF tokens work), `expect_status`, `expect_text`, `expect_count` (with at least / exactly / at most), `expect_order`, `expect_absent`, `expect_record` (answered by the data service's own log, not the page). Text is compared with whitespace normalised. No regular expressions, no scripts, fixed limits on size and steps.

## 5. Changes to the spec

- **04 step 3 and "AI client":** "the answer must match a schema" applies to the check and the sentence. Edits are plain-text blocks with a strict parser. A reply that fails either counts as a failure.
- **04 step 4:** edits are applied by our code on the host, exactly-one-match, all or nothing; `versions.patch` holds our own diff plus base release and file hashes. No `git apply` of AI text.
- **04 "A check is accepted only if":** replace with steps 2, 6 and 7 above. "Real expectation" becomes "discriminating expectation". Add the score of step 8 to what the user sees before "yes".
- **04 step 5:** the check is frozen after step 2; repair changes only the edits. This matches 05 ("the AI may not change the check").
- **04 step 1 and KNOWN.md:** checks see server-built HTML only. A wish that needs browser-side script is "not supported" for now.
- **04 step 7 (review finding 3):** agreed, take the clean point after the check passes and fork the trial from it. If anything is rebuilt, the result hashes must be equal or the check runs again.
- **04 "Done when", add:** a SEARCH that matches two places is refused; a half-applied patch leaves no file changed; a check with two different results is refused; an unnoticed edit block is reported.
- **ARCHITECTURE:** allow `scraper` in `crates/checks`, and `similar`/`diffy` in `crates/wishes` and `crates/updates`.
- **W1-15 (review findings 10 and 7):** the block applier and the check runner are small and pure, so the throwaway script can use them. Add a pilot there: ten wishes, count blocks that fail to apply, per model.

## 6. Traps others ran into

- Line numbers in diffs and code inside JSON both raise error rates (Aider). Fuzzy matching puts edits in the wrong place.
- Aider keeps the blocks that applied when one fails. We must not: half a patch is a broken version.
- Models sometimes write "rest of the code here" instead of code ([Aider](https://aider.chat/docs/unified-diffs.html)). Whole files only for new files limits the damage.
- Fail-to-pass is easy to satisfy: any expectation on an element the wish itself adds fails on the base. A patch that prints the expected name passes. Nothing automatic closes this; the user's reading and the four-way comparison do part of it. Say so in KNOWN.md.
- Checks that submit forms change data, so before and after must start from the same database copy.
- What a hostile page prints goes back into the repair prompt. Cap it and never treat it as instructions.
