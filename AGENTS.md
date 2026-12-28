## Architecture canon

- Read [ARCHITECTURE.md](ARCHITECTURE.md) before changing architecture or runtime
  input. It is the entrypoint for C01–C10, owning documents and proof boundaries.
- Identify the actual checkout/version, affected invariant, current owner and
  first failed transition before editing. Use the existing reducer, decision
  and output contracts; do not add a parallel owner or client-specific bypass.
- Distinguish required architecture from implemented source, installed runtime
  and physical-client acceptance. A plan, graph or passing source test does
  not establish the latter two.
- Changes to the canon or its guards require a new explicit decision under
  docs/architecture/decisions/. Do not weaken a rule or test to obtain PASS.
- CLAUDE.md, GEMINI.md and .github/copilot-instructions.md point here and to the
  same canon. Keep one contract rather than model-specific architectural rules.

## Frozen field integration — 2026-10-28

- Preserve accepted field behavior while changing autocorrection: ordinary
  typing and held Shift, focus, observation and word ownership, composition and
  hint rendering, Tab, Space, Backspace, Double Shift, layout/decoder state and
  text delivery. A better correction candidate does not authorize changing
  any of these mechanisms, desktop settings, launch environment or services.
- Before editing, declare `correction-only` or an explicitly authorized field
  integration task, its desktop/client, baseline, allowed files and protected
  mechanisms in the owning preflight. A shared input/state/observation helper
  change is a shared integration change even when its new caller is KDE/Chrome.
  A file relocation or diagnostic label does not make it correction-only.
- Keep correction decisions, ownership, verifier and the existing executor
  common. Use the existing desktop dispatch and client adapters. Do not copy
  delivery routes or add a fallback/owner to obtain isolation.
- If the fix needs a protected mechanism outside the authorized scope, stop
  the implementation/install step, identify the first failed transition and
  disclose the exact expansion for a separate decision. Existing authorization
  for that exact integration task remains valid; do not ask for it again.
- Apply all three reminders: this entry rule, the
  [field integration contract](docs/architecture/field-integration-isolation-2026-10-28.md)
  under C02–C08/C10 in [ARCHITECTURE.md](ARCHITECTURE.md), and the before-edit /
  before-install checklist in [DEVELOPMENT.md](DEVELOPMENT.md). Check the actual
  diff against the declared scope, including shared files and runtime config.
  A source PASS does not establish unchanged field behavior or native acceptance.

- Enforce the declared source boundary with
  `python3 scripts/check-field-integration-scope.py`. Before each new integration
  task, set the immutable baseline, components and exact shared seams in
  `docs/development/active-field-integration-scope.json` and its new owning ADR.
  `dev-check.py` seals this check into its existing snapshot; the remote worker
  verifies that receipt against the frozen files, never synthetic remote HEAD.
  Use `scripts/check-lay-component.sh <component>` for a small canonical source
  check; it does not replace full gates or physical client acceptance.

## Desktop integration consistency — 2026-10-21

- Resolve the desktop through the existing `active_layout_backend` mechanism.
  Keep KDE-specific integration in KDE modules and GNOME-specific integration
  in GNOME modules behind an explicit common dispatch boundary. Do not add a
  second detector or silently fall back to another desktop's integration.
- Share correction decisions, word/context ownership, edit verification and
  typed execution contracts. A desktop module supplies platform observations
  and operations; it does not create its own mutation authority or delivery path.
- Keep callers, errors, tests and owning documents consistent with the module
  boundary. Avoid a single desktop god-component: use small files by responsibility.
- Verify mechanical relocation separately from behavior changes. Preserve
  existing delivery routes during relocation and record unchanged or untested
  scope explicitly. An ordinary held Shift must remain ordinary uppercase input;
  it is a separate acceptance control from the daemon-owned Double Shift gesture.

## Accepted development simplification — 2026-09-07

- The user subsequently prioritized TD-124 maintenance tooling before further
  release work. Follow DEVELOPMENT.md: scripts/dev-check.py is the remote-only
  development entrypoint. Its explicit focused PASS is not release acceptance;
  canonical full gates remain unchanged. No new runtime migration is implied.
- Keep release 1.0.66 scoped to TD-120/TD-121 and verified delivery. Wave
  quality is TD-123 / 1.0.67. Broad ownership migrations, research/runtime
  separation and removal of hot-upgrade compatibility are separate decisions,
  not new prerequisites silently added to 1.0.66.
- Start from the actual failing entrypoint and visible effect, then make the
  smallest justified change, rerun that scenario and its affected contracts,
  obtain independent review, and execute the mandatory release gates. A helper
  or atomic-path PASS cannot establish legacy-client or physical-input PASS.
- Resolve an installed Cargo binary from its `compiler-artifact.executable`
  record, never a fixed target directory. Match its bytes to the running process;
  source tests from another target cache do not identify the release artifact.
- Reproduce concurrent failures with controlled event order and bounded waits
  using existing production reducers/adapters. Distinguish key-before-ready
  from key-after-ready. Do not substitute sleeps, retries-until-green, or a
  second simulated implementation for a causal proof; retain real IBus smoke.
- Targeted verification must establish the exact expected test identities,
  nonzero selection, actual entrypoint and asserted effects. Use the existing
  test manifest/discovery machinery. Prove a new regression detects the old
  failure or a narrowly controlled violation; record which kind was tested.
- Use existing guarded explicit --lib/--bin or test-lane routes for the inner
  loop. check-lay-changed.sh currently runs all correctness/package lanes for
  Rust changes; do not call it a component-only check. Keep full final gates,
  and use broader checks whenever the affected dependency closure is unknown.
- Reuse proof only when relevant source, dependencies, configuration, toolchain
  and environment identities still match. Do not rebuild accepted artifacts
  during installation or rerun unchanged evidence just to generate a receipt.
- Give one implementation owner a connected runtime change and one owner the
  remote heavy-execution lease. Other agents may independently review or work
  on disjoint files. Retain the two-pass review/repair limit; unresolved issues
  require explicit replanning, never weakened assertions or an unreported pass.
- Before adding an owner, generation, timer, cache, queue or fallback, identify
  the demonstrated failure, why existing mechanisms cannot suffice, and the
  replacement/removal boundary. File/line counts are warning signals, not
  arbitrary quotas. Reuse ContextAdmissionReducer rather than add another
  authority controller; preserve distinct GTK, terminal and atomic transports.
- Extend existing opt-in bounded diagnostics with causal refusal reasons and
  event/owner identities where needed. Avoid user text in new metadata traces;
  diagnostics must not grant authority, add polling/RPCs, or change deadlines.
- Keep one current owning task with exact log/receipt links; preserve historical
  evidence as historical. Measure reproduction time, focused-check time and
  repair rounds separately; do not claim speedup from test count or estimates.
- All builds, tests, training and architecture refreshes run only on the remote
  host under the existing resource/Cargo guards: dedicated-20cpu, build jobs 20,
  Rust test threads 1, CPU 2000%, MemoryHigh 24G, MemoryMax 28G, swap 1G,
  TasksMax 512, target <=12 GiB. Reading/editing sources locally is allowed.
- Never use the nanda-structural-gate skill or any of its bundled commands.
  Consequence analysis is ordinary owning-document text. Do not restart global
  IBus, change engine names or migrate user input sources without explicit
  separate user approval; accepting simplification is not that approval.

## Direct Lay workflow — 2026-10-23

- The user removed Harness2 from Lay. Work directly in the current session;
  do not invoke `harness2-codex`, its doctor, or the Harness2 lay2 handoff.
  Earlier use requirements in handoffs, task history or recalled memory are
  superseded by this explicit instruction.
- Keep existing architecture, source-review, resource, release and physical
  client-verification requirements. Source evidence is not live acceptance.
  Historical Harness2 reports remain evidence only, never a required next step.

## Lay task ownership — 2026-12-20

Follow [task roles and context](DEVELOPMENT.md#task-roles-and-context) for
every TD. Astra 6.3 Max owns decisions, risky input work and acceptance.
Use Sol 6.2 Max for bounded implementation and a separate Astra 6.3 Max
for review. Start both without inherited chat history. Pass the TD, exact
scope, contract and proof paths. No model trials or duplicate implementations.
Track the main, implementation and review counters locally, including cache.
Keep results compact and apply lessons to the next TD. Preserve mandatory
verification, scope boundaries and the single remote execution lease.

Use the [compact assignment workflow](DEVELOPMENT.md#compact-assignments)
for each bounded task. Start with `lay-work.py card TD-N`. Hand one implementer
the whole scoped change through focused checks and fixes. Send outstanding
review items back to that implementer. Keep the independent reviewer separate.
Before simultaneous work compare declared writes, reads, TD dependencies and
exclusive resources with `lay-work.py parallel`. Validate the actual diff too.
Batch commands and wait on the original job. Use `lay-work.py run` only for an
eligible development check. Record a private `report` at handoff and release.
No agent quota or cost target can replace a required check.

## Automated checks and compact evidence

- Start a resumed task with `python3 -B scripts/lay-work.py resume`, then
  `task TD-N` on the same script. Resolve drift against Git before reusing a
  map. Use `task TD-N --index` for older entries and follow mandatory reads.
  At a pause save `resume` output outside the checkout for `resume --compare`.
  In a handoff keep the baseline, changes, last result, proof and next action
  within its first fourteen lines. See [the workflow](DEVELOPMENT.md#compact-first-look).
- Use `python3 -B scripts/lay-work.py review BASE` for the first diff and
  `--patch` for authored changes. Check the full path list for admission and
  review generated files separately. Never scope execution to a display filter.
- On the same Mini use one isolated worker root and target per task series.
  Inspect `reuse_reason` before repeating a lane. For private X11 XRDP use
  the [reproducible browser fixture](docs/development/native-diagnostics-workflow.md#private-xrdp-replay).

- At the start of a field TD, look up the symptom in the
  [field recipes](docs/development/native-field-recipes.md) before launching a
  fixture. Compare the first failed step with the existing proof and its control.
  Reuse the matching helper and actor. When a finding transfers to another TD,
  refine one row with its distinguishing check, limits, source and counterexample.
  Add a searchable row for each new diagnostic distinction. Preserve observed
  failures, mark hypotheses and keep planned controls separate from results.
  Whenever a recipe helps, say so in the user's terminal. Name the technique,
  the field where it applied and the repeated work or mistake it prevented.
  Report measured savings only when a comparable baseline exists.
- Before another native-input hypothesis or rerun, use the saved-receipt
  workflow in [native diagnostics](docs/development/native-diagnostics-workflow.md):
  `python3 scripts/lay-diagnose.py report <receipt> --output <new-directory>`.
  Record one distinguishing hypothesis in the existing owning task, with exact
  source/runtime/launcher/config identities and the first failed or UNKNOWN
  transition. Read analyzer warnings before interpreting counts. An intact
  trace-file anchor alone is not a causal proof. After two attempts with no
  new distinguishing evidence, change observation method or involve the user;
  do not retry unchanged inputs for green. Preserve failed variants and state
  the new evidence required before revisiting one. Use existing actors and
  capture tools; do not recreate them in another temporary script.

- Use [agent-desktop for supplemental field observations](docs/development/native-diagnostics-workflow.md#supplemental-field-observations-with-agent-desktop)
  in isolated native test sessions. Send input through the existing driver,
  verify active window and field focus independently, and compare the raw
  field value. Select the existing native or DOM observer for selection,
  caret, IME appearance and unsupported clients. Keep the existing acceptance
  requirements and timing endpoints in every receipt.

- For focused diagnosis, use [the tested tools and their scope](docs/development/native-diagnostics-workflow.md#tools-for-focus-and-regression-diagnosis).
  Use kdotool for owned Plasma 6 windows, Hypothesis for private sequence
  generation and Perfetto for saved traces. Use cargo-mutants and Serena for
  targeted test-quality or Rust navigation questions.

- Browser input changes must use the [standard ten-field Firefox/Chrome
  protocol](tests/manual/browser_ime_standard.md). Test each affected browser
  in normal, private and fullscreen windows, with an active word and after
  Space: 60 cells per browser. In each cell observe both ordinary directions
  and five rapid complete Double Shift gestures (ten Shift taps), retain each
  intermediate target and probe the next letter. Record gesture cadence and
  response latency with sample coverage, median, p95 and maximum; missing
  targets and FAIL/BLOCKED must not disappear from the denominator.
- Use one shared fixture/observer for both browsers. Source/DOM checks do not
  certify native input, installed bytes, GNOME icon or IBus mode. This focused
  standard supplements, and never reduces, the existing eight-gesture C10
  acceptance. Reuse unchanged accepted evidence for publication-only work;
  a test requirement does not authorize installation, restart, shared-learning
  cleanup or input into existing user fields.
- The baseline greeting is insufficient functional coverage. Use the shared
  case selector for short/long/mixed-case/English-first words and preserved
  preceding text; run the fixed Space, clean-text, correction/undo, moved-word
  boundary, Tab, caret, selection and focus-return plans in every supported
  field. Keep the baseline 60-cell window/word matrix; choose additional word
  and burst cases by the affected mechanism rather than multiplying every
  profile by every control. Functional plans have their own fixed actions.
  Record their exact selection and untested scope. Unknown caret, missing
  trusted trigger or unavailable completion is BLOCKED, never an assumed PASS.
  Report Space/Tab timing and coverage separately from Double Shift timing.

- Use one compact command per scope. For development, run
  `python3 scripts/dev-check.py check` (compact by default). For the combined
  changed and full source gates on the isolated release worker, run
  `scripts/check-lay-changed.sh --release "$PREVIOUS_STABLE_SHA"` once. It includes the full audit,
  lints and performance lane. Do not separately repeat those stages. Preserve
  independent CI, native acceptance, release artifacts and updater verification.
- Use the established runner and wait on the original invocation. Batch
  independent reads. Do not query healthy jobs separately or reconstruct
  scripts at each release. Diagnose a timeout, failure or status request
  from the saved evidence for that invocation.
- On success, read only the verdict, executed/reused counts and report path.
  Keep full logs and per-test output on disk. On failure, first read the failed
  test identities and bounded error excerpt; open only the relevant log section
  if that packet does not explain the failure.
- Reuse successful evidence while its source, dependency, configuration and
  toolchain identities still match. Rerun after a relevant change, a failure or
  an unresolved concern; do not repeat unchanged checks just to watch progress
  or regenerate a receipt. Never reinterpret BLOCKED/NOT_TESTED as PASS.
- For TD-201/202, use the normal development and combined release commands.
  Leave selection to the worker after Cargo discovery. Only matching unit
  targets from a completed clean Rust lane can be reused. Report fresh and
  reused counts separately. Use `--fresh` on dev-check or set
  `LAY_FORCE_FRESH=1` for the release check when reproducing a failure or
  investigating a suspected regression. Keep explicit focused checks fresh.
- Report one concise test result at completion. Intermediate updates should
  describe a new finding or blocker, not repeat that tests are still running.

## Lay progress table

- Show the Firefox, Chrome and total table on a new browser result or explicit
  status request. Retain the verified denominator, PASS, FAIL, BLOCKED and
  NOT_TESTED. Label diagnostics separately. Do not insert unchanged browser
  tables into unrelated work or infer application results from source tests.

## TD-121 core experiment log

- Before changing TD-121 word ownership, replay, release admission or privacy,
  read [the experiment log](docs/development/td121-core-experiments.md).
- Record a hypothesis, exact baseline and first failed transition before editing.
  Preserve failed source/native receipts; do not repeat a rejected mechanism
  without new causal evidence addressing its recorded rejection.
- Preserve verified preceding fixes. Run the previously failed controls and full
  affected development scope before code review or native build. A narrow PASS
  or review score does not override a broader FAIL.
- Update the log at each verdict/transfer. It indexes evidence owned by the
  architecture document and does not introduce a second runtime plan or owner.

## graphify

This project has a knowledge graph at graphify-out/ with god nodes, community structure, and cross-file relationships.

When the user types `/graphify`, use the installed graphify skill or instructions before doing anything else.

Rules:
- For codebase questions, first run `graphify query "<question>"` when graphify-out/graph.json exists. Use `graphify path "<A>" "<B>"` for relationships and `graphify explain "<concept>"` for focused concepts. These return a scoped subgraph, usually much smaller than GRAPH_REPORT.md or raw grep output.
- Dirty graphify-out/ files are expected after hooks or incremental updates; dirty graph files are not a reason to skip graphify. Only skip graphify if the task is about stale or incorrect graph output, or the user explicitly says not to use it.
- If graphify-out/wiki/index.md exists, use it for broad navigation instead of raw source browsing.
- Read graphify-out/GRAPH_REPORT.md only for broad architecture review or when query/path/explain do not surface enough context.
- After modifying code or architecture documentation, run `scripts/update-architecture-graph.sh`. It performs the AST-only Graphify update, refreshes the source binding, publishes a receipt only for a `PASS` verdict, and runs the mandatory architecture check. A bare `graphify update .` is not a completed refresh.

## Cargo disk budget

- Run project Cargo commands through `scripts/cargo-guard.sh`; do not invoke a broad unscoped `cargo test` from this repository.
- Prefer `scripts/check-lay-changed.sh` or an explicit `--lib`/`--bin` route. Use `scripts/check-lay-full.sh` only for a release gate.
- The default `target/` budget is 12 GiB. The guard monitors a running Cargo process group and stops it when the budget is crossed.
- `target/` is disposable build cache. Installed release binaries live in `~/.local/lib/lay/bin` and are linked from `~/.local/bin`.
- Check current usage with `scripts/cargo-guard.sh --status` before and after an unusually broad build.

## Accepted-version publication

- Each public release requires **at least 6 independently verified fixes**.
  Aim for 10 when planning. Larger batches are welcome. Count distinct broken
  behaviours resolved since the previous stable tag. One root cause counts
  once, including all its clients, tests, follow-ups and commits. Exclude
  documentation, version changes, unverified work and refactors without a
  demonstrated fix. Keep smaller batches untagged. See DEVELOPMENT.md for
  the checklist.
- Check KDE on the affected desktop before publishing changes to its input
  routes, shared input paths, session startup or client integration. A batch
  with no such impact can omit the KDE run with a recorded scope rationale.
  Keep the mandatory build, regression and updater checks in either case.

- User requirement, 2026-10-24: before publishing a new functional version,
  actually build the complete installed binary set through
  `scripts/build-release-binaries.sh` with its locked dependencies and feature
  profile, and retain the successful build receipt. Passing source tests or
  compilation of only test targets is insufficient. Verify CI, security and
  stable updater discovery as part of release completion. This does not
  authorize replacing the user's running installation during publication.

- Before finishing every release or updater/menu change, verify the actual
  installed menu updater entrypoint, its resolved source and the latest stable
  public release. An unchanged developer upstream is not proof of no updates;
  a network/API failure must be an error. Record source, installed and loaded
  runtime evidence separately. Both GNOME and KDE expose the same Auto-update
  switch with an off option; enabling it never authorizes global IBus restart
  or input-route changes. See
  `docs/architecture/stable-auto-update-2026-10-19.md`.

- When the user confirms that an exact running version works or says it is OK,
  treat verification of that version as finished.
- If the user then says to push or publish that version, perform only the
  requested commit, push, tag, and release operations. Do not run tests,
  checks, builds, installations, service restarts, browser automation,
  synthetic input, or physical client matrices unless the user separately and
  explicitly requests them.
- A version-number, lockfile, release-note, metadata, or generated-graph-only
  change does not reopen functional verification. Reuse the already accepted
  evidence and do not repeat it.
- Never interpret a publication request as authorization to alter the accepted
  runtime or to prove the accepted behavior again.

## Turn each Lay bug report into a check of the whole failure class

- Before proposing a fix, map the report to the active field, entered text
  and unaccepted suggestion. For issues outside input, use the owning
  subsystem's checks. Name the first observable mismatch, matching test IDs
  and whether coverage is complete, partial, missing or still unknown.
- Ask whether the existing assertions would actually catch this failure.
  Once the expected behaviour is clear, [expand the shared class](tests/manual/window_checklist.md#как-расширять-класс-проверок)
  across applicable fields and clients. Keep the original reproduction,
  a different example of the same failure and a nearby case that must still
  work. Add a new class only for a distinct expectation. Avoid duplicate
  cases per word or app. Verify that the regression detects the fault and
  passes after repair. Record missing evidence explicitly.

## Route-sensitive verification — 2026-12-13

- On the dedicated Mini, use the 20-CPU profile and 20 Cargo jobs. Parallelize
  independent work within the resource guard. Preserve serial input, timing
  and stateful tests. Do not equate available CPUs with measured utilization.
- After each release, remove superseded disposable build caches and temporary
  fixtures owned by this work. Check active jobs, canonical paths and ownership
  first. Keep current incremental caches, evidence, models, installed files,
  pending candidates, worktrees and user data. Measure space reclaimed.

- Trace the changed call tree before selecting checks. Keep GNOME and KDE
  adapters independent. A local change must not call or reconfigure the other
  desktop. Test affected clients on their owning desktop. Check both desktops
  if a shared input seam or dispatch can change either route.
- For any change that can affect input, check **which field owns the word,
  what the user typed, and which suffix is still only a suggestion**.
  Start on the isolated worker with `scripts/check-lay-component.sh active-word`.
  Then verify the affected clients. Record the focused field, current
  composition or committed text, caret and selection, and a fresh visible
  suffix before the gesture. Check that changing the field or caret invalidates
  stale observations, including an A → B → A focus return. Missing evidence
  is BLOCKED. A source or DOM pass cannot certify a visible IME suggestion.
- For each affected window and field start with **Double Shift**, then **Tab**.
  Use the [per-window checklist](tests/manual/window_checklist.md) and generate
  blank rows with `tests/manual/window_checklist.py` for the
  actual desktop, client, field, terminal and shell. Include the empty field,
  active and finished words, an unaccepted visible hint on the first and
  second word (DS15/DS16), exact spelling and layout undo/reapplication,
  Tab on the first and second word, the next key and both post-Tab directions.
  Keep the native and browser standards and C10 checks. A worksheet is a plan.
  Track missing evidence separately and never extrapolate from one client.
- Run the extra Double Shift client checks only when the diff can affect
  input routes. Record the dependency reason when omitting them. An unrelated
  tray or packaging change does not trigger a repeat of the field matrix.
  Keep the mandatory build, source, release and affected-client checks.
- For an affected route, verify each actual text and layout transition.
  Alternate RU and EN repeatedly, including after Tab. After a confirmed
  automatic replacement, alternate the exact original spelling and correction
  with successive gestures. Preserve surrounding text, caret and separators.
  Use an actual typo as well as a wrong-layout word. A layout-only switch or
  a matching final string cannot prove the intermediate steps. Keep the
  existing physical owner, ordinary Shift and rapid gesture controls.

## Protected Double Shift route

- Physical Double Shift has exactly one detector: the `lay-daemon` trigger FSM.
  It invokes `ManualToggleV3`; that reply selects one typed execution route and
  never authorizes a second detector or mutation.
- Legacy IBus `ProcessKeyEvent` is observe-only for Shift press/release events.
  Never add local pair recognition or call a manual-toggle/text-edit method from
  that route. Two detectors produce the forbidden `x -> y -> x` reversal.
- `ProcessKeyEventAtomicV1` is an exclusive route and may retain its own atomic
  gesture detector because legacy processing is disabled there.
- The code boundary is `observe_daemon_owned_legacy_shift`, which intentionally
  has no `EngineOutput` argument. Keep Double Shift mutation capability only in
  `process_atomic_shift_gesture` and the daemon-owned `ManualToggleV3` route.
- Ordinary Double Shift is an exact physical-key projection only: for example,
  `а <-> f` and `привет <-> ghbdtn`. It must not call lexical correction,
  ranking, morphology, learning, or any model.
- After IME autocomplete acceptance, the accepted token is an
  `ImeCommittedTail`. `ManualToggleV3` must return the typed exact-tail
  disposition. The daemon then reads one exact `VisibleTailV2` snapshot from
  the IME; it must never reconstruct that suffix from `DaemonWordBuffer`.
- Every complete `press -> release -> press -> release` pair toggles once and
  rearms immediately. Do not add a burst latch, quiet-window rearm, pair
  debounce, or multi-tap delay. Four Shift taps are exactly two toggles.
- Legacy sequential `DeleteSurroundingText` plus `CommitText` is not the GTK
  committed-tail route: two sealed attempts proved that
  `RequireSurroundingText` does not produce a deterministic callback there.
- Exact SurroundingText committed-tail replay requires an active physical-input
  grab, two validations of the same source/focus/epoch/tail lease, one
  no-fallback GNOME `ActivateLayout`, exact shell and IBus readback, checked
  autocorrect suppression, and one bounded uinput delete-plus-replay. No
  polling, retry, second mutation, or generic layout reconciliation is admitted.
- An `ImeCommittedTail` with terminal purpose, no SurroundingText, and proven
  terminal erase geometry must execute inside `ManualToggleV3` as exactly one
  `terminal_erase_commit` output frame followed by one IME-owned layout sync.
  It must never delegate to daemon physical input, emit physical Backspace, or
  replay replacement characters through ordinary IME key processing. Preserve
  exact round trips such as `rjvvbn <-> коммит`, including a trailing boundary.
- Do not arm committed-tail suppression merely when `ManualToggleV3` delegates
  to the SurroundingText route. Arm it only after exact capture, both lease
  checks, and target-layout handoff succeed, immediately before the first
  Backspace. The terminal single-commit route does not use this suppression.
- The GNOME extension activates the target Lay input source exactly once.
  GNOME's input-source manager owns the resulting IBus transition; do not run a
  second `ibus engine` command from `activateLayoutId` or its
  `current-source-changed` callback.
- Printable IME input invalidates old candidate authority immediately but keeps
  the current preedit surface visible until the matching background result can
  replace or hide it once. Do not restore per-key `clear -> update -> show`
  blinking, and never let Tab accept the retained stale surface.
- Before any Double Shift release or installation, run
  `scripts/check-lay-changed.sh`; the explicit
  `physical_double_shift_owner_` tests must pass, followed by a single-owner
  client-visible smoke and one real-keyboard confirmation.

## Accepted Space auto-flip route

- Read the [accepted Space auto-flip contract](docs/architecture/accepted-space-autoflip-2026-09-28.md)
  before changing short-word correction, IME layout sync or their tests. The
  accepted source is `ad6f73a7cdfa41a502c85244c6344f5969aea4ad`; the
  accepted installed IME SHA-256 is recorded there. Check the actual checkout
  and installed bytes before claiming parity.
- After each authorized RU/EN word correction on Space, preserve the corrected
  word, one space, GNOME source, actual IBus engine, `InputMode` and decoding of
  the next letter. Complete a stale IBus transition within the same GNOME/IBus
  operation. Do not add a second text editor or a second layout initiator.
- Existing source tests cover the lexical alternation, IME next-mode handoff
  and conditional IBus completion. Reuse the accepted 360/360 physical receipt
  only for its exact installed SHA and listed local fields; a changed runtime
  needs new evidence before claiming those fields pass.
- The architecture guard requires a new decision for edits to this route,
  contract, test fixture or test manifest. A decision records what was tested,
  what remains untested and whether runtime authority changed. It does not
  itself establish physical-client success.

## Architecture evidence discipline

- After every architecture experiment, update the owning architecture document in the same change. Do not leave the result only in terminal output or a receipt.
- Record separately: what was tested, measured facts, what was not tested, verdict scope, exact receipt path, and whether runtime authority changed.
- Compression/format parity is not a quality proof. Quality claims require aggregate and per-error-class percentages from the fixed heldout proof.
- Keep estimates, hypotheses, measured facts, and promotion gates visibly distinct.
- Never dismiss or rhetorically rank L1 proof dimensions against each other. Per-class restoration, clean preservation, lattice coverage, false certainty, package/RSS budgets, and latency form one conjunctive contract; all must be reported and all required gates must pass.
- The accepted L1 working gate is strict `unique top-1 > 95%` for every damage class. Aggregate top-1 cannot hide a failing class.

## Consequence analysis before code changes

- Before every code change, perform a consequence check scaled to its risk. For any runtime hot-path, authority-bearing, stateful, cached, concurrent, model/package, or architectural change, stop and write the analysis before editing production code.
- The written analysis must cover at least: candidate/lattice retention, ranking and false authority, latency deadlines and tail behavior, CPU/RSS/allocation effects, cache identity and invalidation, package/delta reloads, learning and feedback semantics, concurrency and stale-result races, failure/rollback behavior, compatibility with IME and daemon consumers, and long-term maintenance/removal cost.
- Analyze second-order effects, not only the reported example. State explicitly what can get worse, which existing invariant could be violated, how future packages or online updates change the conclusion, and whether the proposal creates another owner, route, cache, fallback, or source of truth.
- Compare the current baseline with at least two viable designs for a nontrivial change. Record why the selected design wins and why the rejected designs fail. A fast local result is not sufficient if it narrows the candidate field, weakens competition, changes authority, or increases future route count.
- Keep facts, hypotheses, estimates, and unverified assumptions separate. If a required consequence cannot yet be bounded, remain in analysis and gather evidence; do not start production implementation.
- Before code starts, record the chosen route, invariants, expected regressions, rollback boundary, proof denominators, and removal/replacement plan in the owning architecture document or implementation preflight. A preflight without an explicit consequence analysis is incomplete.
- Scale analysis to demonstrated risk and missing evidence, not a fixed token target. State the first unresolved mechanism and gather the smallest discriminating proof before another patch. Implementation speed is measured by accepted systemic results, not by how quickly the first patch is produced.

## Systemic wave-contour fixes

- Never repair a failing L1.1/L2/L3/L4 case by adding a literal word, phrase, suffix, test name, source ID, or case-specific branch to runtime code.
- Never work through a failing example list one item at a time. Group failures by their first shared mechanism, fix that mechanism once, and rerun the whole fixed proof set.
- A fixture may prove a general invariant, but fixture text must never become a runtime condition or a manually weighted exception.
- For restoration regressions, inspect the complete authority path first: `L1.1 Winner | Tied lattice | ABSTAIN -> L2 -> L3 -> L4 -> DecisionCore -> verifier`. Record the first layer where target retention, rank, or authority is lost.
- A grounded L1.1 candidate must remain in the bounded lattice. Higher layers may add candidates and apply calibrated positive or contradictory evidence, but generic uncertainty, an unrelated basin, or a second mutation-oriented veto must not erase it.
- A grounded L1.1 Winner may be downgraded only by explicit independently measured contradictory evidence. A generic L2/L3/L4 tie or abstention is not contradictory evidence.
- Do not weaken `SafetyGate`, edit-plan validation, or verifier authority to compensate for a candidate-generation, target-retention, ranking, or authority-transfer defect.
- Semantic tests must assert surfaces, verdicts, proofs, and safety effects. Do not make runtime ownership migrations fail only because an old producer `source_id` changed.
- If a change improves selected examples but the aggregate fixed proof or any required error class regresses, reject the change as a systemic failure.

## Universal IME hint presentation

- Terminal acceptance must include the installed ordinary launcher without
  test-only IME environment overrides. Record its entrypoint and actual client
  environment. A prepared `GLFW_IM_MODULE=ibus kitty` window does not certify
  the user's ordinary menu launch or an already running terminal process.

- Entered text must retain ordinary styling in every application and system.
  The unaccepted suggestion uses opaque black text on white, per the latest user preference. Whole-word
  selection, reverse video or underline is a presentation FAIL, even when
  correction, Tab and Double Shift pass.
- Keep visual acceptance separate from functional counts. Inspect the real
  typed-prefix and hint rendering; emitted IBus attributes are source evidence
  only. The owning document is
  `docs/architecture/ime-hint-presentation-2026-10-19.md`.

## Regular upstream pull-request review

- During active Lay work, inspect https://github.com/radislabus-star/lay-public/pulls
  at task start, before each push/release and at handoff. Recheck after a
  substantive milestone in a long session. Record the actual check time and
  unresolved PRs in the current handoff; continue the active bug fix.
- Use current GitHub API/CLI results for state; a cached page is not a fresh
  check. Report proposals separately from accepted or merged changes.
- This rule authorizes read-only triage, not automatic merging, closing,
  dependency upgrades or messages to contributors.
