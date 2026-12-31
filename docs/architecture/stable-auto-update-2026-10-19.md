# Stable releases and menu auto-update

## TD-645

[Dedicated release build admission](decisions/2026-12-31-release-build-lock.json), 2026-12-31.
Plasma XRDP on the Mini offered 1.0.186 to an installation of 1.0.185.
The update reached the release builder. Its outer guard found the shared
verification lock held and returned 75 with `reason=lock_busy` before Cargo.
The ordinary public build already waits in the Cargo guard. A dedicated
scope acquires the same lock earlier and supplies its admission to Cargo.

Keep the existing release timeout at the first acquisition, by default 900
seconds. Zero requests an immediate result. Only the dedicated release
builder opts in at this boundary. Verification stays nonblocking. Keep
the descriptor through scope cleanup, check resource pressure after waiting
and stop on cancellation, timeout or any other error. A retry of the entire
installer could repeat side effects or mask a different exit 75. A separate
probe followed by reopening the lock would race with another worker.
The menu holds its usual update lock for the wait. No change to compiler
settings, desktop activation, input, model data or runtime authority.
A future target must contain the repaired builder. The published 1.0.186
still contains the original code.

### TD-645 verification on the Mini

The production 1.0.185 update script (SHA-256 prefix 082a3a60) opened
two real Konsole windows in an isolated X11 fixture. Both offered 1.0.186
from a private test repository. The original release scripts returned
`75 lock_busy` before compilation. With the candidate scripts, the visible
terminal text first showed the wait, then resumption and one test Cargo
invocation after release. The simulated installer stopped deliberately
with code 93 after the builder succeeded. The fixture used a private lock,
a substitute compiler and scope, and a pipe for the confirmation.

The same builder also entered a real dedicated systemd scope with a test
Cargo. Its observer saw the held lock, 20 jobs, one test thread, a CPU
quota of 2000%, memory limits of 24 and 28 GiB, 1 GiB swap and 512 tasks.
Release led to one invocation. A compiler failure with code 75 also led
to just one. Timeout, zero wait, invalid wait, pressure after release and
cancellation started none. A background shell inherited ignored SIGINT
and reached its timeout. A foreground pseudo-terminal confirmed Ctrl+C,
TERM and HUP with codes 130, 143 and 129 respectively.

All three new contention regressions failed on the original release scripts.
The candidate passed 22 public build and 194 updater checks. All 40 standard
guard checks passed. The optional workstation scope refused to start because
free swap was 2258 MiB against its 4096 MiB threshold. No limit changed.
No user installation, service activation, published tag or physical input
was tested. Private receipts on the Mini are in
`~/.local/state/lay/after186-3pqvAlYA/k645input.KtnMcfiv/proof.sha` and
`~/.local/state/lay/after186-3pqvAlYA/k645-pair.42bhRvOy/proof.sha`.

## TD-646

Remote clipboard observation, 2026-12-31. In Konsole on Plasma XRDP the
visible heading and the `UTF8_STRING` and `text/plain` selections were
`=== проверка обновлений ===`. The legacy `STRING` value and the receiving
Wayland `text/plain;charset=utf-8` value were `=== ???????? ?????????? ===`.
Konsole used C.UTF-8. The observed pair was XRDP 0.10.1 and Remmina 1.4.43.
The responsible transfer step remains unknown. Compare the offered and
chosen formats at both endpoints in a private session with Cyrillic and
ASCII controls before assigning a component. No change to Lay messages,
clipboard settings or the active session.

## Cross-session notices, 2026-12-30

[TD-638](../development/after-186-observation.md#td-638) covers discovery
when the installed executables and another desktop's running Lay differ.
An explicit check or interactive update may warn about a detached executable
in an exact user service. It cannot infer a running version from a deleted
path. An XRDP completion checks its own pair first. It reports newly observed
stale processes without repeating either unchanged notice. The two optional
fingerprints live only during that invocation. Discovery cannot complete an
update, remove a marker, change version selection or activate another session.
Silent checks retain their original behavior. See the [decision](decisions/2026-12-30-after-186-observation.json).

## Installed files and loaded processes, 2026-12-15

[Decision](decisions/2026-12-15-update-loaded-runtime.json). The first broken
transition was after installation. The CLI reported 1.0.164 while the GNOME
IBus owner still used an unlinked 1.0.157 executable. L1.1 and the online
learner also held replaced files. Version discovery alone accepted this state.

The binary installer prepares the ten executables, checks destinations and
builds the index before publishing the binaries. It checks every launcher and
compares installed bytes to a SHA-256 manifest made from staging. The manifest
detects local damage. Release authenticity remains the pinned upstream tree.
An interrupted sequence of renames still needs the install phase on retry.

The interactive, automatic and resume paths verify files, refresh the current
desktop, verify again after desktop activation and only then complete the
receipt. A legacy caller delegates verification to the new installer. Matching
versions with stale processes need no rebuild. A damaged installation goes
through normal installation. A read-only check never initiates recovery.

An ordinary desktop verifies the user, profile, desktop, executable and
service identity. The kernel socket peer identifies the on-demand dictionary
reader. Systemd owns the daemon and learner. An unreadable executable during
execve triggers a bounded read retry. Only a still-stale owner can receive a
second restart. The session bus identifies the IME independently of systemd.
An owned composition defers retirement. An active Lay engine first hands off
to the matching XKB language. A pinned stale reader can receive SIGKILL only
after a TERM timeout and a fresh ownership check. No command restarts global
IBus. XRDP keeps its dedicated activation and rollback owner.

Local observations in `~/.cache/lay/development/update-loaded-ime-20261215/`
include `live-before.log`, `live-restored.log`, `live-workers.log` and
`installer-red.log`. They establish the original mismatch, targeted recovery
and a separate partial-install defect. They do not establish physical input
acceptance. Input authority, text delivery and layout policy are unchanged.

## Update identity and recovery, 2026-12-13

[Decision](decisions/2026-12-13-stable-update-integrity.json). The 1.0.151
updater failed eight focused tests in isolated Git repositories on Mini.
Its timer check accepted transient enablement, recovery trusted broken
progress or a changed tag, and source checks could target a parent repository,
inherit a Git hook's paths or compile unexpected local files. Tags with
leading zeroes and an unrelated workspace version could pass comparison.

Keep the same release authority, endpoint identity and installation command.
The owner checks the canonical version and package identity, retains local
files on refusal, and validates unfinished work before resuming it. A timer
can be running without being enabled for future logins. A successful enable
must confirm both. Release and menu tests use private storage and no active
user service. This does not exercise a keystroke or change field integration.

## 1.0.149 update recovery, 2026-12-12

The installed 1.0.148 updater on Mini reported current despite a failed
post-install refresh and a 1.0.142 success receipt. GNOME was locked when
inspected. This does not establish why the earlier invocation stopped.
The [scope decision](decisions/2026-12-12-session-149.json) is based on
4bd53b6c. The independent KWin experiment stays out of this release.

Keep release discovery and the existing update lock. Blindly treating the
CLI version as success misses partial installs. Always reinstalling the same
version would disrupt healthy desktops, rebuild code and risk replacing
manual installations. Instead record an in-progress apply before any
installer writes. Retry a complete installation after installer failure.
Resume only the session step after successful installation of that same
tag and commit. Retain the previous successful receipt until the final
step. Handle older ambiguous receipts conservatively. Never use a receipt
as download authority. Continue rejecting modified or unrelated checkouts,
invalid releases and downgrades. Initialize a new cache out of place.

Use the actual timer state and the caller's desktop. Check session lock and
extension enablement before GNOME refresh. An inactive GNOME extension
endpoint on a locked desktop cannot establish acceptance. Keep the existing
explicit repair mode separate. A replacement KDE tray started from the
timer must outlive the oneshot job without taking over a different display.
Keep the existing per-display lock and PID checks.

The extra reads, small atomic state writes and service calls are off the
keystroke path. Bound the desktop probes and retain the one updater lock
across checks and changes. An interrupted update can require another
install or refresh. Preserve actionable errors and allow retry. No change
to candidate retention, ranking, learning, model or delta files, cache
keys for typing, text ownership, editing, application launchers or IME
and daemon protocols. No new scheduler or resident process. Revert the
two scripts together if these contracts regress. The extra state is local
to the updater. Remove the compatibility check when legacy interrupted
upgrades are no longer supported. See the decision for validation scope.

Date: 2026-10-19. Owner: `update.sh`; installation owner: `install.sh`.
User request: a switch in both desktop menus, enabled for this user.

## First failed transition and alternatives

Installed `~/.local/bin/lay-update` resolves into an old development checkout.
Its `@{u}` has no commits ahead, although public stable 1.0.92 exists and the
installed application is 1.0.90. The failure is release discovery, before any
input or model decision. A development branch is not a release authority.

Compared designs (suitability out of 10):

* Keep tracking a development branch, adding a timer: 3/10. It preserves the
  demonstrated false-current result and can install unpublished development.
* Discover stable releases but run the full initial installer: 6/10. Viable for
  an attended fresh install, but repeats privileged dependencies, input access,
  IBus registration and legacy cleanup on every background update.
* Stable release discovery, an owned source cache, and a restricted mode in the
  existing installer: 9/10, selected. No second installation owner, no updates
  to a user's working tree, no background sudo, no repeated input setup.

GitHub's latest stable public release is the version authority. Fetch the exact
validated stable tag into a marked updater-owned checkout only when applying.
The installed updater is a regular file under `~/.local/lib/lay`, independent
of any development checkout. Network/API/tag failures are errors, never current.
An installed version newer than stable is retained; automatic downgrade is
forbidden. `--source-only` remains an explicitly requested developer operation.

The systemd user timer is the single auto-update state. Both frontends call the
same installed updater to observe/enable/disable it. No Rust config field or
input-service restart belongs to this switch. The timer invokes the same updater
and lock as the manual action; there is no second download/install pipeline.
Initial installation leaves the choice off; this user explicitly enables it.

## Consequence analysis before production edits

Candidate/lattice retention, rank and false authority: no input-core change.
Release authority changes from arbitrary Git upstream to public stable metadata;
the tag must validate before fetching/executing its installer.

Latency/CPU/RSS/allocation: menu state reads and writes must finish quickly;
GNOME uses asynchronous subprocesses. Builds run in a low-priority bounded user
service and Cargo's existing disk guard; they never run in a menu callback.
Background work can still contend for disk/CPU, so use a long interval, randomized
delay and a shared nonblocking lock. No speed claim follows from source tests.

Cache identity/invalidation: exactly one marked source cache, fetched by tag;
refuse a pre-existing unmarked or modified tree rather than overwriting it.
No user's repository is stashed/reset. Release metadata is not cached as current
after a network error. A successful application records the exact installed tag.

Package/delta reloads: retain the existing verified model-package installers.
The update mode skips initial setup, legacy learning/cache rebuilds and IBus
registration. Binaries use the existing temporary-file/rename installer. No
new package format, fallback or model authority is introduced.

Learning/feedback: preserve personal corrections, learning journals and config.
Never regenerate legacy live memory as an updater prerequisite.

Concurrency/staleness: one apply lock covers manual and automatic installation.
UI writes are serialized while pending; opening menus re-reads the timer state.
A disabled timer stops future scheduling, not an already running installation.
Disabling must not kill a binary replacement halfway through.

Failure/rollback: discovery/build failures leave installed files untouched.
Existing installer is not a full multi-file transaction; an installation I/O
failure may leave mixed binaries and must remain an error for retry, not PASS.
Retain the previous source tag for diagnosis. User can disable the timer and
perform an attended retry. Do not add an unproven automatic rollback framework.

IME/daemon compatibility: settings toggle never restarts input. Update-mode
installation neither restarts global IBus nor changes input sources, XML,
backend/config or compositor rules. Existing application refresh happens after
successful installation, preserving whether the daemon was running. A running
IBus engine may keep its old mapped executable until its natural lifecycle;
report that distinction rather than forcibly replacing the user's input session.

Maintenance: reuse `update.sh`, `install.sh`, the existing tray adapters, and two
systemd unit files. Remove the implicit development-upstream release discovery;
keep explicit `--source-only` isolated. No scheduler inside either tray.

## Rate-limit repair — 2026-11-10

The official default API can exhaust GitHub's anonymous request allowance and
return403 while the release website remains available. After403/429 only,
`update.sh` may resolve the same repository's official HTTPS `/releases/latest`
redirect with HEAD. Accept only the exact repository's `/releases/tag/vX.Y.Z`
URL, preserving the existing exact-tag fetch, source-version comparison and
no-downgrade checks. A custom API, another host/repository, an unresolved URL,
prerelease-shaped version or unavailable fallback never becomes a current
release result. Display the discovery source actually used. No authentication,
HTML scraper, persistent cache or second installer is added.

Decision: [2026-11-10-stable-update-rate-limit.json](decisions/2026-11-10-stable-update-rate-limit.json).
The preflight and independently verified installed-script discovery are in
[fragment124-update-rate-limit-2026-11-10.md](../development/fragment124-update-rate-limit-2026-11-10.md).
The controlled updater/installer regressions pass37/37. Release build and
publication evidence are tracked separately in [1.0.125 notes](../release-1.0.125.md).
No IME/correction/desktop-field authority changes in this repair.

Stable125 publication completed2026-11-10T10:09:02Z after allfour public code
CI jobs passed. Both actual installed updater entrypoints discover125 with
exit0: primary123->125 in0.592s, KDE124->125 in0.682s; apply=false. The root
updater bytes match the reviewed/published script. Latest API and the official
website agree. [Publication receipt](../development/evidence/release-1.0.125-publication.json).

## Proof plan and boundaries

Remote isolated executable updater tests cover latest-stable discovery from an
old tracking branch, unavailable/malformed API, exact-tag apply, no downgrade,
dirty/unowned source refusal, lock contention, menu quoting, timer controls and
unattended invocation. Installer tests verify update-mode skips input setup and
privileged initial-only actions. Frontend tests cover real switch adapters and
errors; source contracts alone do not establish physical menu acceptance.

After source checks: verify the actual installed symlink target, actual stable
release discovery, timer enabled/active state and both installed frontend files.
Record installed bytes separately from a loaded extension or running IME. The
previous 432 native-input receipt remains historical; no input-route change
requires repeating that matrix for this menu feature.

## Measured source evidence

Remote source checks on 2026-10-19: 36 updater/installer/input-access tests,
15 architecture controls, 6 hint lifecycle controls and 18 tray contract tests
passed. GJS executed the actual asynchronous adapter and the cached-loader
regression; neither was skipped. Shell syntax, scoped canon
against b72c50aac6454ec1cc3d30c9bb8f69e0e3332885, extension archive membership/
bytes and systemd directives passed. Unit validation used the source executable
in isolation; actual installed `%h` resolution is a separate installation gate.
The first unit check caught an unsupported directive; `ConditionFileIsExecutable`
passed the repeated check. No input runtime authority changed in these checks.

Receipt: `tech_debt/evidence/stable-auto-update-source-20261019.json`.
Detailed local evidence: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/stable-auto-update-checks-four/`.
Release build and installed-menu/timer evidence are recorded separately under
`tech_debt/evidence/stable-auto-update-install-20261019.json` when performed.
No fresh physical input, GNOME/KDE rendering or latency claim follows from these
source checks. The accepted browser 150/10 + 150/10 matrix belongs to KDE only.

Installed discovery bootstrap at 2026-10-19T14:58Z: the regular installed updater
correctly reported installed 1.0.90, public stable 1.0.92, and an available
update. The timer remained disabled; this check performed no build or input
restart. The prior development-upstream false-current result was eliminated.

Installation exposed a second, independent failure at 2026-10-19T15:06Z:
GNOME retained a pre-1.0.92 entrypoint in memory. It staged four modules but
omitted the new hint module, so the implementation import failed and no Lay
DBus endpoint existed. The old verification script reported OK from file
equality alone. Keep one hint implementation: the existing staged support
module copies the missing dependency into the current per-enable directory,
then imports that fresh URI. No desktop or global IBus restart is required.
The regression verifies same-generation identity and next-generation freshness.
Runtime verification now waits for asynchronous loading and rejects missing or
stale endpoints. Controlled missing/stale endpoint tests catch the former false
PASS. After installing this fix, the real local GNOME endpoint returned 1.0.93.

Installed verification before publication: all ten installed binary hashes match
the guarded remote 1.0.93 build; installed updater is the regular libexec owner;
installed extension files match source and its loaded endpoint returns 1.0.93.
The actual off/on commands succeed. The timer is enabled and active, with next
run 2026-10-19 21:02:46 EEST. The global IME process remains PID 1166531.
At this point public stable is still 1.0.92, so discovery correctly reports the
installed version as newer. Publication and a real equal-version service run
are verified afterward; their final receipt updates the installation evidence.

Post-publication verification at 2026-10-19T15:19:16Z: public stable tag
`v1.0.93` resolves to `a59bdab4c11507d861ae6f71d0e5314c698d7c22` and was
published at 15:18:29Z. The actual installed `lay-update --check` reports
installed 1.0.93 and stable 1.0.93 with exit status 0. One actual run of the
installed `lay-auto-update.service` completes with `Result=success` and
`ExecMainStatus=0`; its journal records the same equal-version result. The timer
remains enabled. This proves installed stable discovery and the service's
no-update path; applying a future newer stable release remains untested. The
global IME process is unchanged, and no fresh native-input result is implied.
Final receipt: `tech_debt/evidence/stable-auto-update-install-20261019.json`.

## Build memory budget —2026-10-26

The installed automatic updater started a96->97 source build at13:10:16UTC.
At14:30UTC it still held the update lock: current cgroup memory3.30GB,
MemoryHigh3GiB,MemoryMax4GiB,swap256MiB,1CPU/oneCargo job. The soft threshold
had generated4,894,256 high events, with about28% memory-full pressure; actual
rustc RSS3.245GB exceeded the threshold while hard budget was still available.
This is measured early reclaim, not proof of inadequate whole-host RAM.

A runtime-only adjustment on that exact updater unit raised the soft threshold
to its existing4GiB hard cap. The service was not restarted; no manual binary
installation or IME restart was requested. CPU quota, hard memory and swap caps
stayed unchanged. Afterward memory-full avg10 dropped to0.07%, userCPU advanced
about60seconds and current memory fell below3GiB. Build/install completion is
a separate pending check; do not infer success from the pressure improvement.
Exact before/after receipt:
`/home/ubu/.cache/lay/development/release-1.0.99-20261026/updater-memory-runtime-adjustment.json`.

The source unit removes the earlier3GiB soft threshold and preserves the4GiB
hard cap,256MiB swap,1CPU,Nice/IO priority and one Cargo/Rayon job. This changes
only the updater build resource policy, not text ownership/delivery or models.
The regression rejects a soft threshold below the unchanged hard budget; all9
auto-update tests pass. systemd user verification exits0; an unrelated existing
spice-vdagent unit warning is retained rather than changing that service.
This new policy applies when the new unit is installed; it is not a general
bootstrap repair for every already-running old updater on other machines.


### Measured compiler budget follow-up —2026-10-26

The final1.0.99 source was recompiled after inventorying and removing only its
disposable private package release cache. Dependencies stayed warm; all10
retained final binaries were preserved before cleanup. The actual cgroup used
oneCPU,4GiB hard/soft RAM and256MiB swap. Compilation completed in509.595s,
peak3,803,045,888bytes, with zero high/max/OOM events and zero memory pressure.
All10 new executable hashes equal the retained final-build artifacts; source
closure5e1e44cd7964c6970b4e9f352dbb974920188dc6a77da9d20e414302c5c3382f
remained unchanged. The earlier0.315s cached run is explicitly not accepted as
compiler-budget evidence. Raw receipt:
`/home/e/projects/lay-development-runner/kde-install-control-20261020/release99-updater-budget-clean-build/result.json`;
compact evidence: `tech_debt/evidence/release-1.0.99-verification.json`.
This proves the measured warm-dependency compiler phase fits its existing hard
budget. It does not prove a fresh dependency build, automatic installation,
or physical-client acceptance. Local GNOME was not manually installed/restarted.

The user separately dedicated the remote development host to programming/tests.
Future normal remote jobs use all20CPU and up to28GiB, without an early24GiB
soft threshold, leaving about3GiB for KDE/kernel/SSH. This is a developer-host
policy, not a shipped updater budget increase or a local GNOME policy change.

## 1.0.166 — scope of the activation check

A simulated interruption after handoff left no engine and an XKB layout.
On 1.0.165 both repair and check accepted it, as they did a deliberate stop.
The normal owner now records just the prior Lay engine under a hash of the
login, displays, bus and profile. It may retry that selection only while
the observed layout matches the existing same-language fallback. A different
engine takes precedence. The read-only check never selects an engine.
No typed data is retained. The transfer marker is separate from the
installation receipt because same-version runtime repairs skip installation.

The Mini regression set also covers the configured L1.1 endpoint, missing
systemd definitions, an already replaced learner, interrupted binary promotion,
helper integrity, model and index integrity, offline linked packages,
directory collisions and partial diagnostic provisioning. See the [decision](decisions/2026-12-15-release-166.json).
Evidence under ~/.cache/lay/development/releases-166-171-20261215/166/
separates simulated owner failures, isolated Plasma and release checks.
The unchanged editor and correction routes receive no new field acceptance.

The first 166 review identified two failure windows. The previous updater
must already know how to identify a provisional binary when the move fails.
Stage its compatible verifier before that move. A failed process retirement
does not preserve permission to restore a language if the original selection
was already confirmed. Keep the preceding diagnostic resources available
until the replacement bundle and link have all been published. The empty
model directory variable selects the same default in the installer and verifier.
These are completion conditions for this batch, not extra defects in the count.

## 1.0.167 — interrupted transport and retry identity

Discovery must finish reading the API response within the retry policy. A
short read after headers belongs to the same attempt. An unreachable Git
origin and a confirmed connection reset with a truncated pack can use the
existing verified official archive. An isolated index failure, TLS error,
missing tag or bad manifest still fails closed. The connection reset and
early EOF sequence came from the Mini update service log on December 14.

The private cache uses the release repository's object format from its first
fetch. Verify working files including executable bits even when Git normally
ignores them. Compare an active managed checkout with the recorded commit
before reporting success. Verify the proposed version before changing files
behind installed launchers. A previously completed release pins its commit
on repair. An older response cannot displace a newer pending installation.
The session identity includes custom profiles. A different profile cannot
take over an interrupted desktop activation even on a later release.
Direct XRDP installations without a source receipt require live verification.

The release fixtures use private Git origins, HTTP responses, service
stand-ins and isolated desktop activation. No changes to gesture, composition
or delivery. See the [decision](decisions/2026-12-15-release-167.json).
The reproducible test identities, first-failure output and checks are kept
under ~/.cache/lay/development/releases-166-171-20261215/167/.

## 2026-12-15 · 1.0.169 dedicated XRDP installation

The private Mini fixtures reproduced ten failures in the original XRDP installer. All ten pass after the change. Verify manual activation against the same foreground terminal, login and private bus. Preserve model and data paths. Require consecutive readiness on the same pair and verify both services again after reading the engine. A rollback must stop only a replacement whose identity is known and avoid language commands in a different session.

This evidence covers packaging, process ownership and deterministic service transitions. It does not certify a live desktop. Require a private Plasma X11 installation and rollback with the candidate binaries. No changes to typing, autocorrection, IME integration, gesture processing or text delivery.

[Decision](decisions/2026-12-15-release-169.json). The original failures and passing cases are in before.log and after.log under ~/.cache/lay/development/releases-166-171-20261215/169/. Full build, desktop and publication results are recorded separately there.

## 2026-12-15 · 1.0.170 Plasma tray health

Ten regressions on the old tray became ten passing cases on the Mini. Handle corrupt settings and history, bound the visible label, and detect profile changes both before writing and before replacement. The last identity check does not serialize a writer that replaces a file at the same instant. Check the controller response and surface immediately failed settings launches.

These controlled tests use an isolated Qt display and child process fixtures. Require the actual settings window and an installed-version status read in private Plasma. No processing of letters, modifiers, suggestions or text mutations changed.

[Decision](decisions/2026-12-15-release-170.json). The original failures and passing cases are in before.log and after.log under ~/.cache/lay/development/releases-166-171-20261215/170/. Full build, desktop and publication results are recorded separately there.

## 2026-12-15 · 1.0.171 input access installation and diagnostics

On the private Mini worker all six input-access installer cases and four device diagnostic cases failed with the earlier helpers and passed with the patch. The sandbox uses its own device nodes and substitutes administrative commands. Source and target preflight, failure of the second install, desktop selection, malformed replies and recovery messages remain independently observable. No change to logind policy, device permissions or run-time event acquisition.

The X11 probe is checked separately in a private Plasma instance. It cannot certify Wayland event handling. Issue 83 remains open. On the separate GNOME 50.1 Wayland fixture with 1.0.166, both GTK backends received two left Shift pairs while focus stayed in the test field. The daemon had no keyboard device. Automatic Space corrected the word with Lay active. An isolated double Space test with automatic replacements disabled left both spaces. No change to gesture authority. The synthetic input receipt is in ~/.cache/lay/development/releases-166-171-20261215/rdp83/confirmed.txt.

[Decision](decisions/2026-12-15-release-171.json). The original failures and passing cases are in before.log and after.log under ~/.cache/lay/development/releases-166-171-20261215/171/. Full build, desktop and publication results are recorded separately there.

## 2026-12-15 · Shared installation and separate desktop activation

[Decision](decisions/2026-12-15-xrdp-local-update.json). Integration preflight for
a dedicated Plasma X11 login on Mini at 967458ec9e197bca36d2621266bdf367c00d4aef.
One user, two buses, one installation. In the reported incident the shared
1.0.171 files matched their manifests. The last completed receipt was 1.0.164.
The pending desktop hash matched the locked local GNOME session. In the XRDP
login a verified daemon was current, and the IME still mapped the old deleted
executable. The menu asked for a build before rejecting the login. During
scoped recovery the new IME acquired its bus name but IBus had no selected
engine. The original lay-ime-us was restored and rechecked on the same bus.

Only update.sh, scripts/compat/lay_xrdp_refresh.py and the corresponding
tests/test_update_menu.py and tests/test_xrdp_install.py are in implementation
scope. Keep the existing cancel, read-only check, updater lock, manifests,
immutable tag and commit, same-profile service inspection, focus and idle
guards. No changes to the launcher environment, GNOME extension, input
drivers or text routes. The updater is outside the typing path. The candidate
lattice, ranking, feedback, package and delta loading and per-key latency,
allocation and RSS budgets are unchanged. Extra source and bus checks run
only during maintenance. Retain the existing bounded waits.

The old refusal protects other profiles but leaves the local processes stale.
A lock preflight alone cannot cover a screen that locks during a build.
Per-desktop copies of the release record require invalidation on every
installation and a migration for this exact legacy case. Instead, use the
existing session-only route for a verified current release on a separate
dedicated desktop. Do not fetch, change the checkout, publish a receipt,
clear a foreign retry or silently certify a failing desktop. A future release,
changed source, failed verification or changed owner invalidates the narrow
recovery. Retain ordinary refusal for a different version or profile.
Changing an IBus selection can affect the wrong user during a race. Keep the
existing verified KWin and private bus identities, check idle input, transfer
only an active Lay engine to its matching XKB language and confirm the same
engine and pair on return. Do not touch the keyboard during a status check.

Acceptance requires every selected regression and the affected installer,
runtime and menu suites. Check both recovery and refusal, exact record bytes,
no mutation on check or cancellation, and the original owner's later retry.
Keep the installed and private evidence distinct. Revert the two script
changes together if identity or language preservation fails. No new
persistent state to retire. A source change does not certify physical input.

Evidence from the Mini, 2026-12-15. The initial seven tests against 967458ec
reported seven assertion failures in six test methods, including both US
and RU subtests. The busy-input control already passed. The first private
KWin/X11 run exposed an additional failure. Once XKB took the field,
InputState could no longer validate the retired Lay context. Recheck idle
state before transfer, then verify the temporary engine, login, pair and
unique bus owner without asking for the inactive field token. Respect an
intervening user selection. Do not let a missing member invoke the full
installer during an unrelated desktop's pending activation.

The final menu handles an exact current desktop-phase retry from another
login only in a dedicated XRDP interactive or read-only check, with a
verified managed Git checkout. An offline archive remains outside this
exception. The installed refresh helper must match its own manifest.
Revalidate the pending identity, receipt, launcher, origin, checkout and
files after confirmation. The original owner retains exclusive completion
authority. Existing-only recovery rejects an incomplete pair.

All 14 focused checks and all 369 checks in the isolated installer, tray,
settings, runtime and update suites passed. In private Plasma, the installed
helper replaced only the stale engine twice. The original lay-ime-ru and
lay-ime-us each survived, with the same daemon, KWin, profile and IBus.
The fixture substitutes login/session unit management with isolated child
processes. It uses real KWin, Xorg, Konsole, IBus and Lay binaries. No field
input or physical gesture claim. There is no change to dispatch, key
handling, text or layout policy during normal typing. No release gate or
new release claimed. Technical evidence and logs are retained under
~/.cache/lay/development/cross-session-171-1797320675569/.

### Update terminal output accepted on 2026-12-15

Keep the installed version, stable version and release source in the menu's
terminal. For each process that the verifier actually checked, show its name,
PID and the result of comparing the running executable to the installed file.
Keep the final outcome visible until Enter. Report only the services in the
current scope. An XRDP session can confirm its own daemon and IME while another
desktop's activation is outstanding. Do not hide pending work or report a
successful file comparison for an absent or unverified process.

## 2026-12-16 · A newer tag during another login's desktop step

[Decision](decisions/2026-12-16-xrdp-newer-release.json). On Mini the
1.0.172 menu script (a1edf700) and 1.0.171 files passed manifest checks.
The stable tag resolved to f3f78a49. The updater checkout was still
967458ec. The pending desktop hash 7556bf54 matched the locked local GNOME
login. The active XRDP login had a different hash, 202557d4. The newer
version skipped same-version recovery and hit the endpoint refusal before
checkout. The simultaneous t480 build has a separate home and update lock.

Integration scope starts from clean f3f78a493924c63782def1b4a7d0052b791b443c.
Only update.sh and tests/test_update_menu.py may change behaviour or tests.
Keep the installer, GNOME runtime, all field, focus, layout, input and
delivery routes untouched. Preserve flags, manifests, last completed
release, tag and commit checks, no unattended takeover and no global IBus
restart. A later interactive XRDP install must leave the original login's
activation pending even when interrupted. Start with a two-tag regression
and test the retry, rejection and original owner paths before applying.

### Release build visibility and dedicated worker entry

[Build decision](decisions/2026-12-16-release-build-progress.json).
The reported t480 menu showed no change for 582 seconds during compilation.
The actual build finished successfully and the four owners matched 1.0.172.
Five previous warm release builds had a median of 756 seconds. The console
received two Cargo lines and no intervening progress. On the separate Mini
a dedicated profile requested without the resource scope failed before
compilation with profile_requires_scope. Extend the maintenance scope above
only to scripts/build-release-binaries.sh and tests/test_public_release_build.py.
Keep Cargo options, executable list, guard limits, activation, rollback and
cancellation. No polling of terminals or user input. The two independent
tests use a quiet compiler fixture and a dedicated guard refusal.

### Verification on two desktops

The unmodified updater reproduced the exact refusal on both new-tag
positive fixtures. The existing same-version test had missed the transition
from 1.0.171 to 1.0.172. The new `test_xrdp_new_tag_*` cases now cover a
later tag, installation failure followed by tray failure, pinned resume in
the same login, denial from a different login, and original owner recovery.
The previous receipt stays intact. The existing desktop lock, unverified
pair, damaged files, canceled prompt, profile and timer controls remain.
In the updater, runtime, installer and auto-update modules 201 tests passed.

The first live attempt used the reviewed candidate update.sh on Mini and
the official stable tag. The compiler guard refused the explicit developer
profile outside a scope. The install phase and original pending endpoint
survived. The guarded 20-job release build finished in 219 seconds. A retry
from its own Konsole terminal reused that build in 0.08 seconds. The
1.0.172 installer supplied the stock 1.0.172 menu. Its own check in c1
verified both executables after activation. The Russian IBus mode and both
IBus service PIDs were preserved. The locked GNOME desktop still has to
activate the new files and verify its own processes. The previous successful
shared receipt remains 1.0.164 until that happens. A later upgrade through
the stock 1.0.172 script can still encounter the former refusal while that
activation is outstanding. This patch is a candidate for the next batch.

The quiet compiler and explicit dedicated profile tests failed before the
builder fix. All 16 public build cases passed with the candidate, including
a timeout in the middle of a line, compiler failure, log failure, a busy
guard and cancellation. The dedicated scope owns only the compiler command.
The public compiler options and ordinary workstation jobs limit are unchanged.

Evidence on t480 under
`~/.cache/lay/development/xrdp-upgrade-173-20261216/` includes
`t480-check.log`, `t480-phases.json`, `t480-timings.json`, `red.log`,
`guarded.log`, `build-red.log`, `build-red2.log`, `build-complete.log`,
`apply.log`, `guarded-build172.log`, `finish.log` and `mini-after.log`.
These are maintenance results only. There was no change to the input paths.

The separate private candidate build on Mini entered the dedicated scope
with 20 jobs, printed seven elapsed-time updates, and finished in 223
seconds with zero compiler warnings. See `verified-build/real-build.log`
and `verified-build/state/lay/build-release-UZXEkNrN.log` in the same
evidence directory. The diagnostic transcript contains no added progress
lines. ShellCheck 0.11.0 found two pre-existing notes on update.sh lines
65 and 177, identical to the tagged source, and none on the builder.

## TD-245 · cross-login recovery before checkout

On Mini desktop c1 the shipped updater and the script in the managed checkout
both had SHA-256 4142e9792471bc8596b6c58095f52f8b6121c2a61b33a0a35fe7512ebbfb65b2.
The tray was using the dedicated profile. Its environment lacked XRDP_SESSION.
The transient units still identified c1. The pending desktop was 1.0.173
on another login. Both files on disk passed manifest checks as 1.0.173.
Both executables loaded in c1 reported 1.0.172 and pointed at deleted files.
The installed xrdp-check returned 75 for lay-xrdp-c1-daemon.service.
Discovery of 1.0.174 and the pre-existing same-version check missed this
combination. A declined interactive request in c1 left both PIDs, the managed
source commit, updater and receipts unchanged.

A confirmed newer-tag interactive request can attempt the existing verified
pair recovery once before switching the managed checkout. Only a temporary
runtime check failure qualifies. Recheck source pin and helper manifests.
Use the pinned --existing path, check the unchanged desktop receipt and require
the loaded pair to match the installed version again. Only then may the
existing installer stage the next release and verify all owners. Never write
a completion receipt on behalf of the other login. An unavailable, foreign or
busy pair still blocks progress. Timer, decline and check-only do not repair
during this transition.

The two-tag regressions exercise the updater shell and a local repository
with substitute services and installation. Include an absent XRDP_SESSION,
the earlier version still in memory, a non-temporary verifier error, failed
repair, unchanged stale processes and a changed pending owner. The public
installer issue suite runs them in CI. Keep discovery and successful activation
as separate results in release evidence.

[Decision](decisions/2026-12-20-xrdp-stale-active-upgrade.json).
The current red fixture reproduced both failures, the new-tag group passed
5/5 after the fix. See /home/ubu/.cache/lay/development/td245-20261220-TNRG3GkH/user-c1-before
and /home/ubu/.cache/lay/development/td245-20261220-TNRG3GkH/evidence/{red,green}.log.
The running desktop was verified read-only. Installation is unconfirmed.

### TD-245 · release coverage across logins

Discovery can succeed while the first interactive upgrade fails. The files
in a shared home can change independently of either graphical session.
`scripts/check-lay-changed.sh --release` includes the XRDP transition even
on a clean tree. With installer changes, the full public installer suite
already runs those tests. Otherwise the release explicitly selects five
named cases. A missing or failing named case fails that path. The test
fixtures use local tags and simulated service control. They do not prove
that a particular desktop loaded the new processes. See the [release
checklist](../../DEVELOPMENT.md#release-checklist) and [decision](decisions/2026-12-20-desktop-upgrade-regression-and-launchers.json).

The user-facing error was reproduced in Plasma c1. A fixed updater
downloaded after the old menu has already stopped cannot change that
invocation. A one-time launch of the corrected updater in the same terminal
is needed for installations still running the older update script. Verify
the active session and the helper manifest before refreshing any process.

## TD-516 · Проверка компилятора до побочных действий

Кандидат 1.0.183 требует Rust 1.89. В контрольном обновлении с 1.0.182 при Rust
1.88 сборка отказывала после записи файлов служб. В свежей установке раньше
сборки запускалась настройка доступа к устройствам ввода. Проверка должна
завершаться до этих шагов и разрешения пакета модели.

Минимум читается из раздела package в Cargo.toml. Выбор цепочки остаётся
в scripts/cargo-guard.sh, включая LAY_RUST_TOOLCHAIN. Режим --rustc-version
проверяет вызов Cargo с той же цепочкой и выбор компилятора, в том числе
RUSTC и CARGO_BUILD_RUSTC. Он не меняет политику установки rustup. Один
rustc может игнорировать +имя при --version, если запускается напрямую.
Успех предварительной проверки не удостоверяет пользовательские обёртки,
файлы конфигурации Cargo или результат последующей сборки.

До вызова install.sh ранее установленный обновлятор вправе получить исходники
и записать pending-release. Новая проверка не удаляет этот признак. В случае
ошибки сохраняется штатный повтор запуска. Отдельная проверка восстановит
последовательность для Git и архива на имитаторе без доступа к рабочему столу.

### Проверка TD-516 в R762

Пройдены 18 проверок установки и выбора компилятора. Отдельно воспроизвели
шесть проверок Git, архива и удалённого источника и две проверки выбора
цепочки. При старом компиляторе обновляется исходная копия, повтор установки
остаётся возможен, байты установленных программ и службы не затронуты.
При повторе с 1.89.0 процесс дошёл до имитатора сборщика. Это граница проверки
перехода. Фактическая компиляция проверена отдельно на Mini в двух профилях.
Свидетельства — `td500/resume27/z739/inst762.log` и `recheck762.json`.

## TD-320 · Файлы запущенных служб XRDP при поиске обновлений

На Mini после установки файлов 1.0.182 демон обычного рабочего стола уже
совпадал с ними. В двух сеансах XRDP обе службы оставались на 1.0.178.
[Наблюдения](../development/remote-input-183.md#td320) и [TD-245](#td-245--cross-login-recovery-before-checkout)
разделяют обнаружение выпуска и завершение активации её владельцем.

При ручном поиске обновлений уточнение выводится отдельно от версии
установленных файлов. В ходе штатного identify проверяются только группы
lay-xrdp текущего пользователя в app.slice. Два совпадающих наблюдения
должны подтвердить принадлежность процесса точной группе и удалённый
исполняемый файл на месте одноимённого установленного файла. Во время
замены ведомости наблюдение недействительно. Сообщение даёт число
затронутых сеансов, демонов и IME. Отсутствие сообщения не доказывает
готовность служб. Номер прежнего выпуска из inode не выводится.

Чужой pending допустим и при полностью обновлённой паре. Его нельзя
использовать как признак старого процесса. Полная проверка xrdp-check
для нового тега требует действующего владельца и согласия на переход.
Пассивная диагностика не обращается к шине, не считывает окружение других
процессов и не меняет подтверждение, код завершения, активацию или таймер.
Если изменится размещение служб, проверить область наблюдения заново.
[Решение](decisions/2026-12-28-xrdp-discovery-loaded-files.json).

В изолированной проверке Mini от 41b0618c подтверждены два исходных
пропуска. Ещё два контроля отвергли первую правку при исчезновении одного
из PID и при перезаписи той же ведомости. После уточнения прошли 24 из 24
проверок обновлятора и верификатора с временными версиями и сеансами.
Снимки процессов и службы здесь моделировались. Реальная активация в двух
рабочих сеансах и завершение старого pending остаются отдельной проверкой.
Квитанции в закрытом каталоге ~/Документы/Lay/TD-очередь-20261228/320/proof4
с файлами red.json, v1.json, green.json и status.sha256.

## TD-606…609 · Границы проверки и повторного запуска

При обнаружении версии каждая из двух ведомостей должна читаться целиком.
Если одна не читается, её нельзя использовать даже частично. Сверка суммы
CLI или совпадение проверенных версий демона и IME остаются обязательными.
Временная ведомость по-прежнему мешает подтвердить завершение установки.
Так продолжается путь TD-587, который открывает проверку при единственной
временной ведомости. [Решение TD-606](decisions/2026-12-29-independent-release-inventories.json).

Проверка L2 сопоставляет точные имена модели и индекса с настройками
установщика, затем проверяет контрольные суммы. Пользовательские имена
и исключение индекса следует передавать при установке и проверке одинаково.
При изменении штатных имён в установщике нужно обновить значения
в проверяющем модуле и тесте. Содержимое модели и правила выбора подсказок
не меняются. [Решение TD-607](decisions/2026-12-29-model-component-identity.json).

Перед каждой попыткой перезапуска L3 проверяется наличие демона. Иначе
повторный restart мог вернуть остановленную службу через Wants.
Между последним наблюдением и командой всё ещё возможна остановка.
[Решение TD-608](decisions/2026-12-29-learner-retry-ownership.json).

Возврат языка после прерванной передачи IME допускает старые написания
локального экрана X11 `:N` и `:N.0`, а также буквальный штатный путь
конфигурации и его отсутствие. Проверяются не более четырёх имён записи.
Сеанс, адрес шины и Wayland должны совпадать. Если найдены две записи,
проверка останавливается без выбора языка. Другой выбор пользователя
остаётся в силе. Явно пустой путь теперь получает отдельное имя записи.
Старая версия кодировала его так же, как отсутствие настройки, поэтому
различить эти два вида старых записей невозможно.
[Решение TD-609](decisions/2026-12-29-ime-recovery-endpoint.json).

На 7a29789d все девять новых тестов воспроизвели исходные отказы. После
исправлений прошли 42 теста проверяющего модуля. На дереве 30f26720
с исправлениями дополнительно прошли шесть проверок меню, одна проверка
расширения и отдельная проверка двух направлений повреждения ведомостей
через локальный update.sh. Использованы временные файлы и подмены служб.
Рабочие службы, графические сеансы, реальные модели и физический ввод этими
результатами не подтверждены. Право на изменение текста и выбор движка
не менялось. Закрытые квитанции находятся в
`~/Документы/Lay/TD-очередь-20261228/release187/set-a`, в каталогах
`evidence/final`, `compat/probe2` и `formal`.

## TD-611 · Владелец команды управления в одном сеансе

Перед передачей PID контроллеру и остановкой IME или трея сверять действующий
профиль тем же способом, что при проверке установленной службы. Совпадения
дисплея и шины для другого профиля недостаточно. Команда останавливается
с сообщением о занятом сеансе. Иной рабочий стол по-прежнему пропускается,
а диагностический отчёт показывает различие профилей без раскрытия пути.

На дереве db769cb5 все три действия принимали другой профиль. После изменения
прошли 12 проверок отчёта и 5 проверок обновлятора с временным треем и
записями разных профилей. Для отрицательной проверки использованы подмены
PID и отправки сигнала. Изменений рабочего окружения и подтверждения запуска
реальной службы нет. [Решение TD-611](decisions/2026-12-29-command-profile-owner.json).
Закрытые протоколы — ~/Документы/Lay/TD-очередь-20261228/release187/extra-a/receipts/
с файлами 611-red.log, 611-green.log и 611-menu.log.

## TD-619…622 · Управление каналом и языком

Управляющий скрипт может повторно запускаться из панели, после изменения
режима или обновления. Проверены четыре независимые причины неправильного
переключения до начала рабочего ввода.

* [TD-619](decisions/2026-12-29-daemon-command-status.json). Ошибка менеджера,
  переходное состояние и отказ остановки больше не означают, что демон
  отключён и надо выключить IME. Для перехода по ветке отключённого демона
  после кода 3 нужно подтверждение состояния inactive.
* [TD-620](decisions/2026-12-29-profile-backend-spelling.json). При чтении
  профиля сохранять те же режимы, что распознаёт TextBackendPreference.
  В частности, IBUS и input-method означают IME. По умолчанию остаётся
  uinput. Изменения разбора в Rust и в скрипте нужно согласовывать.
* [TD-621](decisions/2026-12-29-same-language-ime-stop.json). При выходе
  из Lay выбрать XKB того же языка и сверить результат перед остановкой.
  Не переключать уже выбранный посторонний движок. Если IBus недоступен,
  продолжать только при отсутствии работающего движка Lay.
* [TD-622](decisions/2026-12-29-session-enumeration-before-handoff.json).
  Неудачный поиск процессов или отказ в подтверждении владельца должны
  остановить процедуру до первой команды выбора. Реальное отсутствие
  кандидатов оставляет прежнюю возможность запуска. Перед остановкой
  сохраняется повторное наблюдение.

На 6f8398f4 зарегистрировано соответственно 5, 8, 6 и 6 исходных
расхождений в подтестах. После правок прошли 19 проверок статуса и управления,
14 проверок запуска IME, 19 полного перезапуска, 12 профиля, 42 сверки
обновления и 5 меню. Это локальные пробы с временными версиями и командами.
Они не подтверждают рабочую шину, аппаратный ввод, текущую установку или
поведение клиента в интервале между проверкой и самой командой. Право
на изменение текста и выбор получателя не расширялись. Закрытые протоколы
хранятся в ~/Документы/Lay/TD-очередь-20261228/release188/set-a/receipts/
в каталогах red, green и check.

### Общий путь к профилю при выборе канала

[Уточнение TD-620 и TD-622](decisions/2026-12-31-controller-profile-path.json)
согласует контроллер с `src/config.rs` и `lay_session.same_profile`. Когда
`LAY_CONFIG_PATH` не задан, они читают `$HOME/.config/lay/config.json` даже
при отдельном `XDG_CONFIG_HOME`. Для профиля в другом каталоге по-прежнему
можно задать `LAY_CONFIG_PATH` явно. Файлы остаются на месте. Перед полным
перезапуском контроллер раскрывает относительный путь в каталоге вызова.
При явно пустом значении команды смены канала и полный перезапуск возвращают
код 75 до изменения службы или раскладки.

На срезе f178f3fc в шести пробах с раздельными каталогами контроллер
выбирал другой режим. В двух пробах пустая строка допускала смену канала.
Все четыре пробы с явно указанным именем файла прошли и до исправления.
После правки прошли 12 из 12 проб и 37 тестов полного перезапуска и запуска
IME. [Регрессия](../../tests/test_full_restart.py) использует временные
профили и заглушки GNOME и Plasma. Полномочия владельцев ввода сохранены.
Рабочие службы, голос, физическую клавиатуру и окна здесь не проверяли.
Закрытые протоколы `before.log`, `after.log` и `tests-green.log` лежат в
`~/Документы/Lay/TD-очередь-20261228/команда-L23-20261230/lead/rc/td620-path/diag/`.
