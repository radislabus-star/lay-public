# Short maintenance loop

Development checks are not release acceptance. Build/test execution is remote
only. Nothing here installs binaries, restarts the desktop or accepts TD-121.

Start each bug report or incidental finding in the [Lay task register](tech_debt/README.md).
Keep one TD number across sessions and releases. Look up the failed behaviour
before adding an entry. Preserve the reported example, its test class, a second
example, a nearby control and the first observed mismatch. Record affected
clients and missing coverage. Link the investigation and verification results
to that row. Update it at every change of status, including deferral and
reopening. Use the handoff for the next action and the TD number.

Keep exactly one row for each TD. On closing a task, move its row to the
[closed register](tech_debt/closed.md). On reopening, move it back with its
original number and evidence. Use the [history guide](docs/history/README.md)
to find a previous run or archive a completed batch. Preserve its headings,
linked evidence, input identities, reproduction commands and full map blocks.

## Compact first look

Run these read-only commands in the owning checkout. The registry owns the
status. Maps and the latest handoff guide investigation, never acceptance.

```bash
python3 -B scripts/lay-work.py resume
python3 -B scripts/lay-work.py task TD-171
python3 -B scripts/lay-work.py task TD-171 --index
python3 -B scripts/lay-work.py review HEAD
python3 -B scripts/lay-work.py review c97d3665 bc9233e9 --patch
```

For field issues start with a symptom and a control from the
[field recipes](docs/development/native-field-recipes.md). For example,
`rg -in 'GTK4.*Backspace' docs/development/native-field-recipes.md` finds
the launch-mode control. Include the matched row or the missing observation in
the task's existing next step. Recheck the relevant build, recipient and launch
mode before applying the technique.

For subsequent handoffs on the same TD, send a compact reading list instead
of repeating the transcript, full logs or generated diff. Save the first
packet outside the checkout. Compare to that complete packet on the next pass.

```bash
python3 -B scripts/lay-work.py brief TD-300 > "$series/td300.json"
python3 -B scripts/lay-work.py brief TD-300 --compare "$series/td300.json"
# To include a completed check, add --run "$completed_dev_check" to either.
```

An unchanged packet omits repeated evidence. If the task or worktree moved,
read the changed files and first failed check in the referenced log. A brief
is a navigation aid. Keep the initial resume, task, full scope review and
verification requirements. Never dispatch a check on the strength of a brief.

The review lists added and deleted lines separately. Counts exclude binary
and untracked contents. The patch also displays new files. It folds only
five named graph products and the generated architecture receipt. Use
`git diff` for these products and the unfiltered planner for the scope.

Start each current handoff with `## DATE · TD-N · subject` followed by
`Branch NAME base SHA`. Keep the next step and evidence near the top. To
detect a further edit of an already dirty file, redirect `resume` to a
private JSON file outside the repo, then use `resume --compare FILE`.
`--all` includes every path. A changed branch, newer HEAD or dirty checkout
requires checking the actual files. A clean checkout alone proves no result.

In the existing experiment section, start a short paragraph with
`Map @SHA path/to/source → function → path/to/control`. Include shared inputs,
the failed transition, rejected hypotheses and a proof link. Use plain paths
separated by spaces. The reader prioritizes exact matches even past the
excerpt. Review other changed paths before deciding what evidence still holds.
The map is a manual reading aid. Cargo determines actual test dependencies.

### Resume and review

`python3 -B scripts/lay-work.py next TD-219` reads the handoff, registry and
current plan. Use `--compare FILE` with a saved resume snapshot, `--paused`
to keep work stopped, `--review-fix` for pending feedback and `--run DIR` for
the exact local directory of a completed development check. Multiple supplied
directories are ambiguous. This command can run the read-only planner only.
It cannot discover unlisted jobs or confirm native acceptance. Resolve drift,
lost connections and missing receipts before starting another run.

After review, use `python3 -B scripts/dev-check.py plan --since-pass DIR`
to compare byte content, modes and paths, including prior affected inputs.
For a material change use `check --since-pass DIR` on the same entry point.
Only a completed all-target request with a matching manifest, command list,
counts and worker result can serve as the comparison. A missing or malformed
receipt forces a fresh check. Actual reuse still requires current worker
evidence. Read `reuse_changes` and `reuse_reason` before repeating work.
For a pure history note in a real worker Git checkout use
`scripts/check-lay-changed.sh --compact`. It can skip Rust entirely.

For each TD series, create a private JSONL ledger outside Git when local counters are available.
Append a mark at each boundary, including the final one.

```bash
umask 077
marks=$(mktemp)
python3 -B scripts/lay-work.py mark TD-216+TD-217 >>"$marks"
# ... shared work ...
python3 -B scripts/lay-work.py mark pause >>"$marks"
# ... resume later ...
python3 -B scripts/lay-work.py mark TD-218 >>"$marks"
# ... review, fix and verify ...
python3 -B scripts/lay-work.py mark end >>"$marks"
python3 -B scripts/lay-work.py usage "$marks" "$MAIN_ROLLOUT" \
  --implementation "TD-218=$IMPLEMENTATION_ROLLOUT" \
  --review "TD-218=$REVIEW_ROLLOUT"
```

Supply only roles used. Repeat their flags for separate workers.
Keep the main and verified child logs local. The interval includes its right
endpoint. Main-session pauses are unassigned. Each verified child keeps its
explicit TD label across the entire measurement window, including those
pauses. Use each child for its assigned scope only.
Report each review separately with its finding,
fix and test. A rework interval inside the main session is already included.
Keep missing counters unknown, and retain only the aggregate report.

## Task roles and context

Apply this workflow to current and future TDs. Skip comparative model trials
and retrospective reimplementation. Use one implementation per change.

- GPT-6.3 Astra Max decides the cause, architecture, allowed files and
  acceptance. It owns changes to input authority, Double Shift, Tab, Space,
  IBus, GNOME/KDE integration, concurrency, final acceptance and releases.
- Give GPT-6.2 Sol Max a bounded implementation, regression tests or developer
  tooling when the contract is clear. Use Sol High for simple scripts. Prefer
  a deterministic local command for counts and log filtering. If a separate
  summary needs a model, GPT-6 Luna High may use sanitized extracts only.
- An independent GPT-6.3 Astra Max reviews the actual diff against the contract
  and tests. The author cannot sign off their own change. Respect available
  tools and session permissions. If a role is unavailable, state the gap and
  keep the existing acceptance requirements. Never bill a substitute as the
  requested model.

### Keep the task small

Start the implementer and reviewer without inherited history (`fork_turns=none`).
Supply the checkout, TD, baseline, first mismatch, permitted files, invariants,
negative control, acceptance criteria and relevant evidence paths. Assign one
owner per connected change. Do not copy the whole conversation, private logs
or another agent's analysis. Request only the changed paths, findings, proof
and unresolved points. Give the reviewer the requirements and diff, without
the author's proposed verdict.

Use `resume`, `task`, `next` and `review` above. Reopen earlier code only for
changed bytes or a specific unresolved question. Batch independent reads.
For a long command wait for completion or a meaningful milestone. Return the
first failure, changed counts and log path. Keep full logs on disk. Inspect
generated files by hash, scope and generator verification, expanding the
diff when a mismatch requires it. On pause save a resume snapshot and the
last accepted state, rejected hypotheses, next discriminating check and
evidence. Resume from that record and the latest user request.

Keep the implementer responsible through the first failing test, correction
and any review returns. Pass the original packet and only the changed facts
to the next owner. The lead makes decisions and checks the result once.
Batch unrelated inspection. Use the job's completion handle instead of
starting status commands. Investigate again only when evidence has changed
or a specific question remains unanswered. Record that question on the TD.

### Adapt the team to the work

For approved parallel TDs, use the existing task record as the shared state.
Keep one owner for each change. Record the question, current owner, first
divergence, evidence path and next decision. An agent who verifies a finding
updates that record and sends the relevant fact and evidence directly to
the dependent implementer. The recipient checks the input identity and can
continue within the agreed scope. Escalate conflicting evidence, overlapping
edits, changed scope and acceptance decisions to the lead. Independent review
still starts from the requirement and the diff.

At each result, close a disproved approach with its counterexample. Hand off
newly independent work to an available participant or release them. The Mini
lease owner schedules a small check of the main hypothesis before unrelated
builds and revisits priority between long steps. Keep the resource guard and
the isolation of timing and window tests. Use existing job and usage receipts
to assess wait time, repeated work, cost per accepted result and regressions.

The [SMAT study, Table 1](https://arxiv.org/html/2612.34628v1#S3.T1)
compares adaptive and fixed decentralized teams. Its cost difference is
specific to that benchmark. Measure any savings for Lay separately.

### Compact assignments

Start with the exact current checkout. The registry owns TD status. Use
`card` for the registry row, map and short references. Expand only the first
unresolved transition or changed source. Retain the TD number when it reopens.
Keep private inputs outside Git, including any code review locations.

```bash
umask 077
series=$(mktemp -d)
work=(python3 -B scripts/lay-work.py)
"${work[@]}" card TD-272
"${work[@]}" card TD-272 --draft > "$series/terminal.json"
"${work[@]}" card TD-271 --draft > "$series/search.json"
# Fill the two declarations from the actual investigation before continuing.
"${work[@]}" card TD-272 --plan "$series/terminal.json"
"${work[@]}" parallel "$series/terminal.json" "$series/search.json"
```

A draft records checkout, branch, head and worktree. Supply distinct
`implementer` and `reviewer` identities, `first_failure`, two `controls`
(second example and neighboring control), `invariants`, `acceptance`,
`evidence` references and `next_step`. Give the exact `allowed_files` for
writing, `read_files` for dependencies, TDs in `depends_on` and exclusive
`resources`, even when empty. Use canonical relative files and stable resource
names such as `gui:mini/c1`, `target:mini/dev` and `lease:mini`. Keep each
private plan under 16 KiB. No credentials, full logs or personal field contents.

1. Give one Sol implementer the verified task and its negative controls through
   implementation, focused tests and fixes. Check model availability once.
   Reuse task completion notifications. Let the lease holder run tests for
   separate authors when the same worker is needed. Keep risky decisions with
   Astra. Use a direct command when a separate model would only forward a result.
2. Compare plans on the same baseline before splitting work. A nonzero
   `parallel` result blocks simultaneous execution. Shared read-only files
   are allowed. A compatible result covers declared conflicts only. Check
   transitive dependencies and real files independently. Separate editing
   worktrees need their own fresh bindings. Serialize the Mini lease, timing
   measurements and interacting desktop fixtures. Check the combined diff.
3. For each discarded approach keep an entry in `rejected_hypotheses` with
   `hypothesis`, `evidence` and `revisit_when`. Check the recorded condition
   before repeating an investigation. Carry it into the owning experiment
   paragraph so it remains discoverable after a private file is retired.
4. Send independent review findings as `feedback` entries with `finding`,
   `evidence` and `required_check`. Use `return_to` to continue the existing
   implementer. Record replacement authors explicitly if unavailable. Add
   `fix_evidence` as a list of proof references. The reviewer rechecks the
   actual changes. A filled evidence field cannot sign off the review.
   On drift, compare the diff to the declared scope before refreshing the
   draft. Carry forward unresolved items and rejected approaches.

### One development dispatch

```bash
python3 -B scripts/lay-work.py next TD-277
python3 -B scripts/lay-work.py run TD-277 > "$series/check.json"
# Only if a prior check exists, supply the directory containing RESULT.json.
python3 -B scripts/lay-work.py run TD-277 --run "$prior_directory" --review-fix
```

`next` stays read-only. `run` dispatches the fixed `dev-check.py check` once
when eligible and waits for completion. An optional `--config` names the same
private worker configuration as dev-check. Use the original command's session
handle for a long wait. Preserve the completion packet and the first failure.
Only the official worker checks run. A paused or inactive task, missing
prerequisite, ambiguous job, lost connection or drift needs inspection.
Supply `--run` on resumption. An earlier verified unchanged result gives
`ALREADY_CHECKED` with zero dispatches. Native evidence, release checks and
the single worker lease remain separate. Do not pipe commands from reports.
When the first action is an input check, follow the existing component and
client workflow. Do not pass an unrelated TD to bypass it.

### Series report

Reuse the private marks and explicit role paths from the usage example.
Include every assigned child, even a rejected implementation. Do not add a
subtotal to an overlapping series. For continuous measurement preserve the
gaps as `unassigned` or `pause`. Keep a single combined TD label for shared
work. A missing child path cannot be inferred from aggregate counters.

```bash
# Use exact rates valid for the measured period from a separate private file.
python3 -B scripts/lay-work.py report "$marks" "$MAIN_ROLLOUT" \
  --implementation "TD-218=$IMPLEMENTATION_ROLLOUT" \
  --review "TD-218=$REVIEW_ROLLOUT" --rates "$rates" \
  --outcomes "$outcomes" --run "$completed_dev_check" > "$series/report.json"
```

Rates JSON maps each exact model ID to three credits-per-million values in
new input, cached input, output order. Omit rates for counters only. Unknown
model, rate or coverage leaves the total price unknown. `usage --rates FILE`
keeps the per-model rows. The context counters measure input size and direct
agent-control calls. They cannot establish avoidable cost or subscription
savings. Compare comparable accepted tasks and include returns and reopenings.

For quality metrics supply an optional JSON object keyed by individual TD,
for example `{"TD-218":{"class":"input","status":"accepted","returns":1,"reinvestigations":0}}`.
Record one declared status per task (`accepted`, `reopened`, `pending` or
`rejected`). Use a separate `tooling` class and reserve `release` for overhead.
Count returns for fixes after review and repeated investigations. Evidence
stays in the owning TD. Missing or mixed class assignments withhold affected
unit costs. Keep unassigned cost visible. Marked time measures elapsed time,
including waits. Repeat `--run` for distinct, verified comparable all-target
runs. These counters describe source test reuse only. Record partial or
failed runs separately, retaining the original verdict. Neither a report
nor a card grants release eligibility.

If several TDs have one verified root cause, give those entries the same
optional `"cause":"service-refresh"` label. Use a short lowercase identifier.
Keep the rejected attempts and follow-up work. `by_cause` groups them and
`credits_per_accepted` divides by accepted causes in the class. Omitting the
label keeps the TD as the unit. Do not mix unrelated causes to improve a
ratio. A shared interval without a unique owner has no per-cause price.
Keep release costs separate. Compare counts, input volume and accepted work
over non-overlapping intervals. A smaller output packet alone does not
measure billed savings.

### Order of work

1. Record the complaint class and affected dependency tree. Verify the
   original failure, a second case, and a neighboring control. For affected
   input start with isolated `active-word`. Precheck affected test inventory,
   registration, version and changed modules before a long run.
2. Seek independent review after focused checks, before expensive verification.
   For protected paths that require prior affected coverage, use an early
   design or risk review and retain the mandatory formal review in its required
   order. Respect the two-pass limit. Fix the cause before repeating a gate.
3. Group independent checks on the Mini. Keep the existing guard, worker
   lease and serial timing controls. Inspect `reuse_reason` and save
   `reuse_changes` for each repeat, including changed targets and shared paths.
   Use `--since-pass` where applicable. Missing evidence stays unknown.
4. Run all required affected checks and actual clients before acceptance.
   Reuse a prepared window only after validating identity, focus, layout,
   selection, text, caret and isolation. Capture setup, focus, gesture and
   observation times separately where available. Record unmeasured stages.
   Keep mandatory release gates and verify the installed runtime separately.
5. On each TD record the decision, failed attempts, rework and remaining
   coverage. Apply the smallest supported process improvement to the next
   TD. Never count a tooling change as a product fix.

### Cost per accepted change

Use the private ledger above. Keep implementation, review and main counts
separate. Record the actual model and effort alongside the aggregates for
each role. Separate periods when models change. Count uncached input,
cached input, output, compactions and calls. Keep release overhead separate.
A shared interval has one combined label. Do not charge it once per TD.
For each model multiply the three counts by their respective current rates
and sum across roles, including rejected work and retries. Divide the total
by accepted independent fixes in the same class. If pricing, roles or
coverage are incomplete, report observed counters and the gap. A credit
estimate does not measure remaining subscription allowance.

Compare first-pass acceptance, reopened defects, repeated reads and costly
reruns for similar changes. A 20% saving is a target, never a pass condition.
Return a class to Astra if quality repeatedly declines. Do not reduce test
coverage, fabricate a baseline or start duplicate implementations to measure it.

## Mandatory field-isolation preflight and completion check

This is the third reminder after `AGENTS.md` and the C07 boundary in
`ARCHITECTURE.md`. Apply the
[field integration contract](docs/architecture/field-integration-isolation-2026-10-28.md)
before production edits and again before validation, installation or release.

Record in the current owning task, without creating another plan or owner:

1. Change class: `correction-only` or the specifically authorized field
   integration task, desktop and client. Name the first failed transition.
2. Baseline: source commit, existing dirty changes, actual installed artifacts
   and relevant configuration. Link the dated client evidence and distinguish
   an accepted baseline from an experimental candidate.
3. Exact allowed files and protected mechanisms. A correction-only task must
   preserve ordinary field input, focus, observations/ownership, composition,
   hint display, gestures, layout state and delivery. Changes to shared helpers
   must be disclosed as shared integration work, regardless of caller location.
4. Intended regression checks, affected clients, rollback boundary and existing
   authorization. Missing coverage stays `NOT_TESTED`, `FAIL` or `BLOCKED`.

At both checkpoints, use `python3 scripts/dev-check.py plan` and inspect the
actual tracked/untracked diff against that declaration. Include configuration,
installer, launcher, extension and service changes; a Rust-only diff is not
enough. Include already committed branch changes when choosing the baseline.
An undeclared protected change blocks the next implementation/install step;
do not edit the scope record after the fact to turn it into authorization.

Use the existing `scripts/check_architecture_canon.py --base <baseline>` to
check rule-change records and links. That gate does not enforce per-client
runtime isolation: the scope comparison above is a required review checkpoint.
Do not describe these reminders as a sandbox or as proof of unchanged behavior.
Keep existing source/release gates. Reuse physical evidence only while its
relevant source, artifacts, dependencies, configuration and environment match.

## One-time machine setup

Put the following in `~/.config/lay/development.json` (already configured on the
current workstation). Paths belong to your worker, not to runtime source code:

The address and paths below are display examples. Keep the actual SSH host,
login and machine directories in your private configuration, outside Git.

```json
{
  "remote": "builder@worker.example",
  "runs_dir": "/workspace/worker/lay-development-runner",
  "target_dir": "/workspace/worker/lay-td119-gate-v1/target"
}
```

SSH must work noninteractively. The worker needs the existing pinned Rust
toolchain/dependency cache, Python >=3.10, rsync, bubblewrap and user systemd.
Another worker is selected with `--config /absolute/config.json`. A worker
whose machine-id matches the origin is rejected; there is no local fallback.
Keep `runs_dir` and `target_dir` outside Lay's `.cache/lay`, `.config/lay` and
`.local/share/lay`: existing test isolation deliberately masks these locations.

The historical atomic proof helpers in `scripts/proof/` also require explicit
private environment settings; neither has a default worker address anymore.
Both need `LAY_PROOF_REMOTE` and `LAY_PROOF_ROOT`. Staging additionally needs
`LAY_PROOF_TARGET_DIR` and `LAY_PROOF_SOURCE_PARENT`; route execution needs
`LAY_PROOF_MUTTER_ROOT`, `LAY_PROOF_SHELL_ROOT`, `LAY_PROOF_IBUS_BUILD` and
`LAY_PROOF_MODELS_ROOT`. Use absolute paths without spaces, shell syntax or
traversal. These isolated proof tools do not configure the installed desktop.

## Everyday commands, from the checkout being edited

```sh
# Read-only plan; includes staged, unstaged, added, deleted and renamed paths.
python3 scripts/dev-check.py plan

# Automatic conservative affected scope, copied and checked remotely.
python3 scripts/dev-check.py check

# One explicit inner-loop target. This is NOT all affected-contract coverage.
python3 scripts/dev-check.py check --target bin:lay-ibus-engine

# Only for inspecting the full command list. Choose one output mode per run.
python3 scripts/dev-check.py check --target bin:lay-ibus-engine --verbose

# Include committed branch work since a chosen base as well as dirty work.
python3 scripts/dev-check.py check --base origin/main

# Regression tests for this development tooling and the existing guards.
python3 scripts/dev-check.py self-test
```

The development planner has one private source boundary. IME-only changes
select its binary plus **all integration-test targets**, including tests that
inspect source dynamically. A cross-owner reference, dynamic cross-owner code
include, custom Cargo test layout or any unknown/shared/mixed change broadens
to existing correctness/package lanes. It does not claim to be a Rust
dependency parser. No changes means `NO_CHANGES`, not a test PASS.

### Быстрая выборка по группам

Для первого прохода по разным модулям запустите **одну** команду из рабочего
репозитория на основном компьютере. Снимок передаётся на Mini через обычный
`dev-check.py`. Параметры SSH и каталоги Mini описаны в One-time machine setup.

```bash
# Обычный проход. По умолчанию до пяти параллельных процессов.
python3 -B scripts/dev-check.py sample

# Тот же набор на свободном Mini, до двадцати процессов.
python3 -B scripts/dev-check.py sample --jobs 20 --round 0

# Другой представитель каждой группы, в которой есть выбор.
python3 -B scripts/dev-check.py sample --jobs 5 --round 1
```

Группа определяется целью Cargo (`lib:` или `bin:`), путём модуля Rust
и типом изоляции из манифеста. Для каждого набора имён в алфавитном порядке
берётся одно с индексом `round % размер`. Нумерация с нуля. Группа из одного
теста повторяется. Номер прохода должен быть неотрицательным. На исходном
наборе 3 570 модульных проверок это 458 групп, из них 75 одиночных.

Предел `--jobs` от 1 до 20 управляет числом независимых песочниц. В каждой
работает один тест с `--exact --test-threads=1`. После завершения параллельной
части все тесты с изоляцией `process` и весь `bin:lay-ibus-engine` из выборки
идут по одному. Так конкурирующие проверки не влияют на порядок ответов
D-Bus в этой части. Число занятых ядер зависит от нагрузки.

В коротком ответе смотрите `scope=unit_sample_only`, `tests.selected`,
`tests.failed`, `tests.unsampled_units` и `sample`. Последнее поле указывает на
`SAMPLE.json` на Mini. В `groups` есть имена, размеры групп, длительности,
статусы и относительные пути к журналам. Поле `report` ведёт к локальной
сводке. Отсутствие результата или отказ команды требует проверки журнала.
При отказе сохраните номер прохода и точное имя, сравните с `--jobs 1` при
подозрении на нагрузку и запустите затронутую цель через `check --target`.

Для уже синхронизированного рабочего каталога **на Mini** под тем же
профилем ресурсов доступен прямой запуск с новым каталогом за пределами
дерева исходников и каталога компиляции.

```bash
export LAY_RESOURCE_PROFILE=dedicated-20cpu CARGO_BUILD_JOBS=20 RUST_TEST_THREADS=1
out=$(mktemp -d "$HOME/projects/lay-sample-XXXXXXXX")
scripts/check-lay-tests.sh sample --jobs 5 --round 0 --results-dir "$out/run"
```

Используйте выборку при широком поиске регрессии. Для известного отказа
сначала воспроизведите его и проверьте ближайшие контрольные случаи.
При уже действующем кэше штатный `check` может быть быстрее выборки.
Выборка оставляет 3 112 модульных проверок за пределами прохода. Интеграция,
пакеты, замеры задержек и реальные окна проверяются отдельно. Выборка
не заполняет кэш, не принимается в `--since-pass` и не даёт зачёта для
релиза. Перед приёмкой соблюдайте обычный план проверок по зависимостям.

### Selecting tests on the worker

The full source gate checks the independent desktop scripts and window
matrix before the Rust lanes. In a combined release the selected Cargo
check and replay also follow those prechecks. Fix a failed precheck first.
The development all-target command runs the four named desktop suites from
`DESKTOP_SUITES` when their tests changed, including prior and reviewed
paths. It runs all four when the comparison base is unknown.

When moving gate logic run `tests.test_resource_guard.CombinedReleaseTests`
and `tests.test_resource_guard.ResourceEntrypointContractTests` on the worker.
Also run `python3 -B scripts/dev-check.py check --target test:text_mutation_monopoly_contract`
before the broad check. This integration test reads the changed-check script
directly. The changed entrypoint owns the replay and unsafe-edit commands.

The broad plan (`mode=all`) covers the entire correctness and package manifest.
After Cargo discovery the worker determines which test executables to run.
It reads the matching rustc dependency files, including cross-directory
imports and embedded inputs. A file shared by the daemon and IME invalidates
both. Integration and package tests read additional inputs at runtime and
always execute. Timing, explicit focused checks, observation capture, CI
and native acceptance stay independent.

The first broad check executes every selected test. The next one may reuse
unit results when the manifest policy, all rows of that target, toolchain,
shared inputs, worker identity, per-target sources and executable bytes
still match. Discovery and comparison of the full manifest always run.
Only the two canonical registries with a verified empty failure list allow
target-specific row reuse. Moving a row invalidates both targets. A compiler
dependency on either registry still uses its full contents. Changes to
documented notes and the four independently checked desktop test files
in `scripts/test_lanes/reuse.py` invalidate direct compiler consumers.
Helpers, data and unclassified changes still invalidate
all unit results. Generated Graphify indexes are checked independently.
The compiled graph receipt invalidates its direct compiler consumers and
any changed linked executable. The leased worker consumes its private receipt before
discovery and writes a new one only after a complete clean lane. A missing
or invalid receipt or dependency list causes fresh execution.

On the dedicated 20-CPU worker, discovery and execution see the read-only
source at `/run/lay-source` inside the private sandbox. Each physical checkout
has its own Cargo build directory under the guarded budget. Do not share
Cargo's timestamp cache across mirrors. While the worker holds its exclusive
lease it can compare the last completed unit results across directories.
All artifact paths within a build, bytes, modes, dependency identities and
worker inputs still have to match. A failed or interrupted run consumes the
candidate. Other profiles retain their per-directory records.

All profiles reserve a private subdirectory for each physical source root
and sandbox layout. Pass the parent to the lane, and keep direct Cargo
commands out of the reserved subdirectory. The first run builds there and
leaves older caches intact. The guard counts all directories under the parent.
Discovery refuses a busy parent or an unrecognised owner. To retire an
orphan, first verify its path, ownership marker and completed jobs under
the exclusive lease. Preserve the evidence and every other build.

Before invoking Cargo, discovery consumes the private test profile's source
digest under the target directory lock. An absent or changed binding in a
populated profile invalidates the local packages through the guarded Cargo
command. Discovery rejects cached test executables after invalidation,
rechecks inputs before listing and records the digest only after discovery
succeeds. Keep the input roots in scripts/test_lanes/reuse.py and the local
package list in scripts/test_lanes/discovery.py current when adding embedded
files, generated inputs or path dependencies. Reuse of test results still
requires the separate execution evidence above.

The private mirror must account for every file sent in the source snapshot.
Compare the delivered list with the worker inventory when a tracked file
also matches an ignore rule. Give simulated component and focused runs a
temporary home. Their calls to invalidate results are real. A self-test
must leave the calling worker's evidence intact even on simulated failure.
When investigating a miss, keep a control for actual focused failures too.

The compact record separates `executed` and `reused`. They add up to
`selected`. The lane's `SUMMARY.json` retains origin, target and key.
`reuse_reason` summarizes misses. `reuse_misses` in that file identifies
each affected target. `missing_record` is normal on a new worker or after
an interrupted run. `invalid_record` means a
record failed validation. `shared` includes unknown dynamic inputs, including
unclassified Python files. `sources` includes direct compiler consumers. Compare the
worker, manifest, executable and generated-input changes separately. Keep
the same guarded development workspace for comparable runs. Never move or
edit evidence to obtain a hit. New diagnostic hashes do not authorize reuse.
Use `python3 scripts/dev-check.py check --fresh` or
`LAY_FORCE_FRESH=1 scripts/check-lay-changed.sh --release "$PREVIOUS_STABLE_SHA"`
to repeat every selected test. Direct `scripts/check-lay-tests.sh all` runs
fresh by default. Keep the explicit selection when diagnosing an intermittent
failure.

For a small known regression use explicit `--target` during editing, then the
automatic affected check when ready. Multiple `--target` flags form an explicit
union. Cargo may compile supporting binaries for integration targets; selected
test execution and compilation cost are different measurements.

Focused discovery compiles only requested Cargo test targets, discovers the
entire live test set and reuses existing sandbox/isolation rules. Correctness
and package tests must execute exactly as discovered. Zero selected tests,
missing targets and every selected failure fail the command. Performance and
ignored tests are listed as excluded. New tests/targets are reported as drift
from the canonical manifest without silently rewriting it. Full release lanes
continue to require their canonical manifest and existing acceptance rules.

## What happens automatically

1. Freeze a complete source snapshot and its SHA-256; reject concurrent edits.
2. Transfer into a fresh run directory and verify the archive remotely.
3. Acquire the existing host-wide heavy-execution lease and resource limits.
4. Update only the runner-owned disposable mirror, preserving one source path
   for Cargo reuse. Unowned directories are refused. Earlier run archives are
   preserved; no user checkout is overwritten.
5. Verify every source file hash/mode, run the selected checks, verify source
   stability and save the result even when a check fails.
6. Print compact status plus local and remote evidence locations.

Limits remain CPU 2000%, Cargo jobs 20, Rust test threads 1, MemoryHigh 24G,
MemoryMax 28G, swap 1G, TasksMax 512 and Cargo target <=12GiB. Resource refusal
is an error, never a silent smaller/local run. A fresh run is required after a
failure; the tool never retries until green.

Local output: `~/.cache/lay/development/run-*/{request.json,run.log,RESULT.json,transport.json}`.
Remote output: configured `runs_dir/run-*/`, including full test manifests and
logs. `request.json` owns source commit, complete file hashes/modes, selection
and archive identity. The remote mirror has an empty metadata Git commit for
existing provenance tooling; that synthetic commit is NOT the source commit.
Do not commit/push from that disposable mirror.

Archive/transfer/setup, Cargo discovery/build and test execution have different
costs. Compare their recorded timings separately; a focused PASS is not a
measured speedup of the entire development cycle.

## Actual IME client, without reconstructing a cache harness

Use the versioned [harness](scripts/proof/ime-client/README.md), its example
configuration and an exact candidate/dependency identity. Store the configured
JSON on the remote worker once; when candidate bytes change, update its
expected hash explicitly.

```sh
python3 scripts/dev-check.py client \
  --client-config /workspace/worker/lay-development-runner/boundary-deps-UjRxy5/client-config-admitted.json
```

The current config uses the nine-role manifest, including lexical phase memory.
The historical TD-124 eight-role config is retained as evidence and is now
refused before launch. This dependency correction fixes the private candidate
abort, not the still-open cold correction or terminal-consumer acceptance.

The wrapper creates a fresh output automatically. The client uses a private
IBus/D-Bus and preserves the original five scenarios, assertions, deadlines
and cleanup. Its own smaller envelope remains CPU200%,1536M,swap0,Tasks128,90s.
Tooling tests and a reproduced product failure are separate verdicts. Never
replace a failing cold case with sleeps, retries or a warm-only success.

The `dev-check.py client` wrapper selects the default five restoration cases;
it does not forward a scenario-set option. Inverse feedback proof uses the
existing `scripts/proof/ime-client/run.py` on the distinct remote worker under
`scripts/lay-resource-guard.sh`, with `--remote-worker`, exact `--config`, fresh
`--output` and `--scenario-set inverse-first-word` or `inverse-prefixed`.
Keep the existing dedicated-20cpu profile and heavy lease. One case runs per
fresh private sandbox; all four learning paths belong to its engine process,
and feedback observation is read-only. See [the shared-cleanup retirement decision](docs/architecture/decisions/2026-10-09-retire-shared-inverse-cleanup.json)
and [TD-137](tech_debt/137-owned-feedback-partial-cleanup-recovery.md).

Historical host launchers recorded in TD-137 are forensic-only and must not
be used for new inverse/cleanup proof, including by removing their cleanup
flag. Native/physical inverse using shared learning is BLOCKED before input.
The existing headless private consumer cannot release native acceptance.
A future native successor needs proven engine-process data isolation and
separate execution authorization. Historical files remain manually executable;
this supported-entrypoint rule does not impose an OS-level execution ban.

## What this deliberately does not solve

- TD-121 product/client acceptance and release 1.0.66 remain separate work.
- No automatic package/candidate admission, install or production restart.
- No broad runtime rewrite, new ownership controller or crate split.
- Removal of obsolete compatibility routes and separation of research/runtime
  code need their own evidence and a separate decision. Large files alone are
  not a reason to create more modules.

Before release, run the existing mandatory full/release and actual-client
checks on the remote worker. This development command cannot waive them.

## Compact verification

For ordinary development, `python3 scripts/dev-check.py check` returns one
record by default. Use the existing `--target` for a known component or
`self-test` for the verification tools. Keep the report path and consult the
failure excerpt first. Use `--verbose` when you need the full command list.
A long test can run unattended. Wait on the same invocation until completion.

On the isolated release worker, use the actual candidate checkout with its
Git baseline and the existing resource guard. Run both source gates together.

```bash
scripts/check-lay-changed.sh --release "$PREVIOUS_STABLE_SHA"
```

Set `PREVIOUS_STABLE_SHA` to the verified previous stable commit. With no
argument the script resolves the nearest reachable version tag. A shallow
worker can use the explicit commit. A missing or unrelated base stops the
run. Deleted and renamed paths still select the relevant tests.

This executes change-specific checks and the full source gate, even for a
clean tree. The latter owns the common Rust tests, performance checks, lint
and 50-check audit. It runs once per invocation. The same
[worker rules](#selecting-tests-on-the-worker) apply to the Rust unit tests.
The one-line result includes a private log path on the executing host.
`--release-verbose` streams the same checks for a log consumer.
Use `--compact` on either individual script for a standalone source check.
Never follow the combined command with a second full run for the same proof.
On a source change, failure, or materially different environment, re-evaluate
the affected scope. Keep independent CI, security, physical input and release
binary requirements. One representative per distinct trigger and state can
guide triage. Do not treat different field ownership or expected effects as
duplicates.

## Release checklist

At release handoff save the private [series report](#series-report) with all
roles, quality declarations and verified checks. Record any missing evidence.
Keep this accounting separate from approval and publication.

Reconcile the [register](tech_debt/README.md) with the candidate diff, new
findings and open issues. Cite the TD numbers and evidence for each fix.
Group related reports under their verified cause. Carry incomplete and
deferred items forward with their next action. After publication record
the tag and updater check in each verified row before closing it. Keep
the original release reference if the defect recurs.

1. Compare the candidate with the latest published stable tag. Check the
   version in VERSIONING.md, Cargo files, GNOME metadata and tray along
   with the release date and corresponding history entry. List each
   independent defect, its user-visible effect and the evidence of the fix.
   Count the underlying defect once across clients and follow-up commits.
   Exclude tests, docs, metadata and unverified changes from the count.
2. Require **at least 6 independent verified fixes** per release. Aim for
   10 when planning. Larger batches are allowed. Keep smaller batches untagged.
   Never split one fix across several entries to meet the minimum.
3. Check the entire diff for changes affecting KDE input, shared routes,
   session startup, client connections and desktop controls. Test affected
   behaviour under Plasma before publishing. Record the session, exact
   candidate, observed state and action result. For input changes check the
   resulting text in the affected real client. Mark unavailable checks as
   blocked. An isolated fixture cannot confirm a user's active session.
   When the diff leaves those paths untouched, record why KDE was skipped.
   Select native tests from the dependency tree. Consult the route-sensitive
   checks in AGENTS.md for Double Shift repeat, undo and reapply. Record each
   desktop separately. Skip unrelated window runs with a scope reason.
4. Require the existing release gates and verify stable updater discovery
   after publication. Start counting again from that published tag.
   In the release check, cover the XRDP upgrade with a pending activation
   in another login and a still-running pair from the previous version.
   The combined command selects five focused checks if the installer suite
   has not already run. Keep both the successful repair and the refusals
   for busy input, changed ownership and unverified files.
   Record discovery, file installation and running processes separately.
   A live Plasma upgrade requires the current session's daemon and IME to
   match the installed files and the IME to own the bus name. Preserve the
   pending activation in the other desktop. Record any untested stage.

## Existing opt-in diagnostics

Analyze saved native results before starting another experiment:

```sh
python3 scripts/lay-diagnose.py report /private/run-directory --output /private/analysis-1
python3 scripts/lay-diagnose.py report /private/after.json --compare /private/before.json --output /private/comparison-1
python3 scripts/lay-diagnose.py wire /private/events-summary.jsonl --output /private/wire-1
```

The analyzer reads existing files only. `report` accepts a combined
actor/controller/verification JSON, a one-browser native run directory, or a
raw actor JSON with missing-provenance warnings. `wire` accepts the existing
sanitized D-Bus JSONL, supports `--compare`, and writes a text-free Perfetto
timeline. It does not launch browsers, collect keys, install binaries or grant
native acceptance. See the [one-loop procedure and limits](docs/development/native-diagnostics-workflow.md).
All tooling tests still run on the remote worker under the existing guard.

IME tracing uses `debug_action_log` in `~/.config/lay/config.json` and writes
`~/.local/share/lay/ibus_engine_debug.jsonl` (or `LAY_IBUS_TRACE_PATH`). The
IME refreshes its logging configuration; this option does not require a new
global IBus or keyboard-daemon restart. Preserve a private snapshot promptly:
the existing 500KiB rotating tail can overwrite the first failure.

The keyboard daemon already supports `--debug-log` (diagnostic stderr/journal),
`--verbose` (per-key output) and `LAY_DEBUG_LOG=1`. These logs can include typed
text; keep captures private and do not commit them. Never start a second daemon
beside the existing owner; changing its startup flags requires the separately
authorized keyboard-safe service procedure.

The separate `LAY_IME_DEBUG` recorder experiment was shelved before compilation
or installation. Those variables are not implemented in the current source.
Process liveness or an enabled log is not proof of functioning input admission.

## Enforced field scope and component checks (1.0.111)

Before editing a new task, update [the active scope](docs/development/active-field-integration-scope.json)
with a full immutable baseline commit, the affected components and exact shared
paths covered by a new architecture decision. Run
`python3 scripts/check-field-integration-scope.py`; unknown runtime paths and
cross-client edits fail closed. Cargo/extension own-version changes are compared
with all other bytes preserved; dependencies, tray code and executable modes do
not become harmless metadata. Canon guards remain mandatory.

The ordinary `dev-check.py check` validates the complete canonical diff before
transport. Its existing frozen request carries a scope receipt, file hashes,
modes and deletion markers. The remote worker checks that ledger; its disposable
Git HEAD is not the canonical baseline. CI uses the same CLI with the explicit
`--fetch-base` option to obtain a missing shallow baseline; a failed fetch fails
the check. This detects accidental scope violations, not a hostile editor who
can change both code and checks. It neither inspects nor changes installed
runtime configuration, services or launch environments.

Small source loops, executed on the remote development worker under the existing
resource guard, are now available:

```sh
scripts/check-lay-component.sh kde-chrome --results-dir /absolute/fresh/chrome-result
scripts/check-lay-component.sh kde-terminal --results-dir /absolute/fresh/terminal-result
scripts/check-lay-component.sh kde-focus --results-dir /absolute/fresh/focus-result
scripts/check-lay-component.sh shared-replay --results-dir /absolute/fresh/replay-result
scripts/check-lay-component.sh gnome --results-dir /absolute/fresh/gnome-result
```

Use `--list` for exact canonical identities without execution. Each selector must
be nonempty; discovery must exactly match the canonical target inventory. These
recipes reuse `cargo_discovery`, `artifact_map` and hermetic `run_target`, include
shared contracts where necessary, and never report an empty run as PASS. Unknown
closure, shared work and releases still require existing full gates. A source
recipe does not establish visual, installed-byte or native-input acceptance.
