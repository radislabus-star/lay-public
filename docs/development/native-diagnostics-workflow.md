# Native diagnosis: one evidence packet before the next edit

## Scope and decision (2026-10-29)

This task improves development tooling only. It does not change the daemon,
IME, desktop adapters, delivery routes, installed services, input settings or
test cadence. The current checkout is `codex/browser-matrix-repair-20261027`
at `b835ca478198d6cb765a2246329d5646966c118c`, with existing uncommitted runtime
work preserved. Its field-integration owner and scope remain in force.

The observed development delays were repeated manual interpretation of native
receipts, mismatched browser launch environments, incomplete rolling traces,
and retries before the first failed transition had been demonstrated. Existing
`dev-check.py`, native actors, source gates and opt-in traces already supply
the required execution mechanisms. Replacing them would introduce more setup.

Chosen change: a small, read-only, standard-library analyzer for existing native
matrix receipts and sanitized paired D-Bus events. It should make unsupported
conclusions conspicuous, group failures and produce a reusable timeline.

Alternatives considered:

| Option | Fit / 10 | Decision |
| --- | ---: | --- |
| Instructions alone | 6 | Necessary, but manual receipt checks remain repetitive. |
| Existing receipts + deterministic analyzer + short instructions | 9 | Implement now; no runtime instrumentation or new dependency. |
| Perfetto timeline | 8 | Export its supported Chrome JSON format from existing timestamps. |
| rr record/replay | 4 | Useful for a bounded process defect; does not replace matching the already-running desktop, IBus and browser evidence. Defer system/setup changes. |

Primary references: [Perfetto external formats](https://perfetto.dev/docs/getting-started/other-formats),
[Perfetto UI](https://perfetto.dev/docs/visualization/perfetto-ui),
[rr build/install requirements](https://github.com/rr-debugger/rr/wiki/Building-And-Installing).

## One loop

1. Read the current owning task and identify the exact source, loaded binaries,
   browser launcher, desktop, field, action and expected visible result.
   Resolve uncertain paths with `rg --files` first. `rg` exit 1 means no match;
   exit 2 is a command/path problem and does not establish a product failure.
   Search the [symptom index](native-field-recipes.md) for a proven technique.
   Reuse the first distinguishing check only when its prerequisites still hold.
2. Analyze the saved receipt before rerunning input. Keep FAIL, BLOCKED and
   NOT_TESTED, and distinguish controller/setup errors from product failures.
3. Select one shared failure mechanism. Record the last established transition,
   first unestablished/failed transition, and the evidence needed to distinguish
   competing explanations. Missing evidence means UNKNOWN, not a guessed cause.
4. State one hypothesis and a falsifiable expected observation before editing.
   Reuse the existing actor and capture tools. A changed observer, launcher,
   cadence or assertion must be visible in the comparison.
5. Run the smallest discriminating case, then affected controls. Run the full
   matrix only after the short result warrants it. Preserve unsuccessful runs.
6. After two attempts that add no distinguishing evidence, change the observation
   method or involve the user according to their standing preference. Do not
   repeat the same source/runtime/inputs merely to seek a green result.

Keep this compact record in the EXISTING owning task; do not start another
parallel journal:

```text
Current hypothesis / competing explanation:
Source + loaded bytes + launcher/config identity:
Last proved transition -> first failed or UNKNOWN transition:
Smallest experiment and expected distinguishing observation:
Result + exact receipt + capture gaps:
Rejected approach / new evidence required to revisit it:
Reproduction, check and analysis durations (measured separately):
Next action:
```

## Commands and interpretation

```sh
# Full report plus a compact stdout summary. The output directory must be new.
python3 scripts/lay-diagnose.py report /private/native-run --output /private/analysis-1

# Show per-case changes and changed/missing source, binary, actor and launch identities.
python3 scripts/lay-diagnose.py report /private/after.json --compare /private/before.json --output /private/compare-1

# Sanitized metadata from the existing passive paired D-Bus recorder.
python3 scripts/lay-diagnose.py wire /private/after-events.jsonl --compare /private/before-events.jsonl --output /private/wire-1
```

`report.json` retains counts, unknown coverage, classified assertions,
case identities, timing coverage and provenance gaps. Output is mode 0600 in
a new 0700 directory. Existing results are never overwritten. The stdout view
omits individual case rows and raw error/payload text. Raw captured data stays
private and must not be committed.

The wire command also writes `trace.perfetto.json`. Open it in the existing
[Perfetto UI](https://ui.perfetto.dev/) using **Open trace file**. The exporter
uses documented complete-duration events and separate lanes for overlapping
calls. It emits no field text, text hashes, object paths or raw error strings.
No package installation or runtime instrumentation is required by this tool.

Exit 0 means the requested analysis was produced, even when Lay has FAILs.
Exit 2 means malformed evidence or an output error. Exit 3 means incomplete
wire pairing, including an incomplete comparison baseline. Counts and raw
assertions never identify the root cause by themselves. A trace-file anchor
does not prove that every causal event was captured; wire RPC timing is not
key-to-visible timing. Saved runtime snapshots are not a fresh live probe.

The current producer family is the frozen native RFB actor. A complete220-row
matrix must retain three window modes and the160+60 split. Smaller selections
remain selections; missing rows are visible as NOT_TESTED. Do not use a source
test report as a native receipt. Configuration/launcher hashes missing from an
old report remain unknown; never fill them from the currently installed setup.

## Debug IME startup

Use the default guarded development build for an instrumented engine.
The dev profile optimizes Lay and SHA-256 while keeping debug assertions.
Cargo applies each setting to the whole package, including the other Lay
binaries. A first development build can therefore take longer. The test
profile keeps its previous optimization levels. Release and metrics
profiles remain independent.

Before testing input, check that the expected engine reached its existing
five-second readiness deadline with the pinned model set. Capture the
startup trace and active engine when setup fails. A fallback XKB engine
cannot provide evidence of IME behavior. Treat such a row as blocked.

## Private XRDP replay

Use the isolated Mini only, as its fixture user. The desktop under test has
its own X server, xrdpKeyboard device, PID, mount and network namespaces,
private HOME and D-Bus. Machine-specific inputs are a verified binary
directory with its adjacent `../built.sha256`, the trusted fixture profile
home, and the worker's private D-Bus configuration. The profile supplies its
XRDP session startup, model package, layouts, and configuration. The launcher
copies those inputs into the new private run directory, binds copies read-only
and checks hashes at exit. Keep them private. Discard disposable profile
copies after the reports and input manifests are secured. No shared login,
global accessibility change or installed service restart is needed.

```bash
export LAY_RESOURCE_PROFILE=dedicated-20cpu CARGO_BUILD_JOBS=20 RUST_TEST_THREADS=1
bash tests/manual/xrdp_focus.sh firefox "$BIN_DIR" "$PROFILE_HOME" "$PRIVATE_DBUS" "$NEW_OUTPUT"
```

Use `chrome` in a separate new directory for the other client. The actor
uses the native field and DOM, verifies ownership, and checks eight Double
Shifts with Z probes and eight uninterrupted gestures. It exits unsuccessfully
on a missing observation or failure. Each run keeps the raw log, checksum
list, summary and analysis. Read the bounded summary first.

For TD-269 use a separate output directory and append `firefox-email-space`
to the Firefox command. This requests one uninterrupted eight-gesture series
in email after Space. The DOM omits the final space. Require its presence in
the native text, confirm the caret, selection, layout and focus after each
gesture, and verify the last decoder probe. A split read permits one fresh
observation in the existing interval. Never retry a coherent wrong value.

```bash
python3 -B scripts/lay-diagnose.py report --xrdp "$LOG" --output "$NEW_ANALYSIS"
```

The offline reader also supports historical XRDP cases and grouped reports.
It preserves the original verdict even when the expected engine was suspect.
Missing trace data gives an unknown cause. Missing end records do not establish
coverage. This is diagnostic evidence, separate from the RFB acceptance format.

An XRDP actor emits one `RDPSRC` header and one `LAY END` footer with the
observed count, planned count and actual held-key list. A `FINISHED` footer
belongs to the separate GNOME actor. Mixing them invalidates the report.
Fix the producer and repeat the affected check, preserving the original log.
For repeated gestures record the step number and verify every intermediate
text, caret and layout. Keep a combined retype trial separate from the two
independent DS04 trials in the [window checklist](../../tests/manual/window_checklist.md).

For a single Bash DS04 trial on Plasma XRDP, pass the saved terminal JSON
with one `rows` or `results` entry, `counts` and the log `sha256` to the same
`report --xrdp` command. Keep the 0/1 and 0/2 profiles separate. The original
actor count can say PASS after two refusals. Check the DS04 warning and the
exit code. Exit 3 means the terminal observations do not establish the
sequence, including when a reply is negative or a frame is missing.

To compare frames, add `ds04_stages` to a private **copy** of the receipt.
Use the TD-349 record for that log. Its `log` must equal the log SHA-256,
`visible` lists the actual word before the first gesture and after each
gesture on that same line, and `gesture` lists the ordered IME replies.
Both original verdicts are required. Preserve `status` from the stage review
and `endpoint` from the final line. `DS04_MISSING_VERDICT` identifies missing
or unknown values. `DS04_ORIGINAL_NONPASS` retains a negative result.
Use only reviewed frame readings from the isolated test. Never derive them
from the final line or the event counts. `DS04_STAGES_CONSISTENT` establishes
agreement with those observations, without verifying the screenshots, caret,
session or installation. Review those separately. A combined 0/1/2 run
measures history effects and cannot replace these independent trials.

<a id="route-diff"></a>
### Compare saved field steps before repeating input

Use two saved runs of one scenario with the same ordered, unique field and
case identities. Supply `.fields` arrays or complete single-actor logs.

```sh
python3 -B scripts/lay-diagnose.py route "$AFTER" --compare "$BEFORE" --output "$NEW_DIRECTORY"
```

Read `report.json`. Count steps from one. A `text` difference at step two
can expose a missing first undo between two identical final words. Follow
that ordinal back to the original frames. If a row lacks a comparable
observation, inspect `first_missing_evidence_step` and the source. Never
infer a cause from a missing step. A change in the verdict alone has no
observed step. Keep the original application, focus, layout, timing and
input evidence. This command checks neither launch identity nor client
acceptance. A successful comparison can report different observations.
For limits and two examples see [TD-380](remote-input-183.md#td380).

### Reading the XRDP timing report

Use the actor log for phase timing. `summary.json` can verify counts but
has no complete sequence of events. A missing interval is `null`.
`stages_ms` separates guard, profile, launch, focus, exercise, individual
gestures, observations and cleanup. Read `stage_coverage` before using a
duration. `expected_gestures` is unknown for older incomplete plans.
Exercise can include focus, gestures and observation. Use
`measured_union_ms` for their combined measured time. It excludes unobserved
gaps and is not end-to-end remote runtime or input latency.

The short response includes the first mismatch per displayed group and
the number of omitted records. Read `report.json` for every case identifier
and original event location. Never turn a truncated log or a valid anchor
alone into a product verdict. For the isolated Rust sample and its limits
see [the development test guide](../../DEVELOPMENT.md#быстрая-выборка-по-группам).

## Supplemental field observations with agent-desktop

Use the verified `agent-desktop` 1.4.1 CLI on the development worker. Install
it per user from the official Linux release, verify the release checksum and
keep the companion executable beside it. The worker exposes it as
`~/.local/bin/agent-desktop`. Run it in the test actor's isolated display and
D-Bus session with only owned test applications and synthetic text.
[Vercel agent-desktop 1.4.1](https://github.com/vercel-labs/agent-desktop/releases/tag/v1.4.1)

```sh
agent-desktop --version
agent-desktop status
agent-desktop list-windows
agent-desktop snapshot --window-id "$window_id"
agent-desktop get "$field_ref" --property value
```

1. Find the owned window by its ID, then take a scoped snapshot and select the
   exact field ref. Confirm the empty value and a known nonempty value during
   setup. Compare the raw `value` string, including trailing spaces. Treat a
   missing value or unreadable field as an observation gap. The `text`
   property can return the field's accessible name for an empty field.
2. Use the existing native input driver, including RFB on the RFB stand.
   Verify the active window through the existing native focus check and verify
   field focus in the client. Reacquire the field ref after a window change.
   Firefox can retain its focused field in the background. Chrome can report
   an inactive window while its field receives input.
3. Use a scoped snapshot when identity or field state changes. Read the
   already identified field for repeated observations within the same window.
   Record the CLI version, session/backend, window and field identity in the
   existing private receipt. Keep observer timings separate from Lay timings.
4. Use the original client observer for caret, selection, visual hint styling,
   and the acceptance clock. If agent-desktop cannot read the field, use the
   existing native or DOM observer. Retain `BLOCKED` when the required
   observation is unavailable. Access to an accessibility tree alone is
   insufficient evidence of native input or release acceptance.

The pilot exercised Lay 1.0.137 in private X11 GTK3, Qt and Firefox windows.
Chrome readback worked by explicit window ID with the staged Ubuntu 26.04
libraries. The stock Ubuntu 22.04 accessibility bridge can abort GTK3 and
Chrome during a snapshot. A separate GNOME/Wayland GTK3 control verified text
readback. The tested Kitty 0.48.2 was absent from the window inventory, and Qt
snapshots exposed neither the cursor nor selected range. Use the staged
compatible libraries for these GTK3 and Chrome probes and retain the terminal
or toolkit-specific observer for selection. [Linux requirements](https://github.com/vercel-labs/agent-desktop/blob/main/apps/docs/content/docs/platforms/linux.mdx)

## Tools for focus and regression diagnosis

Use the existing test actor and an isolated worker session for the following
procedures. Tool outputs are additional observations in the owning receipt.
Keep the existing browser protocol, field identities and release gates.

- **kdotool 0.3.0** controls owned windows on Plasma 6/Wayland. In that private
  session use `kdotool search --name '<test title>'`, `kdotool windowactivate
  <window-id>`, and `kdotool getactivewindow`. Confirm the expected window ID
  and the client's focused field before the existing driver sends any keys.
  The pilot confirmed six transitions between native GTK3 fields on KWin
  6.3.6. Use the already supported focus driver on Plasma 5 and GNOME.
  [kdotool release](https://github.com/jinliu/kdotool/releases/tag/v0.3.0)
- **Hypothesis 6.170.40** generates bounded action sequences for private
  client or state-machine tests. Install it into a test-only Python environment
  for the actor's interpreter. Save the minimal sequence, seed and assertions,
  reset fixture state between examples, and replay the reduced case with the
  existing native actor. A fault-seeded control reduced to `type -> switch
  -> Space`. The control exercises the generator and shrinker.
  [Stateful testing](https://hypothesis.readthedocs.io/en/latest/stateful.html)
- **Perfetto 59.1** opens the local `trace.perfetto.json` exported by
  `lay-diagnose.py wire`. Compare equivalent runs with exact actor and runtime
  identities. Use `trace_processor_shell query "$trace" 'SELECT name,
  COUNT(*) FROM slice GROUP BY name'` for a repeatable readback. The pilot read
  all 355 paired calls in a saved native trace. Preserve gaps and the existing
  key-to-visible clock separately. [Trace Processor](https://perfetto.dev/docs/analysis/trace-processor)
- **cargo-mutants 27.1.0** is an opt-in tool for evaluating tests around a
  specific Rust change. Run `cargo mutants --in-diff "$patch"` in a disposable
  checkout under the existing resource budget and inspect surviving mutants.
  A control crate caught all three targeted mutations. Use a host or staging
  runtime with glibc 2.39 or later for this binary.
  [Diff mode](https://mutants.rs/in-diff.html)
- **Serena 2.1.0** is optional for Rust symbol definitions and references after
  Graphify locates the owner. Launch it with the standalone rust-analyzer in a
  disposable checkout, a private `SERENA_HOME`, `--transport stdio`,
  `--agent-interface tools`, and the dashboard disabled. The Rust control
  verified both definition and reference lookup. Keep the existing Codex
  configuration and verify the returned locations in source.
  [Serena release](https://github.com/oraios/serena/releases/tag/v2.1.0)

## Verification

Run tooling tests only on the remote worker under the existing resource guard.
Check malformed/mismatched counts, duplicate cases, partial matrices, changed
runtime/launcher/actor, missing or incomplete traces, unpaired RPCs, clock
inconsistency and raw-text exclusion. Apply the analyzer to the saved full
Firefox result (159 PASS / 24 FAIL / 37 BLOCKED) and the paired before/after
readback traces (710 / 146 records). A tooling PASS is not a new browser PASS.

Final guarded remote verification on 2026-10-29:

- 22/22 tooling tests passed, including configuration identity and incomplete
  comparison-baseline controls. The architecture graph and canon checks passed.
- The saved Firefox 220-row report retained 159 PASS / 24 FAIL / 37 BLOCKED.
  The failing assertions group into 23 late-target results and one missing
  target. This groups symptoms; it does not establish their cause.
- Only 9/24 failed rows have intact trace-file anchors; the global trace is
  incomplete. Configuration identity and some timing samples are unrecorded.
  These gaps remain explicit instead of being filled from the current setup.
- Both 710/146-record wire captures paired completely. Each retained 12 manual
  calls; VisibleTailV4 calls changed 184 -> 48. RPC counts alone do not establish
  causal improvement or matching runtime/actor identities.
- Report analysis with self-comparison took 17.63 ms; wire comparison took
  5.18 ms. Each command took about 64 ms. These are saved-data analysis timings,
  not a measurement of total debugging speedup or key-to-visible latency.
- All 32 frozen existing integration files remained unchanged. There was no
  installation, native input, service restart or runtime-authority change.

Final receipt: `/home/ubu/.cache/lay/development/browser-matrix-repair-20261027/native-diagnostics-tooling-final-v2/result.json`.
The sibling `matrix/report.json`, `wire/report.json`, `wire/trace.perfetto.json`,
`unit.log` and `architecture-graph.log` retain the detailed evidence.
Remote original: `/home/e/projects/lay-development-runner/kde-install-control-20261020/native-diagnostics-tooling-final-v2/`.
Generated graph files were returned with hash checks. No runtime binary was
built or installed for this tooling task. The Perfetto export format and event
structure were checked; opening and rendering it in the Perfetto UI was not tested.
