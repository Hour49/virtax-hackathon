# Decisions and spec gaps

These choices settle gaps for format v1. They need review with the contract PR;
they do not edit the roadmap or grant runtime permissions on their own.

1. **One schema vocabulary.** Use JSON Schema 2020-12 and an HTTP operation
   catalog instead of OpenAPI, so the data documents and API share definitions.
   The normalized API envelopes are fixtures/internal adapter values, not RPC.
2. **Missing teacher write.** Spec 07 says a teacher sets assignments, while the
   sample operation list in 02 names only their GET. Add `POST /v1/assignments`.
   `/v1/me` includes scoped rosters and permitted message contacts so no broad
   people-directory endpoint is needed. V1 assignments/submissions are immutable;
   there is one hand-in per pupil and assignment. Edits need another contract.
3. **Parents and messages.** Spec 02 limits messages to sender/receiver; spec 07
   also lets parents see a child's messages. Allow a linked parent to read a
   pupil's sent/received messages, plus the parent's own received correspondence.
   Do not expose another parent's messages. Parents cannot send in v1. Current
   teacher-only privacy rules override all of these paths, including old APIs.
4. **Uniform refusal.** Any answered data-operation failure is 403 with only
   `{"error":"refused"}`. Trusted logs retain a typed cause. A transport failure
   is an unknown outcome, not a fake empty list. Lists are bounded and refused on
   overflow; pagination is deferred, not silently approximated by truncation.
5. **Trial writes.** Choose the proposal in spec 02: only the new wish family's
   extras may change. Stage them separately from accepted extras, promote on yes,
   delete on no/expiry. No inherited extra or real app write occurs in a trial.
   Spec 02 does not spell out staging; it is needed to make no fully reversible.
6. **Form and pass fields.** The router issues and remembers the form ID; a guest
   cannot mint one. The browser sends `_form_id`, the router forwards its header,
   and the data client adds a write step. Forms expire within the 24-hour repeat
   retention window. Add a request ID and issue time to the pass so expiry and
   page-request liveness can be checked separately. Call the version claim
   `app_version` to avoid confusing it with the document's format version.
7. **Names, never locked expectations, to the code writer.** The new spec 04
   overrides spec 05's older instruction to send the locked check during rebuilds
   and research 04's older combined check/code reply. Export only the typed name
   lists and record descriptions. Failure feedback carries numeric positions,
   the operation name, a fixed reason and a bounded actual page observation,
   with no assertion arguments or comparisons.
8. **Selectors and base vocabulary.** Use the name lists and a committed
   base vocabulary, not arbitrary name-map keys or CSS selectors. Preserve the
   four data-derived ID families. Check actors come from the invented school.
   Runtime selectors must resolve uniquely. The
   schema cannot prove that a heading's words do not encode an expected answer.
9. **Bounded text changes.** Fix the grammar, escapes, LF line endings, allowed
   paths/types and limits. Match full lines using the spec's three-level ladder;
   ambiguity at any level stops it. Apply against an isolated copy and publish
   all files together. Do not guess indentation or make a partial write visible.
   File creation is explicit `NEW`; file deletion and renaming are not supported.
10. **Journey ownership.** A seed journey may have several seed actors. A real
    person's journey can replay only that person in their own copies. It carries
    no assertions. The tester owns the clock, sessions and observations.
11. **Release rename scope.** Reviewed one-to-one names map an older contract to
    the new one. They preserve read/write kind and do not rewrite payloads or
    permissions. Runtime catalogs validate both ends. Retaining an API or adding
    a column does not prove that old code is safe. Artifact hashes and reviewer
    IDs in examples demonstrate fields, not actual artifacts or approvals.
12. **Seed time and deadlines.** Use UTC weeks beginning Monday and a fixed
    Wednesday clock. A hand-in exactly at the deadline is on time; a late one
    still missed it. Equal deadlines sort by numeric assignment ID. The specs
    list these hard cases but do not define those boundary semantics.
13. **Validation scope.** Use a small Python tool with a locked normal dependency,
    without changing the concurrent Rust workspace. Schema and semantic checks
    run offline after dependency setup. Runtime authorization, pass signatures,
    database locks, browser behavior, filesystem publish/mtime behavior and real
    virtax isolation still need their own implementations and tests. The full
    formats/fixtures deliverable is larger than the general 400-line PR guideline.

14. **Exact save values.** Extras numbers use only safe integers, without decimal
    points or exponents. This gives PHP and Rust one exact value representation
    for the repeat fingerprint; decimals can be stored as strings. The specs do
    not define numeric serialization.

15. **Agreed check review.** `names.records` describes a name, key pattern, meaning
    and example for each kind of wish record. `expect_record` uses the name and
    key parameters; a trusted binding supplies this wish's family. Checks contain
    no family IDs. `expect_field` reads field state. Both it and submit use text,
    `"on"`/`""` for checkboxes, and visible option text for choice lists and radio
    groups. Ambiguous targets have their own `ambiguous_target` reason, separate
    from `not_found`; decision 17 says when they are a bad check. Core owns `CheckFailed(Failure)` versus
    `NotUsable { why }` and the try number in the model question/cache key; this
    work documents that boundary without changing files owned by core.

16. **Agreed seed additions.** Class membership supports a `teachers` list:
    teacher 1 teaches both classes and pupil 5 writes to both teachers of 7b.
    The child with nothing this week already has a parent; tied deadlines are in
    one class; assignments have several sentences; a parent has existing messages;
    and the nonconsecutive misses and intervening hand-in belong to one teacher.
    These cases are pinned by tests. `/v1/me` exposes the same teacher lists and
    scoped message contacts, so the app can use the school without special cases.

17. **Checks tried on real wishes.** Writing checks for ten wishes showed where
    correct code would fail. So a link or label takes an optional `within` for
    things that repeat, a check does not say whether it expects rows or list
    items, and `expect_order` looks for its text in each item. An ambiguous
    target is a bad check only if the base has it too. Expectations behind a link
    that the base lacks count as failing there. Scenes of one run share a
    database, and a form may answer with a page of its own.

18. **Changes.** A backslash that escapes nothing is an ordinary character,
    because a PHP name can start with one and a refused reply costs a whole try.
    The diff is made again from the base release and the change, never stored.

19. **The main app in a pass.** `app_version` is `main` for the main app. No
    version gets that ID.

20. **Three rules from trying the check runner.** Labels of one submit that lead to
    the same control or radio group are the page's fault: the step fails with
    `ambiguous_target`. On the base that is still a bad check, as in decision 17, and
    the same label twice at one control always is. The code writer is told that the text
    of a declared link, heading, label or button is exactly its name. A link may also be
    found by a text that an earlier step of the same check typed, because a check that
    makes an assignment has to open it, and a title is data and no name. So the code
    writer is also told that a list of things that people make links each by exactly
    its title. The schema can't see which fields are lists, so only the runner refuses
    a text that was chosen and not typed.

21. **A step of a journey that goes wrong.** It no longer stops the scene. If a step
    can't be done, the world records that, opens the address where the step ended with
    the wish (A+), and goes on. If the scene stopped, a wish with a page of its own
    could never count as the same, because the worlds without it have no such page. The
    address comes from A if the wish took the step away, and from A2, B or B+ if neither
    can do it, for example when only the new app has that link. If no world can do the
    step, each records its page once more: that says nothing against the version, and
    the steps after it are still compared. An answer that the router does not show is
    recorded as that, and the scene goes on. If only the tested version has one, it
    failed. No answer in time ends the journey in that world, because nobody knows what
    the request saved. If only the tested version was silent, the first time is unsure,
    and the same step in a second round is failed.

## Remaining work for the consuming packages

- Access/router: authenticate passes, bind WhoIs and active requests, issue forms,
  enforce permissions, quotas, trial staging and all save transaction rules.
- Check runner: parse real HTML, implement the documented selection/submission
  semantics, export only names/observations and enforce the runtime acceptance
  tests. Record parameters are literal data, with no dynamic variable capture.
- Change adapter: enforce real path confinement, publish atomically and advance
  file times at PHP's precision. The in-memory reference is not that adapter.
- Updates: provide the new contract catalog, reviewed payload adapters where
  needed, trusted observations and exact compatibility evidence before switching.
- Integrator: add this validation command to CI when owning the shared CI files.
  This task intentionally changes only `contracts/`.
