### 2026-12-17 · P58 verdict · Short pairs and Plasma gesture receipts

Source f92f23ba plus the P44–58 scope. On Mini the new callbacks in
P58 pass both ordering regressions. Independent follow-up review 10/10
for the two P57 findings only. Active-word 14/14, focused IME 92/92.
Development check 3717/3717 in 544.9 seconds,
/home/ubu/.cache/lay/development/run-o0ebhy72/RESULT.json.
Private engine d2347f31eb388fd23bf5ab82b70f8571a6c1974b2ce27258430eb599c48a85a6.
P58 stock repeat refuses an unobserved result, with no second executor.
Source receipts active58.log and target58.log in
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216/ and the local source-58 copy in
/home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/.

SPC02 96/96 including all 12 chrome yt inputs. DS04 fresh Firefox 6/8,
Chrome 8/8. First return 16/16, two Firefox repeat failures after првиет.
The duplicate prevention change does not force the client to report
the new value. DS05 with fragments 10/10 per browser. DS05 without
fragments in Firefox 3/4, one repeat failure in textarea. DS01 and TAB01
pass in both s58a0 and s58f. s58auxf 6/0/2, s58auxc 2/4/2, s58y1 2/1/3,
s58y2 0/2/4 in PASS/FAIL/BLOCKED order. Chrome decoder mismatch retained.
See mixed-s58ngk0-all.json, isolated-ds04-58.json and s58*-strict.json.
Main matrix 300/300 belongs to P57 (matrix300-57.json). No repeat for
P58 since its delta requires a pending spelling change absent from these
300 cases. See runtime-stabilization-2026-09-26.md and
/home/ubu/Документы/Lay/Short-Words-Double-Shift-2026-12-17/index.html.
No production deployment, release gate, publish, or new write authority.

### 2026-12-17 · P58 · ordering controls
P57 300/300 in the original matrix with 150 per browser, including all
115 original XRDP failures. Matrix receipt matrix300-57.json. P58 red58.log
expected one exact spelling commit on early Shift, got none. red58order.log
observed DelegatedExactImeTail while the stock result was pending.
red58stage.log identified a mistaken test assumption about a stale retry.
The callback retires it *before* presentation. Test both steps independently.
Reject the stale/mismatched stamp while queued, assert no deletion or commit
for it at the callback, confirm the new observation and keep the original
for a future deliberate gesture. Native acquisition remains strict.
Mini evidence /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-17 · P57 focused verdict and P58 preflight
/home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/source-57/cand-57/built.sha256
7d47cf458ea97bb60db9112b3bf7f8e2b62de1594e90b0562de56dcffafe09ed
run-q4lu3e40 3717/3717. Isolated DS04 Chrome 8/8, Firefox 6/8 from
2/8. All first returns passed. The two remaining same-length failures lack
a final callback, see P57-firefox-DS04-ssi.json and isolated-ds04-57.json.
SPC02 mixed-s57ngk0-all.json 96/96. s57exf and s57exc both 10/10.
P57 independent review 6/10 found an early retry excluded in stock spelling
presentation and a post-dispatch refusal depending on an optional focus
read. Scope and risk docs/architecture/decisions/2026-12-17-spelling-gesture-receipt-order.json. One current retry only, one
consumption only. Preserve unobserved results as unknown. Do not modify the
stand identity or its frozen test files while the P57 series runs.

### 2026-12-17 · P57 · stock spelling receipt
Mini red57.log original committed ASCII space survived the actual NBSP.
green57.log confirms both turns, mismatched feedback, selected text, prefix
and the revision after changing the field. Extend only the existing
whole-field check with a matching spelling record. A pending edit never
proves a second turn. Missing final text still refuses a repeat.
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-17 · P56 verdict and P57 preflight
P56 /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/source-56/cand-56/built.sha256
IME ffe9f297e5ab08984bdb6bb380f26f0a185bb5773f918c36d224d354c9e0a051.
run-pk3mptrx 3717 checks, active-word 14, target 92. Matrix 300/300
(150 per browser, all 115 historical XRDP failures pass) matrix300.json.
SPC02 mixed-s56ngk0-all.json 96/96. Chrome DS04 independent trials 8/8,
Firefox 2/8, isolated-ds04.json. WezTerm s56wg 8/8 with observed BIN173,
584 engine key events. Separate DS05 s56exf 9/10, s56exc 10/10. Original
DS04 preconditions blocked on both clients. Firefox no-fragment DS05
s56a0 2/4, returning original succeeded in all four but two had no SSI
for the second turn. Do not recover from an unverified output.
P57 scope docs/architecture/decisions/2026-12-17-kde-observed-spelling-space.json. No new file boundary. Authority change
only for the previously verified exact inverse of one corrected field.
Preserve existing case denying a correction feedback with layout inverse.
Specific risk is a suffix accidentally treated as a full word or a repeated
unobserved edit becoming a layout conversion. Require exact cursor, owner
and recorded correction. Keep all other routes intact. Receipt logs
/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs.

### 2026-12-17 · P56 · early and repeated gestures
Mini red56.log 0/2 reproduces early turn DelegatedDaemonBuffer and reused
rebound. green56.log 2/2. Keep the existing native spelling record pending
until confirmed. A repeat gesture in the gap cannot be delegated. A bound
projection becomes irrevocably ineligible on another Reset or transfer.
Tests exercise real factory handoff and a temporarily unavailable snapshot
via the original manual gesture entrypoint. Receipts /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-17 · P55 verdict and P56 preflight
P55 Mini 92 targeted, active-word 14, development 3717 run-b91xhb4y.
IME 8bb1a58ad7e348b98c40ffd47c92d26d00b778c43c78cd740ce393025f742248.
s55a0 two DS05 second turns not confirmed, s55f all six PASS. s55y2 first
DS04 pair restored and then reapplied the correction with Russian input.
The later fresh typing attempt was left unchanged (rank/full_no_apply).
All four original extended trials still BLOCKED in this run. Preserve
that denominator. Isolate each real correction precondition and record
first and second turns without a shared learner as a separate sample.
P55 independent review 7/10, two remaining early/lost receipt cases
docs/architecture/decisions/2026-12-17-pending-native-and-transfer-invalidation.json. Keep P54 initial negative cases and P55 red tests.
Receipt directory /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs. Same preflight scope. No
client acceptance for P56 yet.

### 2026-12-17 · P55 · two failing mechanisms reproduced
red55.log 0/2 with an intervening prefix before the same transferred word,
and a confirmed Chrome edit losing its repeat when the observer releases
the native binding. green55.log 2/2 on those same checks.
Added timeout, identity and extra-revision controls to the same test. The
Chrome receipt retains only the original field identity. No connection or
observer survives solely for the next turn. Recheck an explicit observed
verdict and the exact physical field before using a spelling repeat.
Mini private evidence /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-17 · P54 verdict and P55 preflight
P54 /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/source-54, run-_s434vp9 3717/3717, 92/92 targeted,
active-word 14/14. Mini IME e43c99142ba8fdc352e8e8bc24602ef51b79d3ffdf8f4d8e7f30f294e0eef7b8.
/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s54y2-tray.log
shows first exact native undo, event 256 restore and 257 confirmation,
then 295 changed_correction_field and delegation. Both Chrome textarea
inputs failed on the second gesture. Both rich trials blocked before DS04.
Firefox s54a0 5/6 (iframe-rich second gesture), s54f 6/6. The no-fragment
failure moves with the missing final observation.
P55 independent review 5/10 identified three authority risks and one
censored result. Scope, consequences and checks in docs/architecture/decisions/2026-12-17-closed-gesture-proof-lifetime.json.
Stop any ambiguous spelling gesture before delegation. Do not retain native
subscriptions or make a previous field valid from a matching suffix.
No new output. Roll back P55 as a unit with P54 if the reconstructed
receipt cannot pass. All private fixtures only. Count native checks on the
exact tested candidate separately from source output.

### 2026-12-17 · P54 · red and focused green
Mini private red54.log failed the first NBSP observation. green54.log passed
the first seven cases. Before broad checks expanded the same table with a
foreign lease, an unrelated projection, text to the right and a second
separator. Compare before installing the observed snapshot. A native
closed-word return still needs a same-field post-edit callback to repeat.
Scope includes the kde-chrome component declared by the ADR. No desktop
configuration, input protocol, text writer or service changed.
Evidence directory /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-17 · P53 verdict and P54 · protect the spelling inverse
Mini private P53 IME cb2b6679673ca0d3c51793e3a5e4080fbe3a5b0396fa11fd3ba3b96dae21dd47.
The mixed target53 invocation incorrectly included a trace fixture marked
process-isolated (114/115). target53private.log passed it in a fresh process.
Active-word 14/14 and development run-icybp35h 3716/3716. On s53a0 first
returns now restore original text including the committed-tail NBSP field.
3/4 full DS05, plus DS01 and TAB01. s53f 6/6. P1 second gesture on the
textarea after the matched Reset still lacks a final field witness. The new
engine /9 gets no SSI at all (serial 360-363). Do not publish a guessed field.
s53auxc and s53auxf still have both initial DS04 preconditions blocked.
Keep these. Additional DS04 testing (s53y2 and s53y1) uses the transposition
and deletion cases already named in the checklist. The former shows
Chrome no_proven_delete_backend followed by restore and delegation of the
same user gesture despite an exact current inverse. A partial word remains
after the length-changing edit. The latter shows Firefox Reset and
unconfirmed spelling return independently. Receipts:
/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s53y{1,2}-tray.log
and /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/s53*-strict.json.
P54 on f92f23ba plus P44–53, authorization covers the pending request for
correct Double Shift after autocorrection across these fields. docs/architecture/decisions/2026-12-17-plasma-chrome-spelling-record.json.
The first failed Chrome transition is exclusion of the current spelling inverse
from its existing explicit closed-word observation. A generic daemon edit is
disproved by the live data. Fabricating IBus support or an optimistic result
would bypass the actual native document observation. Preserve existing
correction, candidate/lattice, consent and lifetime. Keep the request gated
by matched field, native observer, actual text, current owner and verifier.
No model dependencies. No per-keystroke read. Remove this extension together
if any new user-visible corruption or stale edit is detected. Measure original
and extra spelling, ownership and raw text, both browsers and three window
modes. Keep previous evidence, GNOME and fragment controls separate.

### 2026-12-16 · P53 matched transfer and negative controls
Mini red53.log retained ASCII for a real factory transfer and first
NBSP observation. green53.log exposed a detached dispatcher reply, so
the fixture now flushes that exact reply through its standard Ping.
green53b.log passed the targeted case, preserving UnknownStart. Keep
the existing 700 ms reset/transfer interval as an upper bound on binding
the stamp. Add an expired transfer, qualify actual Firefox XRDP before
the recorded inverse and reject fallback. Distinguish the already opted-in
projection lifecycle in metadata without recording text. No automatic
or generic manual grant.

### 2026-12-16 · P53 · DS05 committed-tail transfer
Base f92f23ba plus P44–52. Exact preflight docs/architecture/decisions/2026-12-16-plasma-transferred-projection-inverse.json.
See s52a0 and s51a0 above. Hypothesis: the exact requested layout inverse
survives in the existing undo slot while a matched same-field transfer
moves the first complete result to the next owner. Only a verified target
document may reconcile the emitted boundary. Require the current engine,
authenticated context, same epoch, first revision and exact whole field.
A matched Reset may authorize only the already verified recorded inverse.
No earlier model, candidate, lattice, dictionary, policy or Space action changes.
Changing the active-preedit route for clients that deliver an initial empty
callback would bypass their normal document path. Promoting an unknown start
would open independent edits. Reject both. Keep bounded optional provenance
on a live single-word layout inverse only. No polling, second copy of text,
new timeout or new controller. Remove the stamp and its two admission sites
together if a gesture can cross fields, revisions or epochs or if any
invariant regresses. Check s52a0 and s52f counterparts (6 each), complete
previously affected development checks, plus ordinary and five gestures
on the final candidate. Keep both modes, subsequent letter, Tab, empty
and negative controls as separate evidence.

### 2026-12-16 · P52 verdict · separate remaining DS05 outcomes
On f92f23ba plus P44–52, Mini active-word 14/14, focused IME controls 90/90.
Development /home/ubu/.cache/lay/development/run-gyixcr14/RESULT.json passed
3715/3715. Binary c18b7e4237a94c2d2da7e7cd4d60cd7351b289566b059e5b0946d1e78d431ff7,
/home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/source-52/cand-52/built.sha256.
Independent review 9/10. Make the cold first-letter negative control explicit.
DS01 rich restored for both s52a0 and s52f in Mini Plasma X11. TAB01 passed
both. DS05 with fragments 4/4. Without fragments 2/4. Never count them
together with the 300 ordinary checks. See s52{a0,f}-strict.json here.
s52a0 WITNESS 2: committed-tail projection, matched Reset, actual result
observed by sender then transfer of UnknownStart, actual seven chars on
receiver, first gesture refused by context_authority. As in s51a0 WITNESS 3
but with the result observed earlier. WITNESS 4 has the same committed
projection, normal transfer with KnownStart, first full field only on target.
It emits NBSP. Inverse waits for the ASCII suffix. P44 handles the active
composition variant only. Keep both receipts, including the early cases.
Full evidence /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s52a0-tray.log.

### 2026-12-16 · P52 · cold rich entry metadata
P51 on base f92f23ba. Report /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/mixed-s51ngk0-all.json
confirms all 96 SPC02 fields with engine identity, text and mode, including
the sixteen instrumented Kitty Plasma rows s52nkk0 and s52nkk1. Browser
release-to-visible timing on the original phrase is 39.7 ms median and
42.5 ms p95 over eight samples, including the driver's post-release gap.
Not an engine-only timing. DS01 s52ew diagnostic output failed to encode
the wire records (missing import). Corrected s52ewb against the same
engine in /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s52ewb-tray.log. First rich
field gets an empty attribute array for the verified AT-SPI entry from
the same process. Selection count and caret 0, count 1. Its GetCharacterAtOffset
is never reached. Later plain and iframe-rich fields return textbox/div
and LF. Native text and DOM independently show an empty editor with BR.
Hypothesis and source boundary docs/architecture/decisions/2026-12-16-plasma-cold-entry-role-proof.json. Keep the existing 80 ms
deadline. Reject any other scalar and any persistent ambiguity. Do not retry
a negative field result. Roll back the cold metadata recheck if new reads
cross the refusal boundary. The generic report tool does not parse these
private actor receipts, keep its refusal and the matched wire replies.

### 2026-12-16 · P52 discriminating clients
s52emp role 79, same owned rich field, no selection, caret 0. DOM has
a single BR. Native text has one U+000A. Both plain and iframe-rich
give the same description but accept the gesture. Inspect the first
GetAttributes and GetCharacterAtOffset replies from the layout probe,
passively on the isolated private fixture bus only (emptywire52).
s52emp rows 2 and 4 also reproduce the separate committed-tail loss
at Reset as in s51a0 row 3. scripts/lay-diagnose.py does not parse these
receipts. Keep the private reader's immutable actor pins.
SPC02 P51 has 80 verified cases. Both Kitty Plasma drivers additionally
returned eight exact texts each but did not prove the running binary.
Do not include those sixteen. Use the existing GNOME identity check also
for mixed52kdeterm and keep the same launch config and inputs.

### 2026-12-16 · P51 first controls and P52 discriminating observation
Mini private P51, IME a27342f6ebfd4e1b0d320ad4b51ea2f3508b21427e3b4498fa2b424fba03591b
on f92f23ba. run-3ij8rsnm passed all 3714 development checks. Independent
read-only reviews P49/50 9/10, P51 8/10 (cover the mode in the actual
request, not just its visibility condition). P51 s51a0 stock Firefox DS05
3/4, s51f 4/4 with fragments. Original failures preserved. First differing
state for plain in s51a0 is a committed-tail Space with external empty
post-delete callback, followed by transfer_installed/unknown_start. In
s44a0 this field used active composition. Separate from P51 mode timing.
On both builds the rich DS01 empty IBus receipt and native_field_not_empty
disagree. P52 adds role, caret, selections, scalar count and up to two
fixture scalars to the same early27f isolated driver in early27f-empty52.py
just before the gesture. Check that the same owned object observes e.g.
an editor line break, as distinct from a stale field or a selection. Compare
rich, textarea, plain and iframe-rich. No runtime changes for this probe.
See /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s51{a0,f}-tray.log with matching
.inputs.sha256 and /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/source-51/cand-51/built.sha256.
The stock offline report rejects these private test receipts as unsupported,
as for s44a0, so keep the independent strict auditor, snapshots and WITNESS.
Expand SPC02 to both settings and both desktops on the same IME. Check
the captured source and field and active mode separately for each pair.
Do not count policy changes as zero deltas to V27. Exactly two of 424
overlaps changed per the independent 84 rows and all 424 matched the new
policy in collision51.log.

### 2026-12-16 · P51 · DS05 second gesture after exact layout inverse
On base f92f23ba plus P44–49, Mini s44a0, four stock Firefox fields
return the old word after gesture one. WITNESS 1 shows the IME dispatch
with intent ImeAutoUndo and timing deferred. Between bus serials 66 and
86 there is no final field callback before gesture two. No verified final
state exists. KWin group 1 and lay-ime-ru still decode Russian although
the request returned English. Delegation cannot capture the stale source.
Contrast s43f with the fragment detector enabled and a manual return.
/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-s44a0-tray.log.
Hypothesis: use the existing forward input mode intent after the verified
inverse while keeping its exact postcondition unconfirmed. Keep all existing
text transport. Remove this timing choice if the repeated gesture loses the
field or if it weakens any ownership check. Scope docs/architecture/decisions/2026-12-16-firefox-layout-inverse-forward-mode.json.
P50 now passes short suite 8/8 for normal, partial and missing dictionaries,
6/6 in protected50.log and 84/84 in newproof50.log. Mini
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216/history50.json compares all seven intersecting lowercase
pairs to the earlier oracle. Two capital-only collisions admit the lower
case in initial position. No claim of historical oracle parity.

### 2026-12-16 · P50 · portable English protection
P49 on f92f23ba passed run-n3lyfu21 (3714 selected). P43 → P49 native
s47ogk0 → s47ngk0 and s47okf0 → s47nkf0 both 2/8 → 8/8 on Mini.
Evidence /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44/s47ngk0-mixed.json and s47nkf0-mixed.json.
Firefox s44a0 with fragments off advanced all four DS05 cases to the
second reversal. None completed the cycle. Keep open. P49 partial49.log
8/8, missing49.log 7/8 on Mini /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.
With both dictionaries absent a valid lowercase pair outside the function
targets loses protection through an empty word inventory. P50 uses the
same prebuilt pair inventory in both existing word lookups. No new
inventory or authority layer. Roll back just the membership call if a
control regresses. protected49.log was a read-only test output path,
not a verdict. Scope docs/architecture/decisions/2026-12-16-portable-pair-english-membership.json.

### 2026-12-16 · P49 · English-context fallthrough

Mini traceopen48.log with an actual bound lexical frame reproduces the
second problem. The exact producer abstains and contextual_layout_en_to_ru
still obtains a verified replacement on two different pairs. Technical
command control does not obtain one. P43 fields on Plasma and GNOME
both give the same visible result. Unsupported mixed diagnostic receipts
are recorded in diagnose-s47okf0.log and diagnose-s47ogk0.log. They are
XRDP and GNOME native controls outside the RFB report schema. Use the
separate mixed field reader and WITNESS with exact bytes and actor input
receipts. Hypothesis for P49: a single English context token and a short
last token enable the contextual pipeline, even with no Russian evidence.
Suppress only that insufficient signal for English pairs. Keep
fully supported prior wrong-layout phrases and genuine Russian context.
This is stricter candidate eligibility before scoring, never a new veto
on a lexical winner or an output check. No new dictionaries, timers,
workers, cache or learning changes. The warmed pair lookup is bounded
and immutable. A special-case word or blanket prohibition of short
projections would broaden the damage. Roll back this producer condition
and retain the exact guard if the fixture or native controls regress.
docs/architecture/decisions/2026-12-16-english-context-pair-fallback.json.

### 2026-12-16 · P48 · TD113 chain, first native control and source review

Baseline f92f23ba. P44 and P45–P47 read-only reviews each reached 9/10
on pass two. The early-gesture negative baseline and one-shot correction
passed in projected47.log. The independent 84-case full-decision comparison
passed in proofpair47.log. Both dictionary hashes match both hosts. One
remaining test gap is preposition overlap without Hunspell. Keep all earlier
host-English assertions and add the packaged lowercase evidence plus its
inverse and private user-protected control. Development run-p3kw0l3d failed
only the prior October exact-authority identity. No installation or release.
Bind the next hash, mode and four immutable inputs with an ADR. Never change
an old receipt or relax the comparison. docs/architecture/decisions/2026-12-16-technical-pair-exact-authority-successor.json.
Native P43 control probes s47ogk0 and s47okf0, archived under
/home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/remaining-44, each produced 2/8, including the reported unconverted
pair, an unwanted rate conversion and an unexpected English-context
conversion after the primary exact producer had abstained. Recheck all
eight in the private candidate with the same actor before attributing a
second producer.

### 2026-12-16 · K1 P44 callback order control

Mini redearly47.log confirms the review finding. Queuing the manual
undo before the client's exact one-word NBSP snapshot gives zero edits.
Within the already declared observation and tail owners accept only a
current retry for that very inverse and check readiness again after
a confirmed KDE NBSP receipt. Existing timeouts, gesture identity,
one-shot consumption and stale-snapshot checks stand. Do not retry
I/O or issue a second gesture. No new behavior on the normal ASCII
callback or other desktops. Require one delete, one commit and no
replay on a duplicate receipt. This does not certify the second gesture.

### 2026-12-16 · P47 · responding to review of P44–P46

The Mini development filters passed 8 short function cases, 3 short
projection cases, 40 Space receipt cases, 3 hint tests and active-word
14/14 after P46. Static review found that the technical list also contains
commands. Preserve explicit app membership in the same list. Include
the subset hash independently because the union would erase membership.
The system pair inventory loses lowercase evidence if a file is missing.
Store full 26×26 case facts from the clean Hunspell and wamerican files
as a compact reproducible floor only for short function projections.
Merge any additional local evidence with lowercase taking precedence.
Reject adding token exceptions, freezing a user's dictionary, or requiring
both dictionary packages on every desktop. No model loads or additional
I/O on a key event. Startup builds an immutable pair table and app set,
with stable identity and no separate cache, reranking, mutation, learning,
cross-window or asynchronous work. Omit the new data and restore the
previous guard as a unit to roll back. Expected V27 deltas are limited
to lower typed pairs whose Russian alternate is a function word and
whose English source has only capital forms. Keep all old rows and guard
observations and compare deltas separately. P44 review requires checking
the early gesture and the actual second reversal in a private client.
See docs/architecture/decisions/2026-12-16-short-layout-collision-coverage.json.

### 2026-12-16 · SPC02 P46 · rate units, separate from P45

P45 greenyt.log reached all four positive cases and negative controls
through protected short words. The additional technical control found
a distinct EN source-guard failure. Among 19 metric abbreviations
evaluated against the three V27 Russian inputs, only the frame rate
lacks English protection and has a Russian terminal hit. The three overlaps include two already recognized frequency units.
Use the shared reference data for per-second network, frame and workload
measurements. Keep existing frequency and resolution coverage unchanged.
The per-second class has 12 entries. Word detection already knows some
through host dictionaries, which vary. Do not construct a new regex for
consonants (blocks common Russian layout words), load shadow corpora at
runtime or add any code matching an example. This is technical source
data upstream of L1.1/L2/L3/L4. No ranking changes, new weights or
Russian exceptions. Direct effects also include reverse recognition and
protection on other desktops. Existing immutable set, fingerprint and
restart semantics apply. Extra small startup set only. No new warm
lookups on behalf of this data, deadline, cache, feedback, async owner,
package, application setting or daemon change. Remove the entire data
group to undo. Positive neighbor conversion and guard controls are part
of the registered regression and the affected development suite. ADR
docs/architecture/decisions/2026-12-16-technical-rate-unit-inventory.json.

### 2026-12-16 · K1 P44 RED and SPC02 P45

P44 preflight detected two ledger paths that were already in the decision
but needed an explicit shared-path declaration. Corrected before executing.
Mini red44.log reproduces the stale ASCII copy even with a fully matched
layout decision and observed NBSP. In redyt.log and diagyt.log the exact
frame denies the two-letter source before decision. The warmed source
reports English true, ASCII protection false, conversion correct. Both
system dictionaries together contain only YT and Yt for this spelling.
The loss happens when building the lowercase bank. Preserve it for ordinary
lookup. Track the existing dictionaries' original lowercase pairs at build
time and include the metadata in the exact proof. Compare lowercase words,
case-shaped technical text, the original and neighboring app-name prefix,
technical sentences and Russian context. Keep the existing no-certificate
test. Do not edit the ranking layers or verifier. See docs/architecture/decisions/2026-12-16-plasma-projection-and-short-layout-pair.json.
Proof directory on Mini /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/remaining44-20261216.

### 2026-12-16 · K1 P44 · KDE Space projection and adjacent controls

Base f92f23ba280cf7e9bad51d088c3946dab3677be7, owning checkout /home/ubu/projects/lay-session-recovery-172-20261215.
The user asked to solve the remaining failures. The same s43a0 receipt
contains the private SetSurroundingText bus payload. In rich, plain and
iframe-rich the old and new engines receive U+00A0 after the exact
single-word projection, while textarea receives U+0020. Tail length,
caret and anchor all equal seven. The active-composition postcondition
has feedback without an expected field and so misses the current legacy
Space acknowledgement. The owner retains ASCII in both its handoff and
the undo record. Reject the alternative of loosening all snapshot or
verifier comparisons. Test one whole-field receipt and a single atomic
update of the existing copies. Keep feedback and the typed source unchanged.
Separate the textarea second-gesture case. VIS01 identifies the ordinary
KDE tray background branch. SPC02 now also tests chrome yt with wechat yt.
See docs/architecture/decisions/2026-12-16-plasma-projected-space-presentation.json for the exact file list. Initial 14/14 active-word on Mini passed.

### 2026-12-16 · K1 P42–P43 · Verdict on the corrected private build

Retain the two linked changes for KDE DS05 with automatic fragments.
The new [window evidence](../architecture/runtime-stabilization-2026-09-26.md#2026-12-16--k1-p42p43--firefox-после-переворота-фрагмента-и-space)
includes all 300 standard checks on the P43 IME. No regressions in that
matrix. Retain the separate incomplete and failing controls. No-fragment
DS05 remains 0/4. Compare rich-field U+00A0 with the recorded suffix
before making any claim about the cause. The textarea second action
instead delegated without a visible inverse. Neither justifies loosening
the equality checks. WezTerm s43d had no XIM context, while s43wg with
confirmed input passed all eight controls including the six DS05 cases.
This is a scoped private result. No installation or release acceptance.
See /home/ubu/Документы/Lay/Firefox-Double-Shift-2026-12-16/index.html.

### 2026-12-16 · K1 P42–P43 · Corrected receipt and first client evidence

On 9afab203, green43reauth.log verifies refusal to renew the stock evidence
through another Reset, including the identical word. Mini development
run-2npa79vm passed 3711 checks using the corrected sources, including
1218 IME checks. The release-mode private IME SHA-256 is
4c6c0e532887f7da7b77f89247481bf41e1b30b80aee058d1f28083d06b808e3.
The nine other artifacts match P41. See the P42–P43 section of
[the runtime log](../architecture/runtime-stabilization-2026-09-26.md)
and /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/firefox-fragment-42/
under development-43, source-43 and matched-lifecycle.json.

In s43f the three committed prefixes now have a matching epoch and a
confirmed, consumed receipt. s43t1 followed the owned preedit route in
this sample. The four fields plus four Space holds passed 8/8 vs 3/8 on
each earlier IME. Separate paired ten-field DS05 with fragments on passed
5/10 to 10/10 in Firefox and 10/10 to 10/10 in Chrome. Keep s43a0
(0/4 with fragments off) and the missing XIM context in s43d separate.
The only new runtime authority is the scoped KDE settlement and one
whole-field confirmation. No delivery changes or installation.

### 2026-12-16 · K1 P43 · Review correction before any private candidate build

The initial source run-n87nlzmo passed 3711 checks but did not cover
a second Reset after successful confirmation. The independent review
identified renewal as an ordinary suffix. Verified on Mini in
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/epoch42-20261216/red43reauth.log.
The matching receipt for привет␠ followed by Reset and x␠привет␠
incorrectly returned true. Do not build that snapshot. Keep the existing
stock-only marker through consumption, refuse renewal for both changed
and unchanged text, preserve all original guards and reject late repair.
Rerun the same affected source gate on the actual corrected bytes.

### 2026-12-16 · K1 P43 · Paired reset schedules reproduced

Before changing the shared observer, red42key2.log (delete echo first)
and red43direct.log (no intervening snapshot) failed the same final
manual confirmation assertion. After the change both orders pass and
the eleven refusal controls keep manual handoff unavailable. Two
registered P2P tests in focused43b.log. Complete the old peer's detached
callbacks with the existing ordered dispatcher Ping before the next
factory. A strict reply-serial mismatch in focused43ab.log exposed the
missing barrier. No delay or relaxed order check. Receipts under
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/epoch42-20261216 on the private Mini runner.

### 2026-12-16 · K1 P43 · DS05 observed first word at post-Space Reset

Separate decision for the requested KDE Firefox field integration. Same
base 9afab203ca7f6f6e864621aa03a25c4e7d3e2467. P42 protected runtime
remains unchanged. The new cumulative scope in
2026-12-16-plasma-managed-boundary-reset.json adds the shared
window_interaction/observation.rs and only false initializers for
window_interaction/native_cursor_observation.rs. Same residuals test,
manifests, architecture evidence, TD-121, handoff and generated graph.
No GNOME change, delivery, mode, native cursor, auth reducer, daemon,
Space processing, automatic decision, learning, configuration or install.

- Evidence from s42f, s42t1 and Mini epoch42-20261216/red42key2.log.
  Use the private native X11 keysyms 1733 and 1748, a target configured
  for IME and KDE, production callback, matched observer and real SSI.
  Without the fixture backend override the receiver test never entered
  the managed input path. With it the fourth-letter transfer and all
  three commits succeed. For each of the last two letters UnknownStart
  counts only 1. Before Space the stock whole-field source is available.
  Immediately after Space the locally committed source is current at
  KnownStart with a six-scalar floor. After Reset and actual matching
  SSI manual admission fails. Fragment-off delivery failure is separate.
- Hypothesis. Preserve that existing, locally published, one-word boundary
  only as an inert predecessor on one owner-matched Reset. Reuse the
  existing matched Reset token and existing confirmation instead of
  authorizing a stale prefix or calling a manual-only operation for an
  automatic edit. Existing candidates take precedence. No guessed
  suffix, delayed retry, foreground IPC, layout inference or second owner.
  Full real word, exact old revision/epoch/lease/focus, one ordinary
  successful Space, end caret and one fresh matching observation required.
  Contradictions or owner loss must not produce manual authority.
- Risk is a wrong-field edit or a duplicate conversion. Test a stale
  observation, changed prefix with identical suffix, caret, selection,
  absent witness, repeated reset and GNOME, plus both native orderings.
  Require normal revalidation, verification and execution. Only inspect
  extra data on Reset without a candidate. One boolean per pending
  receipt and a bounded tail comparison. No hot per-letter work or I/O.
  If outcomes regress remove this step and keep P42 separately reviewable.
  Run active-word, focused and affected development tests before a new
  private binary. Compare exact client text, caret, focus, selection and
  decoder, keep other client failures visible.

### 2026-12-16 · K1 P42 · Continue the production test through Space

s42f and s42t1 publish the correct epoch at all five formerly mismatched
committed fragments. The following key reaches length 5, then 6 and 7.
Visible DS05 remains 2/4 and 1/4. The next lost link is the exact word
after switching factories. Check both observed orders through a real
factory and matched Reset in the same allowed residuals.rs fixture.
Distinguish a missing prefix count from a lost word on the final Reset.
No new production file or grant in this diagnostic. Compare an intermediate
empty report with no such report and require fresh client evidence.

### 2026-12-16 · K1 P42 · First failure reproduced before production edits

Mini, first active-word 14/14. For the actual legacy managed press of d,
Reset, exact observation of ghbd and the paired release, the engine
performed one verified change to прив, with unchanged live token. The
read-only reducer lookup for the new epoch failed. red42.log reproduced
callback first, red42observer.log observer first in
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/epoch42-20261216.
Both failed the same post-write assertion. No Space or second engine
was required. Keep seal_source and context_admission unchanged.

### 2026-12-16 · K1 P42 · KDE DS05 after a managed fragment

User-directed continuation of the P41 Firefox failure analysis and repair.
Class DS05 covers the layout inverse and reapplication after Space. It
partially covers the earlier automatic replacement during the word.
Keep the fourth-letter example, a different prefix/word and the ordinary
held Shift, preedit, stale owner, fragment-off and terminal controls.
Do not count publication of an edit as its appearance in the field.

- Isolated integration in /home/ubu/projects/lay-session-recovery-172-20261215,
  clean base 9afab203ca7f6f6e864621aa03a25c4e7d3e2467. Exact protected
  diff in 2026-12-16-plasma-committed-fragment.json. Shared committed_tail.rs
  used on both desktops, candidate behavior change only for admitted KDE
  legacy fragment replacement through ExactSurroundingText. Use the existing
  P2P fixture in context_admission/adapter/tests/residuals.rs and the two
  test ledgers. Docs and generated architecture receipts accompany this.
  Keep P40 and P41, all GNOME behavior, native-document/terminal handling,
  atomic protocol, focus, Space, key recognition, writer, seal, verifier,
  mode completion, models, launcher, installer and user sessions unchanged.
- Installed SHA-256 prefixes IME/daemon on t480 6e55cc68/36363762 and
  Mini 041eeeb4/c8034d8d verified against the running processes. Baseline
  private Plasma X11, xrdpKeyboard, fragments on. P41 IME 0118e5e8ec62cf0aa3cd9edf7b2e5be89307f0b3e2debcf52fbb038003d5fa98.
  Pilot /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot,
  sp41firefox.sh b4a4f2f3075b43ae143f0fa37b6ca3da6bbf6ff43e268468f5bbe88df69536e9,
  early27f.py 9cc463ef12cd0ff046db410e939834da3d773ac4617452a96b5044c89252f3f3.
  See logs/refresh-s41f.inputs.sha256 and logs/refresh-s41f-tray.log,
  the latter ba8782a8618de1bb3e0ccd8c12546e59599c47c3e9b72b10799bc7d2340a4300.
  lay-diagnose report rejected this non-RFB receipt (invalid receipt sections).
  Use the existing scanDS27, proof-field-41 and causes-41 actor readers.
- Evidence. In textarea the fourth press 356 settled, Reset 357 and the
  actual four-character snapshot re-confirmed epoch 80. Release 360
  dispatched delete and commit for the four typed characters. Epoch 81
  is local. The intermediate zero-character read is not final confirmation.
  Seal 366 refused only equality of epochs, also 749 in iframe-rich.
  The preceding completeness was already UnknownStart. Do not invent
  KnownStart. The positive rich field used owned preedit. Baseline 2/4
  DS05, plus DS01 and TAB01. s41t1 rich repeat 1/4. Without fragments,
  s41a0 shows different failures after a completed RPC. Do not merge them.
- Hypothesis. The paired letter callback has already retired when the
  committed fragment writes. state.rs publishes through tail_memory.rs
  without an output scope and the reducer misses the new epoch. Expect
  exact_replay_source_token to reject the post-write epoch on the base.
  Reusing begin_context_bridge_output, as for the terminal, should make
  the seal possible with unchanged lineage. Whether the client accepts
  undo after Reset remains a separate question.

Consequence analysis before source changes

1. Baseline publishes only the local epoch for this case. Prefer reusing
   the existing writer scope for that same exact document route during
   a KDE fragment. Another viable design is to add an explicit operation
   settlement at the end of the letter request. It would duplicate the
   writer's error, cancellation and pending-output logic, and risks
   attributing a changed document to a completed operation. Updating
   the epoch at seal time would bypass the evidence check and is excluded.
2. Keep the existing winner, lattice, ranking, verifier, client snapshot
   and exact edit. No new authority to infer a word, click, selection,
   learned success or visible confirmation. A falsely retained edit could
   target a different field. Require the current bridge token and matching
   lineage, no active outer scope, no interfering key, no speculation,
   no conversion of UnknownStart. Keep rejection, cancellation, stale
   owner and output-error paths fail-closed. No fresh wait, retry, clock,
   owner, IPC, cache or fallback. Prediction, expiry, content restrictions,
   package/delta reload and feedback retain their present inputs.
3. Expected cost is the existing short reducer lock and temporary token
   copies on positive committed fragments. No per-letter I/O or retained
   allocation. Contention may cause a late or lost flip if another input
   wins. Do not relax the lock or deadline. Compare real fields and times.
   The daemon and IME wire format do not change. Delete this bounded
   condition if all post-key writes gain one verified publication scope.
   Roll back the condition alone on a regression and keep the evidence.
4. Isolated Mini baseline active-word 14/14. Prove the old failure in
   both callback orders with real Reset and actual surrounding text, plus
   controls. Repeat active-word, focused and full affected dev scope before
   review and a private build. Start with the same four DS05 fields plus
   DS01 and TAB01. Repeat rich cadence, engine transition and adjacent
   controls. Expand only if source and native evidence justify it.
   Record both desktops, skipped classes and real visibility independently.
   No desktop installation, promotion or publication.

### 2026-12-16 · K1 P41 · DS05 Space release closed within its transfer boundary

Read the [native evidence and limits](../architecture/runtime-stabilization-2026-09-26.md#2026-12-16--k1-p41--отпускание-пробела-при-передаче-слова).
The original Firefox ep27f and candidate s4127 have matching Space down
on the US engine, up on the RU engine, same release tuple and pending
stamp before Ready. The latter preserves KnownStart and completes the
gesture. Both callback entry orders still reach the stamp. No forced
test of a full queued client callback after Ready. Count as one shared
fix across WezTerm and Firefox. Preserve DS05 as an open class.
The 300 browser suite covers different scenarios and was not rerun.

For Firefox mixed typing, separate the four-letter committed-tail epoch
loss (s41f, s41t0, s41t1) from completed RPC with wrong client text
without fragments (s41b0, s41a0). Protect seal_source and all verifiers.
The fixed multi-field comparison moves DS05 0/4 to 2/4 with fragments.
Turning them off leaves 0/4 on both builds. The GNOME verdicts match
across builds including active engine, post-Tab, empty-field failures
and the blocked Wayland-only WezTerm launch. See matched-fields.json.

### 2026-12-16 · K1 P41 · MIXED-01 · Source and first native verdicts

The old observer changed generation 1 KnownStart to generation 2 UnknownStart
for the recorded Space release. Mutating controls passed on that baseline.
The limited adapter change retains the transfer receipt and stamp and skips
only the lineage reset for a plain native Space up. The test now compares
the entire original lineage, including an already unknown start. The
controls keep the reset for actual input before or after release.

Mini source evidence is in /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/space-release-41/source-41.
See red41.log, entry41.log (14/14), focused41.log (39/39), graph41.log
and cand-41/built.sha256. Development run-_kf0b49q selected 3709 checks
including 1216 for the IME with no failures. The reviewed diff has one
production file. Independent review 8/10 found no blocking defect.
The late schedule proves that a PendingLiteral callback stamp can finish
after the marker. It does not assert a transfer grant waits for that
completion. That wait remains specific to SourceFree. Keep the existing
matches_ready rule. The late full client callback with a forced interleaving
has no separate physical proof.

The private WezTerm actor was identical in we195 and s41d. Complete DS05
repetitions went from 2/6 to 6/6. The four previous pending Space releases
lost lineage. In s41d the same timing occurred once, serial 1122.
Pending literal and callback stamp were both seen. KnownStart survived the
transfer and the manual operation completed. All 18 gestures agree on
the executor, text, Plasma layout and IBus. In s41w and s41s the four
focused paths each retained all 12 gestures. The five-terminal verdict
remains 46/4/5. In interactive s41i XIM delivered zero keys. Discard its
two apparent negative passes. The instrumented s41r required CREATE_IC
and nonzero engine traffic per row, 4/4 with 148 keys.
Further field comparisons and remaining limitations are in runtime
stabilization. The candidate remains local to the private fixtures.

### 2026-12-16 · K1 P41 · MIXED-01 · Pending native Space release preflight

The user authorized the shared transfer change for GNOME and KDE. The
clean base is 2237ae11b6acced6d69706fb12b7ea0f058c3268 in
/home/ubu/projects/lay-session-recovery-172-20261215. The live IME and
daemon hashes start with 6e55cc68 and 36363762 on t480, 041eeeb4 and
c8034d8d on Mini. Running files match disk. These are separate from
the private P40 WezTerm candidate 57d110c4 and its 4f12d2b7 daemon.

In we195 four of six DS05 repetitions lost KnownStart after the word
was sealed. The first loss occurs in apply_ingress when a target
PendingLiteral Space release calls target_input_before_admission.
The typed text had already been corrected. The legacy callback only
retires the press. The earlier Firefox ep27f trace motivates a second
client check. Other failures including source-free activation stay open.

Baseline active-word on the private Mini passed 14/14 in
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/space41-20261216/entrybase.log.
The ADR 2026-12-16-pending-space-release.json bounds the change to
`src/bin/lay_ibus_engine/context_admission/adapter.rs`,
`src/bin/lay_ibus_engine/context_admission/adapter/tests/activation_preedit.rs`,
`scripts/test-lanes/manifest.json`,
`scripts/test-lanes/known_failures.json`.
Ancillary changes are limited to that decision, active scope, this log,
runtime stabilization evidence, the handoff and generated graph.

Hypothesis. Retain the existing lineage on an inert Space release with
a validated pending native transfer. Keep the actual PendingLiteral
receipt and normal dispatch. No new grant, replay or post-hoc restoration.
Baseline poisons a valid seal. Dropping every observer-first release
would bypass ordered callback accounting. Waiting for callback completion
would add synchronization and a timeout to the input path. Neither is
needed for a release already classified as non-editing. Keep the existing
completed-release rule for the opposite ordering.

Risks. A mutating key classified as inert could authorize editing stale text.
Keep all press, command, modifier, other key, malformed, missing receipt,
Ready, source-free, atomic, reset and focus-change behavior. Unknown evidence
must stay unknown. Keep the epoch, target path, lifecycle, marker, verifier,
IME and daemon wire contracts, desktop adapters and delivery. A future
change making Space release mutate must remove this exception or narrow
the shared protocol predicate. No learning, feedback, lattice retention,
ranking, cache identity, invalidation, package or delta reload dependency.
Expect only bounded scalar checks under the existing lock with no added
wait, allocation, I/O, task or persistent RSS. No latency claim from that
estimate. Roll back the isolated adapter condition if a control regresses.

Compare the failing observer case, an alternate state, real input and
unknown controls, 14 active-word checks and the affected development lane.
Then run six WezTerm DS05 repetitions and the earlier Firefox scenario,
both Tab paths, adjacent terminals and available isolated desktop controls.
Record counts per scope. The historical 300 browser suite is separate.
No installation, release, legacy fixture edits or change to a working session.

### 2026-12-16 · K1 P40 · Confirmed post-Tab and post-Space replacement, separate DS05 refusal

Follow [the experiment evidence](../architecture/runtime-stabilization-2026-09-26.md#2026-12-16--k1-p40--wezterm-после-пробела-и-tab).
P39 removed the missing-token bypass and revalidated an asynchronous
non-target result. It did not broaden the ADR. 14 active-word, 8 local
module checks and 3707 development checks passed on Mini.
Verified worker run-hq4gse after the local transport exit 143.
Candidate 04 57d110c4 with stable daemon 4f12d2b7. WezTerm 6/4/1,
other four terminals 10/0/1 each. DS03, TAB01 and TAB02 27/27 transitions
across we190, we191 and we193. we194 interactive Bash 4/4 including
the caret and focus controls. we192 3/3 including both silent modes.
Historical we187 had no XIM context. Do not count it as a pass.

The we191 DS05 pass did not reproduce consistently. we190 refused the
first toggle. In we193 the final text looked right but neither requested
transition occurred on the two-toggle trial. In we195 four of six DS05
repeats refused with bridge_token_live true, manual_toggle_allowed false.
Serials 270, 518, 605, 692 were Space releases at the pending target.
Every failed transfer installed UnknownStart. The two successful first
gestures had KnownStart and no pending literal. See diagnostics-we195.json
in /home/ubu/.cache/lay/development/xrdp-upgrade-173-20261216/.
The first failure precedes the adapter. Do not skip the initial authority
check or restore a stale source. Restrict a separate decision to how
the existing observer handles a proven nonmutating release in a pending
transfer. Retain the completed-release contract and both callback orders.

wb4f 9/9, wb4c 8/9 identical to stable zf172 and zc172, including the
eight intermediate Chrome readings. No new complete browser matrix.
The private candidate was not deployed to either workstation.

### 2026-12-16 · K1 P39 manual XIM revalidation across window lookup

Baseline 7c0b8f62 with ADR WEZ-TAIL, source03 and IME 9a51b568.
The second and final review found a missed branch at entry and when a
different window is returned. The old optional token conflated an
inapplicable client with a bridge revoked after the first bridge check.
A newly queued mutating key suppresses revalidate_bridge even while
the ordinary token remains valid. An absent observation must not open
a daemon fallback for that gesture. Separate profile gating from live
validation in kde/native_document/wezterm.rs, cover revocation in
wezterm/tests.rs and update the two test registry files. Keep the ADR,
the other shared seams, normal composition and the existing deadlines.

Private development run-p5twbhdj passed 3706. we184 and we188 (without
custom WezTerm logging) both passed 4/4, 12 confirmed transitions each.
we189 interactive Bash confirmed both directions after Space and Tab
and no change at an interior caret, including a focus return. we185 had
the same four successful cases. we186 canonical read passed. we187 did
not acquire an XIM context (18 OPEN and ENCODING_NEGOTIATION, zero
CREATE_IC, zero ProcessKeyEvent, raw ghbdtn). Record as blocked and
separate startup diagnosis. Do not equate server presence with client
readiness. Re-run in the next build under the same verification rules.

### 2026-12-16 · K1 P38 first matched control and review

we182 (sealed 172) and we183 (cand-02) had identical wp02x.py and
the same initial XRDP layout setup. Client diagnostics confirmed XIM
OPEN, CREATE_IC, SET_EVENT_MASK and PREEDIT. The active engine bytes
matched their two inputs. Stock 0/4. Candidate 4/4 with Bash reporting
the original neighbor, delimiter and decoder probes in both directions.
No attribution of the launch difference to a Lay change. Compare future
runs at the XIM connection first. Keep earlier setup failures.

Follow up the independent review within the same ADR. A queued mutating
key must revoke the operation even if the basic token survives. A known
terminal must fail closed on lost X11 focus or expired proof. Bracket
the final row read with pane identity and caret evidence. Compare the
whole visible row transiently, without storing or logging it. Move the
second proof before commit bookkeeping. Bound all X11 work and use
the same absolute deadline. The isolated Linux PTY sample in tty2.log
shows ordinary Bash Readline clears ICRNL and retains ECHOK. Silent
read -s -n and -s -e do not match both flags. Require positive editing
evidence and include negative live cases. This is a separate application
capability check from the terminal geometry or the word verifier.

### 2026-12-16 · K1 P37 distinguish a missing XIM connection upstream

we181 with original P33 startup and order: no ProcessKeyEvent on the
private IBus connection in the diagnostic interval, no engine commits,
manual RPC responded as an empty layout switch. Nothing reached a new
terminal edit. Compare stock and candidate under identical launcher and
capture xcb-imdkit client startup and private XIM service registration.
Use the shorter original cases and preserve setup failures separately.

### 2026-12-16 · K1 P36 follow the first XIM input

Same we179 bytes. we180 added logging and real focus out and back.
Capabilities 41 and the IBus factory are present, focus is in the X11
top level. Same two setup blocks and two missed Tabs. No private engine
CommitText appeared. Switch observation to ProcessKeyEvent on the input
context and engine, with the original P33 first empty layout gesture and
the default launch. Distinguish an inactive XIM connection from an IME
refusal before changing field code. Keep we179 and we180.

### 2026-12-16 · K1 P35 WezTerm baseline of the scoped candidate

7c0b8f62 + WEZ-TAIL snapshot wesource02.sha256. Initial active-word 14/14
and four adapter tests passed. Architecture first rejected a sleep and
unowned OpenOptions. Switched to event readiness and inspected only the
controlling kernel device's attributes. Architecture passed. Full dev
run-grde8gww/RESULT.json passed, 3703 selected. Engine 40ac5b19f9621c43,
stock 172 daemon in the same private Plasma. we179 used the P33 driver
with a four-case selector, bin identity, registration and wire evidence.
Before any gesture K1 had no XIM typing. DS03 and DS05 prerequisites
failed, and neither Tab completed. The named XIM server existed but
the log lacked engine commit events. The saved browser-only analyzer
does not accept this terminal packet. Use terminal18, sample and wire.
Distinguish XIM registration from client focus with client diagnostics,
a focused X11 return and an actual preedit capability trace, before any
attempt to interpret a manual edit. Keep the 2/8/1 baseline unchanged.

### 2026-12-16 · K1 P34 WezTerm terminal erase transport preflight

Base 7c0b8f62, private KDE/X11, XRDP keyboard. Scope and exact shared
files in [WEZ-TAIL](../architecture/decisions/2026-12-16-plasma-wezterm-xim-field.json).
P33 hands a completed word to an empty daemon buffer. First prove an
editable current Bash line, then qualify the existing terminal output
only for the matching V3 request. Keep the physical and regular IME routes.
X11 compound text at locale C.UTF-8 removed each leading DEL or BS, even
with a successful return. A fixture sent a single commit with cursor
movement and forward deletion. we174 failed when the trigger letter was
part of the control prefix. we175 passed with an independent prefix.
we176 timed out discovering an unaddressed socket. we177 saw the row but
no XIM input. we178 waited for XIM before launching and obtained exactly
one row through the authenticated process's own socket, with the original
separator preserved, then read the result in Bash in both directions.
These are transport experiments only. No Lay acceptance yet. Abort on
loss of field, ambiguous caret, expired proof, changed terminal or plan.
Logs in the same private pilot tree as P33, logs/refresh-we17[4-8]-tray.log.
Mini isolated Xvfb evidence in 1724/wez173-20261216/xct.log.

### 2026-12-16 · K1 P33 native WezTerm decoder and post-commit separation

No field or delivery change. Mini private Plasma X11, XRDP keyboard,
WezTerm and Bash, sealed v1.0.172 executable set from release-172/artifacts.
The extra observer records only property changes on the private IBus bus.
First failures and old scores are retained. For DS02, DS15 and DS16, Bash
and the physical Z probe returned the expected text. All nine gestures
reported the target through both engine and panel InputMode and the Plasma
group. In six English transitions the selected IBus factory stayed Russian
while the composition remained owned. Release to first matching Panel
update had a 4.6 ms median, range 2.7–5.0 ms across these nine gestures.
This measures property timing only. It cannot certify rendering latency.

DS03 and DS05 after Space and TAB01 and TAB02 after acceptance still
failed before a mode update. All four first gestures left the original
text and the Russian group. DS04 still lacks its autocorrection
precondition. VIS01 shows a green typed prefix, no visible continuation
and highlight after focus transfer. The prior 2/8/1 strict verdict is
unchanged. Keep the live property and text results alongside it. Do not
substitute physical replay for a missing committed terminal edit contract.

Raw input confirmations, 38 frames and log under
~/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/
in logs/refresh-we173.inputs.sha256, logs/refresh-we173-tray.log and
frames/we173. Analysis in wez173proof.py and
~/.cache/lay/development/xrdp-upgrade-173-20261216/wezterm-modes.json.
No new browser result. The fixed 300 and additional 40 are separate.

### 2026-12-16 · K1 P32 terminal comparison with the same P30 bytes

P29 and P30 were bounded by browser predicates, but included a shared
observation seam. Repeat the terminal controls on exactly the P30
bytes used for the 300 cases and the extra TAB01/02. No source or
runtime change. Five serial runs on Mini private Plasma X11 with the
XRDP keyboard and Bash. w30k Kitty, w30g GNOME Terminal, w30p Ptyxis
with the explicit Lay launcher, w30t Konsole and w30w WezTerm. All
55 individual verdicts match cand27. No strict result was promoted.
In each terminal DS01 empty line and TAB03 with a probe and Backspace
pass. Four clients pass both first and second word TAB01/02 including
the intermediate inversion. DS04 requires the automatic replacement
before undo. All five retained the literal "превет " and stay blocked.
No change to the original input, profile, ranking or spelling model.

WezTerm 2/8/1. DS03/DS05/TAB01/TAB02 fail on the first gesture after
the word. DS02/DS15/DS16 produce the correct edited line and next
letter but have a strict Plasma/IBus mode mismatch. Keep wm19w separate
as a prior decoder probe. VIS01 fails because the prefix is highlighted,
the suggested ending is missing and highlight remains after blur.
The other four clients are each 10/0/1. Compared all 60 before/after
text-line pixel regions with the reviewed cand27 frames. All are
identical. Full frames, hashes and crop coordinates in
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/Терминалы.json
and evidence/cand30-Bash/index.html alongside that JSON. Earlier individual
verdicts preserved in evidence/Терминалы-cand27.json. The 21 input
logs, manifests and two binaries agree for the 300, 40 and 55 on
cand30. The verified 73-entry journal SHA256SUMS digest is
cce502e605d2ad829a36c69c9b2e06d7c64b4ef5c90eb0b4fd8e7dc8865c69c8.
See pilot/verify32.py cand30 and pilot/v32.py. Historical 97 still use
cand18. No production install, live focus, user settings or release.

### 2026-12-16 · K1 P30 full series and P31 Chrome field evidence

Mini private K1 Plasma X11 with the XRDP keyboard. P30 exact pair
specified below. All 12 series s batches ended with 25/25 rows and
no held keys on the same pair. See
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/checks.json
and Tab.json beside it. 150/150 Firefox and 150/150 Chrome. In the
original 300, 131 retained and 134 failures plus 35 setup blocks now
pass. XRDP-01 115/115, empty 60/60, active 120/120, Space 120/120.
These overlap, do not add them. The 300 cases omit explicit completion.
The separate normal-window TAB01/02 is 20/20 Firefox and 19/20 Chrome.
The cand29 iframe-rich TAB02 failure and the original bfp1h rapid-five
case both pass. 79 actual suggestion frames, one missing second trial
on the failed row. Chrome still underlines the literal, Firefox suffix
highlight varies. Visibility does not certify style.

P31 isolates ct300 row 4, second word, HTML search, not the omnibox.
The actual value after Tab is "привет проверка " at 16. The first
gesture stops at e505 native_document_shape. It is unsafe to approve
a replacement from a cursor outside the field snapshot. No Lay code
change in this experiment. Keep C02, C03, C07 and C09 and all deadlines.
References in the same journal under evidence/:
ct300-refusals.json, ct31a-refusals.json and chrome-search-fixture.json.
Logs and private controls at /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot.
On cand29 ct31a, six TAB02 search failures, all six TAB01 pass, both
plain field controls pass. ct31c through ct31j use controlled alternate
reads, event registration, browser accessibility settings, prefix
lengths and timing. A first trial can refresh from count 11 to 16.
The subsequent independent single and pair can remain stale (11 at
caret 16 after 450ms in ct31c). The old and new range APIs then return
only the literal prefix. Controls with "да " and "привет мир " give
7/12 and 15/20. Do not mask failures by waiting or using caret as text.

sx31m/n/o/p are 12+10+11+7 observations on stock Chrome with a
temporary IBus fixture as the active engine. Only the IME call sequence
is controlled. No Lay gesture or delivery approval. Composing a second
word before committing a longer result suffices for the discrepancy.
The same input into text, first-word search and a commit without
preedit agree. Clear or hide in the same callback, empty updates later
and subsequent surrounding requests are insufficient. Pre-displaying
the entire candidate on an earlier key makes acceptance appear correct
but leaves an unaccepted completion in AT-SPI on a different choice.
sx31p asqwertn is 16 vs 12 and asqwertm is 16 vs 11. Reject both that
workaround and an inferred five-character suffix. Literal commits in the
fixture did agree. Changing ownership of letters before Tab or adding
a split commit is outside this observation experiment and the P30 ADR.
Consider a separate K1-only native search field decision, with real
role and fresh field verification, before changing managed.rs or
composition_commit.rs. Do not act on guessed content or touch GNOME,
other HTML fields, normal Space, URL, selection, terminal or global IBus.
No runtime authority or installed process changed by P31.

### 2026-12-16 · K1 P30 first and second word controls

red30a reproduces the first late prefix between the final Space press
and its release after Reset. red30b separately loses the external
separator after the first appended character. The probe on the second
case, et30f, shows 12 real unselected "привет" plus NBSP receipts
at caret 7. These actual private observations support the shape, not
a claim about text omitted from the original failure diagnostics.
Actual repeated probes er30f and et30f were each 5/5 on the previous
version. These are intermittent failures. The source fixtures repeat
the failing order, instead of relying on repetition for proof.

On stock KDE XRDP Firefox only, a stale, strictly shorter prefix of the
source on a completed, same-observation native replay may retain the
existing pending boundary unconfirmed. The completed state, scoped pair,
current owner, exact prefix, expiration, adjacent revision and target
exclusion are necessary. The separate separator reflow case needs
a previous shorter source in the same scope and exactly one observed
replacement press. No old view supplies an edit receipt. Existing final
observation, freshness and acknowledgement requirements remain. The
additional control with a different final surface is still refused.
The generic observation code is shared. Only the authenticated Firefox
predicate routes the extra check. Rejections for earlier target, lost
focus, foreign text or client, selection and out-of-order observations
remain. No new delivery route, input mutation or timer.

Mini isolated source /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724.
green30.log, pre30.log (.active, .affected, .daemon and .arch as
applicable). The three Firefox test groups with both sides of each
case passed. No removed tests. Development 3699/3699 at
/home/ubu/.cache/lay/development/run-jidyjrkr/RESULT.json.
cand30 IME 915677f43d350fc6c0b9def5fbdedea61a1d378b8f5e8a1b966758a7c895d4fa,
daemon 4d4d453ae647613979ade3cdb1015d5785f01880818d78684a29f4138d431ba0.
rp30f and rt30f 5/5 each. No changes to working sessions or installation.
Evidence under /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/deletion-and-search.json.
The full counts and remaining issues are recorded separately.

### 2026-12-16 · K1 P30 preflight, delayed native erasure in Firefox frames

The complete cand29 set h on Mini gives Firefox 149/1/0, Chrome 150/0/0,
114 of the original 115 XRDP-01 now pass. All 131 baseline successes
also pass. At bfp1h row 25, event 1589 Reset after seven deletions, 1683
last replay Space press and 1684 KnownStart, 1685 a delayed two-letter
original prefix with matching prior replay. The pending boundary loses
its predecessor before the release at 1689 and Reset. The fifth gesture
then refuses context. No new keyboard operation should be inferred.
New supplementary TAB01/02 in all 10 normal fields, original 40 cases
38/2/0. ft291 row 10, reset e807 after the first letter. The surrounding
field of 7 characters at e810 has only the exact length of the external
prefix. Check the nonbreaking separator hypothesis, not a length match.
Chrome search ct290 row 4 reports native_document_shape at e505 after
Tab, a separate investigation. Adjacent style issues on the 78 available
frames are noted separately. User prefix remains underlined in Chrome.
On several first word controls Firefox initially shows grey continuation
and subsequently a highlighted suffix, despite the stable prefix.
Receipts /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/
{bfp1h,ft291,ct290}-refusals.json and Tab-cand29.json.

P30 private base 2914e71d, cand29 hashes below.
[Decision](../architecture/decisions/2026-12-16-plasma-firefox-delayed-deletion.json).
Only kde/firefox/native_boundary_tests.rs, kde/firefox/preedit_echo.rs
and existing gated observation routing in window_interaction/observation.rs,
under src/bin/lay_ibus_engine, plus receipts. Protect shared ownership,
client verification, resulting text, focus, selection, budget, GNOME
and all delivery paths. Keep the tests for wrong capability intact.
Validate independently of Chrome and compare the complete matrix only
after a substantive correction.

### 2026-12-16 · K1 P29 closed-word observation on the immediate layout path

The temporary P28 tracing was removed. SHA-256 c09d0a2dddcebd26fe935008cd5f73e12d73b23ce093a7089d83f8261656b458
of kde/native_document.rs matched the earlier cand27 file byte for
byte before the change. On that source the real immediate sync RED
case immediate_ru got false instead of true. On P29 both directions
pass. Shared epoch drift, unrelated content, disabled layout sync,
a third publication and the original negative cases still deny.
Neither stale notification nor handoff by itself permits an edit.
The edit target is unavailable until a fresh result is verified.

Mini, private source on /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724.
red29.log, green29.log, pre29.log (.active, .affected, .daemon and
.arch as applicable). Active-word 14/14, 11 focused tests, 13 daemon
tests and 215 affected IME tests passed. Sets overlap. Local report
/home/ubu/.cache/lay/development/run-m4q1o7em/RESULT.json, development
3699/3699. Candidate cand29 daemon SHA-256
4d4d453ae647613979ade3cdb1015d5785f01880818d78684a29f4138d431ba0,
IME da49ae5a5088c450965fd1c051a651e3d4277bbaee438123cf3879efb76a6e87.
The isolated cm29c normal Chrome control passed 24/24 compared with
23/24 for cm28c. The new trace includes an actual selection with
layout_matches=false and allowed=true at the observation gate.
The earlier control had four corresponding refusals. Receipts in
/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-cm{28,29}c-tray.log.
See the separate complete matrix for qualification. No installation.

### 2026-12-16 · K1 P29 preflight, Chrome immediate publication and selection

P28 diagnostic build cand28, 2914e71d with changes below, private Mini
20-CPU worker, development run-0s2eekqz 3699/3699. Chrome cm28c, 23/24.
The failing textarea row 21 has epoch_delta=2 at 30434 us. The same
dispatch, token, native owner and replacement match. Active path,
lease and focus are current. Two observations in row 5 and one in 23
also refused with delta 2 even though their final probes passed.
Source path from state.rs:934 through layout_sync.rs:78 or :87,
tail_memory.rs:949 twice, state.rs:975 and observation.rs:7382.
A valid immediate operation publishes the resulting buffer once for
the change and again for the decoder. The result is armed after both.
The stale selection cannot prove the final field, even when genuine.
Receipt /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/cm28c-refusals.json
and /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/refresh-cm28c-tray.log.

P29 [decision](../architecture/decisions/2026-12-16-plasma-chrome-manual-double-publication.json).
Remove the diagnostic first and check the exact cand27 source hash.
Change only src/bin/lay_ibus_engine/kde/native_document.rs and
kde/native_document/tests.rs plus receipts. No common input, GNOME,
field writer, recovery, timeout or desktop configuration changes.
Exercise the production immediate layout method in both directions.
No wait for mismatched shared state or an extra publication.
Repeat cm28c on fresh bytes and the complete fixed series separately.

### 2026-12-16 · K1 P28 preflight, real Chrome selection report after Space

cand27 completed 296/4/0, Firefox 150/150, Chrome 146/150,
111/115 original XRDP-01 cases. Suffix typing 120/120, empty 60/60,
Space 116/120. All four refusals are after a native exact range
operation, event 646 in bcn1m textarea, 557 bcp1m plain, 389 bcf0m
search and 339 bcf1m iframe-rich. A selection arrives on a stale
subscription before the factory handoff. Focus, path and lease agree.
The P22 exception still refuses the notification. Identify the first
reason before altering any rule. The subsequent shift belongs to an
unknown start. All four native traces are complete. Receipts under
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/<run>-refusals.json.
Do not treat the frame's final text as evidence of all five actions.

Same baseline 2914e71d, cand27 daemon and IME. P28 only instruments the
failed gate in kde/native_document.rs (under src/bin/lay_ibus_engine).
Tests confined to its tests.rs. No behavior changes, windows outside
private Plasma or system edits. See docs/architecture/decisions/2026-12-16-plasma-chrome-notification-owner.json.

### 2026-12-16 · K1 P27 native pilot, pending Space release on Firefox

cand27 on 2914e71d, Plasma X11 with XRDP inside the private Mini
session. Daemon 4d4d453ae647613979ade3cdb1015d5785f01880818d78684a29f4138d431ba0,
IME bb5ae8258581e9f689cdddde45817f4756434f6b5718f41b2d7a9a4a250ca92a.
Mini /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/red27.log
reproduced native_tree_limit before the change. green27.log passes the
same real D-Bus fixture. pre27 active-word 14, focused IME 11, daemon
13, affected IME 215, development 3699 all passed, sets overlap.
See /home/ubu/.cache/lay/development/run-gk_7r6pf/RESULT.json.

In /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/,
use refresh-<run>-tray.log and refresh-<run>.inputs.sha256. KWrite
and Kate ng27k/a each passed 7/7, including Tab on the first and
second words, round trips, following character, empty switch and
held Shift. kd27k/a also passed 8/8 each with DS01 first and after
deletion. The GNOME Text Editor in Plasma is not a pass. kd27x
is 3/8 with per-process synchronous IBus. It now confirms the
empty field in event 125, records a US engine at 136 and nevertheless
returns RU and the wrong next key in the control. Keep the delivery
refusal for Tab+Double Shift separate from blank-field discovery.
This client did not receive X11 replay in xm24g or xm24x.

mf27f 8/8. Tab in Firefox rich and multiline editors 6 samples median
13.59 ms max 13.74. 9 following toggles median 90.72 ms max 95.58.
In a different test, ep27f 3/6. Compare the synthetic private bus
events using pilot/scanDS27.py and control/r4/ep27f-actors.json.
The first rich DS05 failure has a confirmed closing boundary, then
a native transfer with ProcessKeyEvent 67 (32,57,1073750016), a Space
release marked pending_literal before marker. The receiver installs
UnknownStart, refusal context_authority. The plain field failure is
a different transition, source_free activation during typing. Do not
attribute every DS05 failure to release. Textarea and iframe-rich
passed. Returning to the rich field for DS01 gives a zero SSI followed
by native_field_not_empty. Do not weaken the independent check.
Neither the 300 matrix nor a Tab pass implies DS05 acceptance. No
change to sealed lineage, output, customer session or publication.

### 2026-12-16 · K1 P27 preflight, blank editor metadata

P26 red26 reproduces a refused processing read. green26 passes five
focused checks and active-word 14/14. Await combined qualification.
K1 cand25, base 2914e71d, isolated Plasma XRDP. kd25k, kd25a, kd25x
each refuse the initial empty layout observation with native_tree_limit.
Under /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/ the dp26k/a/x and dp27k/a/x
observations compare all metadata against the complete visible hierarchy
and each directly hidden child. The latter counts 105, 145 and 86 nodes,
with the focused field at 96, 128 and 78, taking 37, 65 and 45 ms
respectively in the test observer. No inference about runtime latency.
The application root has to be enumerated even without the visibility bits.

Scope of this step within the declared K1 set is limited to
src/bin/lay_ibus_engine/kde/native_document/bus.rs, bus/empty_layout.rs
and bus/tests.rs. Read-only blank layout evidence in three exact
executables only. Keep the same deadline, independent field checks,
Collection and document paths, focus, layout executor and output. See
docs/architecture/decisions/2026-12-16-plasma-blank-editor-tree.json. No changes to customer desktops.

### 2026-12-16 · K1 P26 preflight, processing observation overlaps ingress

Cand25 (daemon 4d4d453a, IME e51348bd) passed all 3699 development
checks on Mini. /home/ubu/.cache/lay/development/run-9s9jm87w/RESULT.json.
P24 registered test and old deadlines passed including the previously
mis-invoked hermetic test. P25 failed in red25 against the old
client predicate, then 13/13 daemon controls and 14/14 active word
passed in green25. Original seven tests in ng25k and ng25a now 6/7
each, from 3/7. Both directions and decoder probes pass in TAB01,
TAB02 and DS03. No acceptance for DS01. kd25k, kd25a and kd25x
returned native_tree_limit for the initial empty layout request.

In bfp0y, Firefox private URL, event 880 announces ProcessKeyEvent
2433. At 883 the bridge reports unsettled_callbacks at nonce 402.
The first read errors out. The following native result is still false.
Cleanup at 907 cancels the already issued operation. Four native
callbacks are handled as ordinary input. This control distinguishes
the timing issue in bfn0w from this bridge refusal. Evidence at
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/bfp0y-refusals.json
and refresh-bfp0y-tray.log in the private logs. No new mutation.
Explicit shared read integration scope and controls in
[the ADR](../architecture/decisions/2026-12-16-plasma-firefox-native-ack-denial.json).

### 2026-12-16 · K1 P25 preflight, native Qt editing controls in Plasma

Full cand23 298/2/0 on 300. Firefox 149/1/0 bfn0w case 13, Chrome
149/1/0 bcf1w case 9. In Chrome caps 9, a native selection was
refused at notification_owner, before CreateEngine and in-flight
layout conflict. The old selection check alone is not sufficient.
Keep the event log unchanged, and do not infer which conjunct from
the coarse reason. Original XRDP-01 cases passed 114/115.

P24 is independently red in red24.log at 80 ms with the old
limit, green for its new test and old time and focus controls in
green24.log. That direct command selected a debug config probe
requiring the canonical isolated runner. Record its setup refusal
and require the actual hermetic development result. No timed retry.

P25 uses the independent K1 ng23k and ng23a native editor results
on cand23. KWrite and Kate each 3/4/0. Active text after Space and
both Tab cases delegated with the exact IME tail but no isolatable
destination. Empty control also failed at the earlier context check.
xm24k and xm24a prove 1 → 1 → 1 → "hi " → "hi 23" → "hi 235".
AT-SPI text, selection, cursor, process and actual focus passed.
xm24g and xm24x left 1235. Preserve this negative evidence. Explicit
integration within [the native decision](../architecture/decisions/2026-12-16-plasma-xrdp-native-qt-editors.json).
Same private pilot logs and declarations as P23. KDE X11 XRDP only.

### 2026-12-16 · K1 P24 preflight, cancellation between native presses

K1, cand23, 2914e71d, Plasma X11, actual test xrdpKeyboard,
Firefox URL input, active word, five quick double gestures. No edit to
the source under test while running. The P23 rich control bfn1w passed.
The corresponding bfn0w complete trace is stored in
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/bfn0w-refusals.json
and refresh-bfn0w-tray.log in the private logs. Initial suppression
at event 386. First marker at 389, another at 697 about 76 ms later.
After 41 false acknowledgements, six native Backspaces and four
native letters, cleanup cancelled the operation at event 859. The
final two presses became ordinary input at 869 and 889. Confirmed
actual field "прghbd". The same processed-input timeout message
occurred on bfn0z and bfp1u, both row 13. Retain all three failures.

Hypothesis and exact paths in
[the ADR](../architecture/decisions/2026-12-16-plasma-firefox-native-batch-completion.json).
Separate protected integration work for this reported browser
class. The 80 ms generic wait can retire the suppression of a complete
issued batch in mid delivery. No new replay or synthetic confirmation.
Only the existing isolated, pre-qualified Firefox batch can use the
larger bound while waiting for native callbacks. No other session,
client, last-word rules, text, typing, output, authority or installations.

### 2026-12-16 · K1 P23 test and independent WezTerm observation

In the same isolated Mini source at 2914e71d, the original code failed
active-origin in red23.log after all 14 active-word cases passed.
After the P23 edit in the declared Firefox module the old and new
variants passed. No selection, stale history, wrong client, differing
width, unknown replacement or moved final caret is granted a handoff.
Logs under /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/pre23.log
and .affected, .daemon and .arch. 11 focused tests, 211 related
IME tests, the daemon control, 14 active-word tests and the refreshed
architecture graph passed. These sets overlap. Development checks
passed 3698/3698 in /home/ubu/.cache/lay/development/run-9mfg7rb9/RESULT.json.
The local SSH wrapper exited 143. The original Mini process finished
run-y6HxxZ, whose request digest, archive, source, plan and native
commands were checked. No second run substituted.

The private build cand23 uses IME
e51348bd6aa7e58dac3003743e073924189228bb87c63c087f64b832a0fd7965
and daemon ae52c4a469100d2a001543836328b8039f628060b840cce461ed13d3992b8df8.
mf23f passed 8/8 on Firefox. The rich active five-gesture case was
included twice, the plain case once after a separator, and TAB01 and
TAB02 included real mode probes. These are supplementary controls
and no substitute for the full matrix.

Private diagnostics, independent of the browser count:

- The WezTerm XIM fixture xv21w receives the five expected input events.
  It highlights the entire supplied preedit even with suffix-only
  foreground and background, for caret 3, 6 and 0. Only committing the
  prefix separately in the fixture leaves the prefix plain. Bash reads
  "p привет". This is an observation of what the client paints. The
  fixture is not Lay and supplies no terminal edit authority. The real
  cand20 wx21w still highlights only the typed prefix. Tab returns
  "привет ", Space preserves "привет при " and Backspace returns "пр".
  See /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/wez-private.json,
  wez-xv21w.png and wez-wx21w.png. Do not change commit timing to solve
  presentation without a trusted editor and erasure contract.
- In fb20f the private profile without fragments failed 5/6 (four DS05
  and one decoder check). This refutes the claim that the fragment
  detector alone explains this whole category. Keep both paths and
  the two earlier negative follower controls. No controller changed.
- ng21g and ng21x had an unexpected GTK AT-SPI node. ng21k and ng21a
  exhausted the 512-node budget. No verdict on those applications.
  Probe only the PID of a private native process. Never send GetAll.
  Exclude menus from the editor search and verify independent KWin,
  PID, active focus, metadata, caret and selection.

The exact logs are in /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs/.
Keep physical input, user installation and stable release separate.
No changes to production outside P23. No installation or release.

### 2026-12-16 · K1 P23 preflight, first replacement at the beginning of an active word

The combined P21/P22 run-h3wwyv82 passed all 3,698 development
checks and produced daemon ae52c4a4, engine f26822e5. Chrome 150/150
including both cand20 failures. In Firefox bfn1q row 8, the final
word alone would hide four missed gestures. bfn1q-refusals.json
shows an old 2/2 at event 490 and 2/0 on a current, fully keyed
6-character replacement at 561, then 6/6 too late. Its first letter
matches the replacement. Only the private replay evidence, not the
trace's two counts, can establish exact prefix equality.
Scope and refusal boundaries in
docs/architecture/decisions/2026-12-16-plasma-firefox-active-prefix-origin.json.
No modification to the common observer or ownership contract.

### 2026-12-16 · K1 P21/P22 proof before the combined native qualification

Private Mini Plasma X11, actual xrdpKeyboard test device. Complete
cand20 rows at /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/cand20/checks.json.
Firefox 149/1/0, Chrome 148/2/0, total 297/3/0. Of 115 initial XRDP
refusals 114 passed. All three failures were rapid-five. The original
cand19 plaintext case passed. Across cand18/19/20 only 288 cases
passed all three times. Do not mix series. History in Повторяемость.json
at the parent path. No hardware, user-session or install claim.

In the private Mini workspace ending session-recovery-171-q03VFoUP/1724,
red21.log reproduces both new regressions on P20. green21.log shows
both pass after the isolated changes. pre21.log plus its adjacent
.affected and .daemon files report 11 focused tests, 211 affected IME
cases, one daemon case, with active-word 14/14 and the architecture
check. See the two previous decisions. The new managed prefix cannot
authorize edits. The stale Chrome observer remains stale and can never
confirm an edit. Neither test establishes native acceptance.

Alternative DS05 probes on cand20. fo20f 3/3/0, fv20f 2/4/0, fd20f
1/3/2 over six rows each. When the external layout follower observed
a matching decoder, an attempted skip still left 3 first-shift failures
and also blocked preparations. Reject that approach. Never deploy the
private probe. GTK4 and Qt6 editor roots did not expose AT-SPI Collection
in ng20g/ng20x/ng20k, and Kate forked in ng20a. Verify process ancestry
and descend only that PID's accessibility tree. No test input reached
these editors. xv20w delivered literal asdfg without any fixture callback.
wx20w produced no usable XIM messages. Neither confirms presentation.

### 2026-12-16 · K1 P22 preflight, old Chrome observation during one manual result

Two further results on cand20, separate from P21. Inspect bcn0d
row 15 and bcn1d row 10 in the same private evidence directory.
After a native exact range commit both contain a late selection read,
a refused notification_owner with matching path, focus and lease but
a different layout generation, followed by in_flight_context_conflict.
The pending result already passed its is_current check or this specific
failure would not be classified as transient. Chrome caps 9.
Compare only the source and result of this already dispatched operation.
A stale observer must stay stale. C07 files declared in
docs/architecture/decisions/2026-12-16-plasma-chrome-manual-result-selection.json.
Do not broaden which selections, client identities or edits qualify.

### 2026-12-16 · K1 P21 preflight, queued managed appends across a Firefox Reset

Source 2914e71d, codex/session-recovery-172-20261215. P20 dev run
run-2onyrnq_ matched the original remote run-k3V6uR and passed 3,696
checks. Browser actor bfp0d (private Firefox URL, rapid-five, active)
reported a different loss on row 13. See bfp0d-refusals.json under
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence.
Events 185/186 confirm length 4. Two handled letters reached epoch 494.
One Reset armed the 6-letter word. Event 252 retained the first prefix
(5/5). The following 6/6 at revision gap two was rejected with current
identity. The DOM stayed unchanged through five refused gestures.
Treat this as a new C07 observation experiment. Do not waive generic
first-unconfirmed or revision gap checks. Narrow files and proof in
docs/architecture/decisions/2026-12-16-plasma-firefox-queued-reset.json.
Preserve P20 logs unchanged throughout the new experiment.

### 2026-12-16 · K1 P20 source proof and second-word controls

red20.log at Mini 1724 reproduces loss of pending authority before final
observation. green20.log rejected an attempt that presumed a transferable
source token. inspect20.log showed a current previous snapshot and equal
revision/focus/layout in a local stock replay without that transferable
token. green20b.log passed the positive controls plus contradictions, 4/4.
Use a comparison against the same paired local scope and completed
native key sequence before the once-only consumption of the previous
snapshot. This comparison can keep an inert wait. It cannot grant an
edit or grant a source token.

Separate synthetic-only IBus observation mf19f saw a second shape in
the same scope. Stock Firefox rich TAB02 emitted a 7/7 previous-word
surface with trailing NBSP between two actual 16/16 full surfaces. This
explains a possible source of the 7/7 mismatch in fe18f. It does not
by itself prove that earlier snapshot's characters. Check the same-field,
one-separator case with a fully matched native sequence; reject any
interior change, selection, stale owner or unexpected final. Original
refresh-mf19f-tray.log contains only the isolated test scenario. Record
both DS05 failures, one setup block and the seven passes separately.

More controls: tb19g 0/5 and tb19q 5/5 for TAB03. In all five GTK4
failures native Backspace was returned to GTK unhandled after a correct
10/10 snapshot. ts19g changed only IBUS_ENABLE_SYNC_MODE for that test
process and passed 5/5. Do not apply a session-wide environment change.
wm19w 3/5: the actual VisibleTailV3 decoder in DS02/15/16 agreed with
the group even while the open preedit kept lay-ime-ru. The factory id
caught up after commitment. Both post-Tab failures were real and the
decoder did not switch. Keep stricter factory-id results in the release
ledger and record this separate discriminator.

### 2026-12-16 · Matrix cand19 and remaining classes in order of failed transition

Source and pair as in P20 below. Report and all 12 receipt hashes at
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/cand19/checks.json.
The full rerun was 149/1/0 Firefox and 150/0/0 Chrome. Empty 60/60,
during composition 120/120, after Space 119/120. Of the original 115
XRDP-01 refusals, 114 now pass. All 131 baseline successes survive.
All eight cand18 failures pass this time. The sole bfn1r failure
passed on cand18. Do not assign eight fixes to a terminal-only change.
P20 is a new bounded investigation on the fresh event-order evidence.

| Remaining group | Reproduction / next boundary |
| --- | --- |
| OWNER-01 | P20 below. Firefox #8 plaintext editable, normal window, Space and five successive left-Shift pairs. Require each inversion, not parity. |
| TAIL-01 | fe18f rich TAB02. After second-word acceptance one gesture succeeded. A Reset armed 9 chars, then a 7/7 SSI failed before the complete 16/16 SSI. Inspect the separator and the real delayed surface separately from a lagging caret. Keep good bwuf and ct18c controls. |
| ADMISSION-01 | bfp1u iframe and bff0u tel failures did not repeat. Keep the cross-field transfer and native gesture trail even if the latest run is green. |
| WEZ-TAIL, WEZ-XIM | w18w. Separate missing field proof for accepted completion, erase capability, and painted text. No raw terminal control bytes to a destination with unproven purpose. |
| MODE-01 | w18w DS02/15/16 have correct typed probes, but the public engine id stayed RU. Inspect actual VisibleTailV3 decoder in the existing open preedit before calling it a failed handoff. Preserve the stricter check. |
| XRDP-01 native | GTK4/Qt6 bwug/bwuq, each DS16, DS03, DS05, TAB01 and TAB02. Actual destination not proven. The AT-SPI selection controls ng18g/ng18q do not prove an authorized replacement. |
| EDIT-01, STYLE | GTK4 TAB03 leaves a following letter. Inspect submitted Backspace and observation timing. GTK4 and Qt6 visual results differ from the requested continuation contrast. |
| MIXED-01 | Fragment on and off, rich and textarea. Keep literal suffix after layout handoff separate from a real entire-word Space correction and its first undo. |
| DS04 | Initial correction refused for original spelling sample. No undo assertion until initial correction is visible. Extra three-input controls caught the Konsole prefetch miss before the gesture. |
| SETUP, G1 | Two Firefox textarea setup failures in bwuf and six blank controls on a different private GNOME session. No inference about the running desktop. |
| Field transfer | fl18f/s/c passed. Maintain both focus directions, previous profile and held Shift in future checks. |

No release or changes to the user's sessions.

### 2026-12-16 · K1 P20, stock Firefox delayed first replacement, before editing

Field integration, Plasma X11 on a private XRDP keyboard. Scope
2914e71dbe54bc614e6e610c050788fb15c3f154 plus cand19, daemon
ae52c4a469100d2a001543836328b8039f628060b840cce461ed13d3992b8df8,
engine 6f32a222c4c764a67fc8fa691bdaeb6ff027af2698cd14ed2e4f85e640f572ed.
The previous terminal experiment passed 190 affected controls and 3695
development checks in /home/ubu/.cache/lay/development/run-f4gfv26a/RESULT.json.
In td19k/g/p all three initially corrected words now alternate correctly.
td19t corrects two of three. Before the third comparison one trial has
no correction to invert. Retain the failure even though the other
gestures pass. No change to spelling, rank or asynchronous time budgets.

New observation in bfn1r, row 15 of 25, rapid-five after Space,
events 557, 571, 642, 654–659, 668, 685 and 721 in
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/bfn1r-refusals.json
and the matching private refresh-bfn1r-tray.log. A complete replacement
was processed. SSI exposed a four-character intermediate at caret two
before the exact seven. The first loss of proof occurs on the intermediate
Reset, before the next gesture. Hypothesis: the adjacent earlier actual
source and the complete native key sequence can establish strict target
progress even when no smaller target snapshot arrived. Prove that with
the actual callback ordering. Never grant a receipt for that partial view.
Scope and controls in 2026-12-16-plasma-firefox-native-progress.json.
No installation, no terminal or document delivery change.

### 2026-12-16 · K1 full cand18 matrix and three separate escalations

Primary checks on the exact pair recorded below, at
/home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/cand18/checks.json.
Firefox 143/7/0, Chrome 149/1/0, total 292/8/0. Of 115 original
XRDP-01 cases, 110 now pass. Original outcomes map to 129 fixed
failures, 35 formerly blocked and 128 kept. Three former passes fail.
These are not 115 remaining isolation refusals. bfp1u crosses a
processed input timeout at row 13. Rows 14 and 15 then pass. The
five iframe refusals start at row 16 with a separate admission
refusal. bcn0u search after Space and bff0u active tel each miss
a rapid sequence. Capture individual traces at the end of the run
before drawing conclusions. Never average retries into the 300.

ct18c 12/12 incl iframe-rich. bwuc 18/18 and bwuf 14/2/2 include
8/8 Tab plus Double Shift pairs. fe18f 7/9 misses the second action
on TAB02 with a valid bridge token but neither manual permission.
Keep this intermittent failure visible. DS05 also fails at first undo.
fl18f/s/c focus transfers all passed.

Bash controls w18g/p/k/t pass 10 each and cannot establish DS04.
w18w passes DS01 and TAB03. Three text results are correct but KDE
and IBus disagree in English. DS03/DS05/TAB01/TAB02 and visual
continuation fail. Do not equate any terminal with an ordinary
Ptyxis launch. Tighter counts in Терминалы.json. red19.log proves
no second action in terminal_repeat_is_bound_to_the_same_native_erase_field.
The new isolated KDE implementation passed pre19-active 14/14
and 190 targeted IME checks. Await the broader gate and real clients.

### 2026-12-16 · DS04, separate native terminal spelling return

td18k on cand18 confirms the initial correct word, first undo and
the wrong second key action (terminal transcript, private driver,
and control/r4/td18k.png). Fresh two-gesture input avoids learning
from a previous manual return. Three distinct typos became English
after first returning to the typo. The lifetime trace consumes the
correction once and reports missing on the next gesture. The KDE
spelling-return owner currently requires an external document
snapshot that the existing native terminal executor does not have.
[Decision](../architecture/decisions/2026-12-16-plasma-terminal-correction-return.json)
limits the proposed extension to the existing KDE record, no new
proof of output, controller or mutation. Retain the original DS04
precondition as blocked until the expected correction actually occurs.

Other private experiments on cand18: ng18g and ng18q proved the same
field and real selection [0,7) on GTK4 and Qt6. This is a capability
probe, not a Double Shift pass. wl18w read the exact completed word
including its space but not the in-progress letters, so the active
screen cannot be treated as an editor in general. xt18w showed that
an isolated IBus fixture forwarding key events to XIM could erase
text. This was not a Lay route and is not authorized by the existing
terminal single-frame contract.

### 2026-12-16 · TD125 and SEARCH-01, first successful controls

pre18-active 14/14, 6 focused IME checks, one daemon control,
163 affected IME checks. 1724/pre18repeat.log.1–90 all passed
using binary df636be1ef05. No test disabled or expected failure
added. Development-only 3694 passed. Report
/home/ubu/.cache/lay/development/run-ydiv6owi/RESULT.json.
Isolated release-mode cand18 pair on Mini, daemon ae52c4a4, IME
ca300bd2579f16201443387ce9e5b1509b8ca6c339790f5ea07f93f207762461.
In ck18c Chrome search GetText still exposed the deleted letter after
the caret at 7. Both actual browser changes now passed at 55.5 and
54.9 ms, including the follow-up key probes, without accepting that
stale text as an edit. ck18c, cn18c and cs18c total 10/10 focused
controls. Includes one five-gesture series and both textarea Tab
sequences. The real suffix negative is in ri16c and unit controls.
No user install, no qualification of other clients from this subset.

### 2026-12-16 · TD125, distinguish a new request from a Space read

Same baseline as below. 1724/trace17a/51.stdout confirms same=true,
before_push=true, material 1 both times, register_unavailable then
stale_lease. The final optional US schedule can invalidate an already
current generation on try_lock contention. Limit edits to the shared
lookup, test and manifest paths in [the preflight decision](../architecture/decisions/2026-12-16-space-ready-lookup.json).
Keep the read and all gates. No input event handling or output change.

### 2026-12-16 · TD125, intermittent exact lease rejection in the release control

cand17 source before a native build, archive a060a89ba2b156a24caea1bafc2312a269ea920c23bbdbe216e22dfaa6136fd9.
Mini 1724/dev/run-g977IW/verified-run.log failed at td125_level_modifier_wire_order_preserves_owned_word_and_space_lease.
The second ready lease is installed before release of n. The next
Space produced literal ghbdtn. Mini 1724/repeat17.log.{21,22,24,31}
reproduce in 4 of 60 independent test processes with no source changes.
repeat17dbg reproduces 4 of 70 but exported no trace. Check whether
the injected decision overlaps asynchronous work or a release actually
retires the slot. Separate disposable test copy only, no runtime edits
or install. Do not retry the gate until the first divergence is explained.

### 2026-12-16 · SEARCH-01, exact native line versus stale composed letter

bcn0v 24/1/0, bfn0v and bfn1v 25/0/0 each on cand15. These 75 are
a subset, not a new 300. For search ms15c proves tag and input type.
sc16c gives the stale GetText value at offsets 0–8 and the actual
GetStringAtOffset single line 0–7 with no character at 7. ri16c
retains a real Cyrillic character at 7 and reports a line 0–8.
Keep the final strict source comparison intact. See [the decision](../architecture/decisions/2026-12-16-plasma-chrome-search-line.json).
xt16w rejects BS in XIM just as xt15w rejected DEL. wl16w timed out
during a CLI diagnostic and is not evidence of an editable line.

### 2026-12-16 · Reject the WezTerm target experiment, keep Firefox first append

Private Mini cand15, run-gzi5zol4, 3692 development checks passed.
Release-mode fixture daemon bd03f755 and IME 91409aae were used only
inside a private Plasma X11 desktop. The 14 active-word checks and
148 affected IME tests passed. rx15f on the Firefox rich editor
advanced from 5/9 to 8/9. DS16, DS03, TAB02 now succeed. DS05 still
fails at the first return. fl15f, fl15s, fl15c passed on focus
transfers. Chrome sx15c passed 12/12, including both Tab sequences.

WEZ-TAIL is upstream of the destination. wa15w shows both Tab
accepts with the right Bash text but ManualToggleV3 selected the
empty daemon buffer. wr15w fails DS05, TAB01, TAB02 and VIS01.
Its frame shows a highlighted literal with no continuation. xt15w,
a different test engine inside the disposable XIM session, proved
that the standard DEL run is dropped, resulting in both strings.
This last probe tests the transport only. Do not infer success from
TTY dimensions or send control characters to an unqualified client.
The WezTerm extension was [rejected](../architecture/decisions/2026-12-16-plasma-wezterm-xrdp-rejected.json).
Restored xrdp_browser.rs from the exact run-7z1__dqr snapshot after
verifying the preimage matched run-gzi5zol4. SHA-256 now
4d7df6eb09846c93730821b3dc6296b0cdb63d565999923f95aedfb40af872b8.
No live install. Original receipts stay in the pilot log directory.

### 2026-12-16 · XRDP-01, WezTerm after Tab and TAIL-01 source results

Private cand13 finished 300 KDE browser cases, Firefox 133/1/16,
Chrome 132/3/15 (pass/fail/blocked). 111 of the original 115 XRDP
failures passed. Keep the 24 URL/email setup blocks distinct from the
7 other setup blocks. sp13c/f and ma14c/f have now established the
actual native terminal space in both types. Email DOM trims that space.
Require the independent native check alongside DOM in the next run.
SEARCH-01, Chrome search leaves a selection when a cancelled letter is
still present in the native read. sw13c and sd14c show the stale z even
at 1.5 s. Preserve the final exact text comparison. One Firefox URL
five-gesture timeout remains. Do not mix the 300 cases with RFB or
supplementary scenarios. TAIL-01 private IME case failed at space14-red.log,
then passed with its neighbors in space14-check3.log (9). Client pending.

wt13g, wt13p (explicit Ptyxis launcher), wt13t, wt13k confirmed the first
and second Tab and subsequent manual round trip in Bash. In we15o,
we15i, we15j the two direct manual controls pass, both post-Tab cases
fail. we14b did not launch, we14c disabled XIM, neither is positive evidence.
wm15w proves the original master and real client give exactly `hi 235`.
Only add the exact stock target in [the WezTerm decision](../architecture/decisions/2026-12-16-plasma-wezterm-xrdp.json).
Evidence under pilot/logs, no installation.

### 2026-12-16 · TAIL-01, first letter of a following word

Scope and baseline are in [the Firefox first-append decision](../architecture/decisions/2026-12-16-plasma-firefox-first-append.json).
Keep the cand13 archive immutable. The rf9w row 3162 field is
`привет проверка\u00a0` with caret 16 and no selection. In WITNESS 8
the first trailing NBSP is confirmed at indices 248–250. The first
append receipt at 268–271 has one confirmed suffix character, and the
last receipt at 363–365 again observes a closing NBSP. The final
delegation at 410–412 has no exact usable source. Hypothesis for
TAB02 and DS16 only. The first settled append needs to acknowledge
the preceding, formerly trailing separator. DS05 uses different
provenance and needs independent evidence.

Use the existing presentation owner after an exact matching receipt.
Do not globally loosen snapshot comparison or translate all Unicode
separators. The negative control is the same letter under a changed
prefix and a distinct client. Treat both9 and cand13 as independent
client controls and preserve any previously valid gestures.

### 2026-12-16 · CAP9-02 and FIELD-LEAK-01, first client observations

Run ID run-7z1__dqr, development only, 3691 selected, PASS. The focused
red receipt cap13-red.log failed at installation of the exact native
document ending in a nonbreaking space. pre13.log and pre13.log.affected
on Mini include the positive and negative controls. Check the
active-word receipt at 1724/pre13-active. Built a private candidate
cand13 with 20 jobs, daemon ae52c4a4, IME 69c6c499. No live install.
Exact log and actor hashes under the original pilot/logs directory
(`/home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs`).

* Chrome ca13c 5/5, cx13c 12/12. Prior cap10x 4/12. This time plain,
  rich and iframe-rich kept the two reversals, five-target burst
  after Space and both Tab plans, including the control key, all
  intermediate targets and the independent first gesture.
* Firefox fq13f 5/5. fa13f and fa13s kept the incomplete first word
  in A. B remained empty, then accepted its own six-letter input
  and two reversals. The returning caret in A was at offset 4.
  The independent Chrome fa13c control passed.
* gc13f shows a visible first letter with the actual Firefox
  character bounds. Keep SIZE-01 open for the smaller and elevated
  suffix of the second word. gc13c still underlines the prefix.
  The single-application Alt+Tab frame does not certify blur. Use
  fa13f, fa13s and fa13c for actual inter-field transfers.
* Repeat all K1 cases against the same candidate. The existing
  24 sanitized URL and email setup blocks need direct observation
  in a distinct experiment. Do not waive the final literal Space
  or reclassify the template. The selected field and focused
  process must remain independently verified.

### 2026-12-16 · Failed CAP9-01 combination, independent Firefox transfer

Dev run-s1p5b939 PASS 3691. Artifact cap10 IME f0888e55, daemon ae52c4a4.
Reject these bytes. cap10c is 5/5 including both textarea completions.
cap10x 4/12. The two rich controls expose the closing NBSP and lose
the first reversal and burst. Prior both9 first gestures worked.
See [CAP9-02](../architecture/decisions/2026-12-16-plasma-chrome-space-presentation.json).
Preserve exact comparison, first reconcile only a proven final Space
through the existing Chrome presentation owner. Global equivalence
would accept an unrelated edit. A second writer would bypass the
verifier. Guard the precondition and all final comparisons. No new
timing allowance. Retain both9 if rich gestures still regress.

GTK4 and Qt6 show the corrected suffix when visible at pri0 and pri1,
via gh11g and gh11q. Qt6 had no suffix on the first p0 frame.
gh11c shows native underline. gh11f paints over the first prefix.

See [FIELD-LEAK-01](../architecture/decisions/2026-12-16-plasma-firefox-blur-projection.json).
In fa11a on the 1.0.171 binaries and fa11b on both9, both fields
finish with the four letters intended for A. Browser events show
compositionend and focusout in A, then focusin in B with zero
characters, followed by trusted insertText in B. For both, the
trace contains SSI at 180 and commit timing at 186 before Reset.
The Chrome control fa9c passes. Preserve the actual prefix while
preventing another transfer by an uncorroborated field projection.
For confirmed Firefox only, keep the already owned preedit on its
existing lifecycle. A literal transfer on blur risks leaking text.
Forcing direct commits on every first letter changes all subsequent
undo and completion paths. Keep the existing renderer for the precise
Firefox hint anchor when it can be measured. A missing measurement
is not a permission to paint over the prefix.

These isolated experiments retain one reducer and one output owner.
Neither changes lattice retention, ranking, model reloads or deltas,
cache keys, feedback, learning, text rights or the wire protocol.
Budget the extra verification on actual candidate projections only.
Use the bounded reader without retries outside its current deadline,
without unbounded allocations or a new observer. Recheck the live
token before publication and withdraw stale geometry. Reject a
lost prefix, extra output, latency overrun or changed field. Preserve
terminal, Chrome, other desktop and LibreOffice controls separately.
Pin both candidate source differences before the next experiment.

Six supplemental URL burst to phone setups cl9* have KDE US, XKB US
on all three devices and IBus RU at 300 and 750 ms. mon11c/f show
the external follower abstains while the IME owns the word. On the
next field the XKB group is already correct and no group-change
notification is emitted. Never switch engine underneath a live word.

### 2026-12-16 · Generic inline suffix projection in Plasma

Scope [SIZE-01 and STYLE-QT](../architecture/decisions/2026-12-16-plasma-entry-suffix.json).
Inspect the raw VIS01_p0 / pri0 / pri2 / tab / focus captures in
pilot/frames/bw9g and bw9q. GTK4 has an oversized suffix, Qt6 black
on white on a white field. The anchor contains widget height in
GTK4. The old two-line threshold can double the font. Fix only
scripts/lay-kde-tray.py with tests/test_kde_ime_startup.py.

Fit the label inside the reported area at the theme line height.
Scaling every reported rectangle retains the oversized case.
Asking every client for a font would add transport latency, stale
identity risk and new per-client states. Keeping one Qt projection
costs one metrics lookup per changed frame and no growing allocation.
Explicitly preserve the fixed-cell and Firefox paths. On a field
using a larger custom font the theme may be smaller. Check real text
beside each hint. Discard if earlier text is painted or on a wrong
active field. Revert the isolated renderer change on failure.

There is no new owner, writer, thread, IPC, cache or executable.
No change to the replay tail, evidence deadlines, learning, feedback,
model packages, reloads, lattices, ranking or mutation permissions.
Existing revision and owner invalidation still hide stale frames.
This renderer-only change can be removed without migrating any state.

### 2026-12-16 · K1 full comparison and CAP9-01 source falsifier

Baseline 2914e71d, candidate both9, private Plasma X11. The fixed 300
went from 131 PASS, 134 FAIL and 35 BLOCKED to 244, 25 and 31.
All prior passes held. Among the original 115 XRDP-01 cases there are
94 PASS, 19 FAIL and two missing prerequisites. Across all scenarios
the word in progress is 120/120. The 24 failures in Chrome are
round-trip after the intervening z and Backspace. The parallel 24
five-gesture sequences preserve the space. Do not mix sanitized
trailing space, missing focus, or setup layout with transport failures.
Ptyxis passed with the opt-in launch profile only, see pt9e. Its
unmodified async launch remains a separate defect.

Firefox bfn19 row 617 is an isolated rich iframe burst. The first
unmatched callback is 4870 (timeout before actual key ingress), then
4871 is admitted but settlement refused after Reset 4874 arrived.
4872 onward receive timeouts including two Resets. Later Reset 4904
has no predecessor. Do not widen the 1ms deadline or reconstruct
authority. This differs from losing an earlier Reset on blur. In
bw9f four out of four rich failures instead rejected VisibleTail
capture without field identity. Capture per-row traces for them.
The existing end-of-session trace rotates before these rows.

CAP9-01 failed the old implementation at the new positive assertion
(cap10-red.log). With the change, 1 exact, 14 active and 76 selected
tests pass (overlapping, cap10-green.log). No native acceptance yet.
Local records live under /home/ubu/.cache/lay/development/gnome-kde-fields-20261215-1797338382476/pilot/logs,
with browser comparison in /home/ubu/Документы/Lay/Double-Shift-KDE-2026-12-15-2/evidence/checks-9-B.json.
Mini logs are under /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724. No install, publication or change
to the decision layers.

### 2026-12-15 · CAP9-01, closed word and empty daemon buffer

2914e71d, Mini candidate both9, private actor inputs and lines in
pilot/logs/refresh-{bx9c,bcn09,bcn19}*. The actor did not match
lay-diagnose's receipt format, see control/r4/report-bx9c-first.log.
The eight ordinary Chrome fields where a space survives accepted the
first reversal. After z then Backspace the second gesture sees no
daemon word. With Tab the first gesture already has this problem.
bx9c shows a 9-character local mirror but capability 9 and no SSI.
In all eight fields an uninterrupted five-gesture series succeeds.

Try only the observation in [CAP9-01](../architecture/decisions/2026-12-15-xrdp-chrome-manual-observation.json).
Require an already admitted, idle, complete word and an independent
exact read before existing native admission. The daemon must not
reconstruct physical history from IME memory. No change to actions,
verifier, executor, IBus capabilities, other desktops or applications.
First falsifier is the same five cases in bx9c against the same caps.
Inspect actual caret, group, decoder and rapid sequence. Reject the
candidate on lost first gesture or ordinary input. No release authority.

### 2026-12-15 · XRDP follower and field identity fork

The red Reset test now passes with all 9 focused cases (focus7-check.log).
The shared change does not establish Chrome acceptance. Both6 receipts
wx6s (private watcher observes but skips only during gesture) passed
both Firefox cases, wx6f (same watcher writing) failed both with two
US activations apiece. This is diagnostic evidence only. Keep the
watcher enabled in every qualifying run. The native rows remain out
of schema as reported in control/r4/report-wx6*-diag.log.

In wx6w the XIM app has not yet registered. The initial IBus field has
capabilities 41 with no observed text. Require positive X11 WezTerm
identity even in this transient case. In wx6p all three XKB groups read
1, IBus emitted decoded я with handled false and Bash received z. Check
the same follower distinction and a no-gesture control before proposing
a change to terminal input. Compare a confirmed switched group before
the following physical key. No changes to the working follower.

### 2026-12-15 · ADMISSION-01 red control

focus7-red.log (Mini 1724) proves Denied on the received passive FocusIn
only with already matched Reset, not on the original blur case. The call
through reset_for_ibus_soft_reset_retiring_owned_source cannot reuse
the source with a pending ticket. Narrow the cleanup to observed blur
of the very same owner and activation after reset. Retire the entire old
word. Preserve metadata only, via the existing pending-ticket cleanup.
The missing/invalid callback path retains generic revoke.

### 2026-12-15 · ADMISSION-01, received Reset before a queued blur

The [preflight](../architecture/decisions/2026-12-15-received-reset-blur.json)
keeps 2914e71d and all independent experiments. In the 12 original
browser actors, acn0b, acn1b, acp1c and acf0b account for all 26
revoked lifecycle marker refusals. Each has a FocusOutId callback
timeout. Gesture and case counts differ. The report reader rejects
the native rows in control/r4/report-{acn1b,afn0b,acf0b}.log as
unsupported. Use raw per-gesture events and admevents.py. Test whether
the Reset already authenticated for the retiring owner redundantly
revokes metadata on local mirror cleanup. Rejection criterion is any
transfer of the old source or unverified reactivation.

### 2026-12-15 · TERMINAL-01, direct VTE child and line finalization

dx4g and dx4p prove an InputOnly child of 1×1 at the active client.
dx4w shows tail_chars=1 after a delivered Enter while the daemon
records an empty new line. Check the [narrow follow-up](../architecture/decisions/2026-12-15-kde-terminal-focus-proxy.json).
Keep the desktop check exact. Refuse an ordinary child, unrelated
PID or an uncommitted composition. Preserve tr4g, tr4p and tr4w.

### 2026-12-15 · XRDP-01, browser frames under physical isolation

See the [integration decision](../architecture/decisions/2026-12-15-xrdp-browser-key-frames.json).
On xm7f and xm7c the real field and IBus both recorded erase, letters
and separator. xm7q received them and xm7g did not. The latter was
tested on the focus child and its owning window. Do not select by
application name alone. Test the existing executor, using the original
XI2 master and client-directed frames only for recognized X11 browsers
and manual Double Shift. Keep the existing foreground and isolation
requirements. Separate the source verdict from native end-to-end results.

### 2026-12-15 · TERMINAL-01, absent confirmation on a blank prompt

The [decision](../architecture/decisions/2026-12-15-kde-terminal-layout-only.json)
keeps terminal qualification for native word input unchanged. dg4g, dg4p
and dg4w show three different focused clients with no receipt. Test
whether an independent read of the X server's local PID, client class
and actual executable can qualify just the empty V3 layout command.

The frozen terminal-only revision run-w4ku3grw passed 3,690 development
checks. d4d942b7 is not accepted. tr4g and tr4k reject the terminal
window after executable validation, tr4w yields я then я and delegates
the second gesture to WordBuffer. The analyzer rejected this XI2
format (control/r4/report-tr4*.log). Compare actual focused XID and
direct parent with active window and process ownership. For WezTerm
compare live composition and retained tail after Enter to the first
gesture. p6i demonstrated that keypad Enter can delimit the observation,
unlike main Return. Keep that separate.

### 2026-12-15 · XRDP-01, queued keys and client delivery

On 2914e71d plus retained a5c514bc, native_input/x11.rs refuses the
grab before playback. Test whether freezing the existing master
preserves two independently sent keys while a window-directed X event
reaches the same focused private control. Require 1 → 14 → 1423 → 14235,
same PID and focus, no other master, no slave detachment. A lost
or ignored event is a rejection. This actor-only experiment has no
runtime authority and is separate from the terminal identity observation.
See the [handoff](lay2-handoff.md) for the pilot path and input hashes.

Rejected as a general transport. xm4q and xm5c yielded 14235 but xm4g
and xm5f yielded 1235. All four preserved both remote keys. Queue
isolation and event compatibility are separate questions. xm4f/c
had an actor syntax error before the browser opened. No product change.

Next distinction on the same actor. A key event mask may leave the
window creator out when GTK selects XI2 only. Test NoEventMask against
the same focused window and inspect its selected masks. Keep the two
queued inputs and all four clients as independent controls. Separately
compare private Ptyxis line input with and without its IBus module to
distinguish an IBus loss from fixture or emulator behaviour.

The window-creator test changed Firefox from 1235 to 14235 (xm6f).
Chrome and Qt6 retained 14235. GTK4 still gave 1235. GTK4 and Firefox
have unnamed focus children without a selected core event mask.
Next check a real erase and typed pair on the proved recipient, frozen
with two queued keys, together with the actual IBus event stream. For
GTK4 alone compare the owning top level to the focus child. Keep
actual input focus unchanged. No runtime fallback.

### 2026-12-15 · OWNER-01, independent blank control check

The current [handoff](lay2-handoff.md) records the six DS01 failures
and bus evidence. [Decision](../architecture/decisions/2026-12-15-kde-empty-field-layout.json).
Observe the actual control separately from a word read. An empty mirror
is insufficient to toggle. Keep V3 as the only hotkey owner.

Verdict on a5c514bc. All 3,689 development checks passed on Mini.
The activated cold Firefox attributes and Keyboard Layout observation
resolved all six DS01 failures. K1 matched set 2/11 to 8/11, G1
controls unchanged. No general text or release acceptance. See the
first section in the handoff for artifact paths and method. Record
the 115 XRDP isolation failures in the 300 browser cases separately
from the 16 Chrome context denials and three NotHandled in Firefox.
After Tab the independent 12-case set shows 11 isolation refusals
and one unknown source. Do not infer a future candidate's outcome.

### 2026-12-15 · XRDP-01, exact committed word

Baseline 2914e71d. See [the decision](../architecture/decisions/2026-12-15-xrdp-exact-field.json)
and the [pilot input manifests and first failed transition](lay2-handoff.md).
Test whether the existing exact surrounding executor can finish the two
manual flips on Plasma XRDP. Do not retry unisolated replay or infer a
valid word from the keyboard, highlighting or daemon buffer alone.

Rejected. Local replacement bypasses mandatory delegation. XRDP
slave isolation lost digits 2 and 3. See bxg, bxq and xi2 in the
handoff. Preserve the active physical isolation requirement.

### 2026-10-29 — empty-preedit source PASS did not establish live root

Owner: kde-firefox-owned-append-caret-map-2026-10-29.md. Earlier source1134PASS
and native short2PASS cannot certify an unexecuted new branch; retained22 gives
19PASS2FAIL1BLOCKED. Preserve the receipts and source, withdraw only this
unaccepted overlay by frozen hash checks. Installed diagnostic IME0a26 remains
until next verified replacement; accepted daemon freeze-focus fix stays.
First current plain Tab failure is before all decoder probes: handled sixth
CommitText -> actual6chars/caret5 SSI -> receipt rejection -> Reset -> exact6/6.
Reuse existing owned-append/strict-prefix lineage, not a new owner or retry.
No new source or native acceptance for this corrected hypothesis yet.

### 2026-10-24 — gate follow-up: common KDE presentation leak found

Receiver-order fix passes its existing positive and revocation tests. Heap-bound
fixture futures pass the previously overflowing test on its original stack.
Focused v1: 1084 checks, 15 FAIL; v2: 1084 checks, 14 FAIL. Attempts to adapt
owned-pair fixtures to stock commits/capability downgrade are rejected: they
changed the intended protocol and capability revocation correctly removed proof.
The original pair fixture/assertions have been restored byte-for-byte.

Source comparison with 5b3c6c5d identifies the actual shared regression: KDE
literal-prefix acquisition/retirement runs for all desktops. Restore previous
non-KDE behavior through the existing resolved presentation boundary, keep KDE
behavior, and add one actual key/observation contract across four desktops.
Existing KDE stock tests select KDE explicitly. Decision:
`2026-10-24-literal-prefix-desktop-scope.json`. New verification pending; no
native acceptance or installation is claimed by these source results.

### 2026-10-24 — full release gate: first receiver observation loses a live receipt

Baseline a8fbda3c plus the three security lockfile patches. Full hermetic run
`/home/e/.cache/lay/development/weekend-full-tests-20261024.log` reaches the
previously hidden failures after inventory regeneration. First proven defect:
`td159_exact_manual_observation_order_preserves_current_lease`, late SSI case,
fails on its first matching observation. `observe_external_surrounding_text`
sets callback_observed before capturing the current inherited manual receipt;
that capture consequently rejects the still-current receipt. Hypothesis:
capture before publishing callback facts, then use the existing matching-text,
owner, revision and unchanged-expiry refresh path. Do not relax receipt guards.

The repeated closed-source test also aborts from stack overflow. Bound nested
fixture futures on the heap, retaining the default stack, timeout, production
calls and all assertions. Pair tests additionally need an explicit GNOME inline
fixture instead of relying on the host desktop. Tests writing config under a
masked cache result directory will be rerun outside live-data masks, not given
write permission to live data. Runtime remains untouched. Verification pending.

### 2026-10-24 — KDE unavailable observation: retain only admitted literal input

CORRECTED first failure after selected44(36P/6F/2B,110.789s):all45transient
retention gates are TRUE. The next admitted key's successful read is rejected
by native install because desktop receipt identity differs while every AT-SPI
field component matches. Do not weaken the transient predicate. KWin provider
renews a local lifetime embedded in identity after errors;raw-ID components
not yet observed,so only a tightly constrained forward same-window recovery
is proposed. New owning decision2026-10-24-kde-native-field-transport-continuity.json
requires fresh current canonical/native proof,PID/bus/KWin-owner/window UUID/
AT-SPI identity equality and nondecreasing existing provider lifetime. Strict
provider and notification identities remain unchanged. RED tests added for
the actual fresh-install guard and following production key router;no runtime
change yet. All code remains in the KDE folder;common hooks still unapproved.

LATEST native verdict:ad5e full220153P/25F/42B,not accepted.13F->P but16P->F
versus6e45. All14manual failures still show5tracked versus6actual letters.
The claim that two short-run adjacent error/commit records proved the same
callback is withdrawn.49native+1desktop source PASS is a flat helper contract,
not a reproduction of the actual failed legacy key callback. Source now adds
opt-in transient_input_gate metadata for the exact refusal clause,without
changing predicate order/calls or authority. Diagnose token/scope/handoff/
notification ownership first;do not drop guards or repeat the helper-only claim.

Measured KWin5.24.7 UnknownObject /1 three times in short20 diagnostic14P/4F/2B
on installed42ab,48.377s. Busy not observed;script-ID lifecycle collision is
upstream-supported but not independently captured. Do not repeat a Busy-only
fix or increase timeouts. Earlier full row2 proves an accepted key is delegated
without a managed receipt after flattened native_no_desktop;later manual refusal
is correct. New decision2026-10-24-kde-native-observation-input-isolation.json
keeps existing canonical input ownership,clears native edit/display proof on
unavailable KWin observation,and retains ordinary managed key history only for
the same live owner. Known field/window/owner/selection changes still revoke.
No common dispatcher,correction,verifier or executor changes.

RED run-J6gkKn/localrun-1b6lydbo:623P/17F,two exact failures at the old refusal.
GREEN run-aEBiNt/localrun-1k5v07l1:626P/15oldF,49native+1desktop PASS,same
TD121 coverage error. Semantic control commits one literal key,no delete/forward,
checks stale versus fresh native snapshots,UnknownStart unchanged,11owner guards.
800Rust-file comparison proves only3KDE files changed since42ab. Build running;
native functional proof NOT_TESTED,installed42ab remains diagnostic. Full220
latest6e45 is157P/22F/41B,not overwritten by short diagnostics. Upper omnibox
geometry FAIL remains separate;common-release proposal still pending approval.

### 2026-10-24 — KDE Chrome Space refinement: native aggregate not accepted

Installed6e45 private1.0.94.1 frozen full220 is157P/22F/41B, compared with
previousDFA163P/19F/38B. Retain15PASS->FAIL,12FAIL->PASS,3PASS->BLOCKED;do not
present this as a stable improvement. Source canonical-word preparation has
47native controls PASS,unchanged15baseline failures/TD121 coverage error.
Owning evidence:desktop-presentation-isolation-2026-10-23.md and remote
chrome-941-space-word-proof-full-20261024. In exact manual row2 the first loss
is accepted press242/native_no_desktop2460us while typing в;release243 is
refused_timeout. Native actual word6chars versus managed5 explains the later
context_authority refusal. Do not weaken that refusal or assume why KWin read
failed. KDE desktop adapter drops the error;metadata-only opt-in trace added
there preserves the same result. Diagnostic not yet built/installed. No replay,
ownership,revision,timeout or delivery rule changed. Upper omnibox geometry
FAIL remains separate;two common release hooks still require the pending scope
decision. No Harness2/agents/GNOME changes or publication.

### 2026-10-22T03:41:23.274890+00:00 — v61 source463/463PASS; final scoped Harness2 review running

Remote fixed proof `stock-replay-v61-reset-affected/result.json`:463PASS/0FAIL, execution97.597s. Complete gate `stock-replay-v61-reset-source-gate/result.json`:PASS, architecture receipt PASS, diff check PASS, wall163.822s, ended2026-10-22T03:39:48.060203UTC. The same fixed denominator includes all4 unchanged regressions exposed by the two rejected variants.11focused controls PASS. Restoring the existing computation branch fixes ordinary Reset without allowing unproved completed replay; no request/edit route or authentication owner added.

Harness2 projectlay2 task `20261022T034019Z-2e25183e`, gpt-6.1-sol/xhigh, per-run480s; frozen13complete functions incl2full tests,36421inputbytes, `stock-replay-v61-refresh-final-review-r2/`. RUNNING, not accepted yet. Report expected at `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261022T034019Z-2e25183e/report.json`. Install only after independent report/input/current-source verification. Then remote engine-only build/install and6 short native Writer rows. Runtime still v60b, native v61 NOT_TESTED; Chrome prefix underline FAIL remains open, accepted Kitty preserved. Release/updater/GNOME/full browser matrix not revalidated.

Regular read-only upstream check2026-10-22T03:38:58.441348UTC:5open PRs, #68zbus5/5CI, #67rayon4/5, #66sha2 3/5, #65serde_json5/5, #64arboard3/5. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/upstream-pr-review-20261022T033858Z.json`. No merge/close/message/dependency change.

### 2026-10-22T03:36:13.639936+00:00 — v61 bounded replay guard: preserve the pre-existing computation branch

Measured source result: `stock-replay-v61-bounded-affected/result.json` is461PASS/2FAIL of463 (96.09s execution). The previous two replay-refusal controls now pass, but `firefox_bridge_publication_survives_shift_received_after_reset_suffix_binding` and `td121_current_metadata_unproved_release_only_retires_the_handled_press` fail at the first manual RPC (NotHandled instead of the prior pending read). Both unchanged fixtures have ordinary context-reset computation authority and no completed replay. The new missing-SSI condition unintentionally applied the stock completed-replay restriction to both branches of `context_reset_rereceipt_manual_wait_allowed`.

Chosen minimal correction: explicitly preserve `context_reset_rereceipt_computation_allowed()` inside that condition. Its existing exact-replay quarantine excludes completed replay; completed replay still needs exact-refresh capability or an already queued authenticated read. Alternative reverting the whole condition is rejected: it reintroduces the proven premature replay handoff. A new branch-specific queue/owner is unnecessary. No test assertions, receipt validation, token/lease/epoch/deadline or delivery route changes. Expected effect is only restoring the two established reset paths, not granting edits from missing SSI. No allocations, timers, cache/package, candidate/ranking or learning changes; one existing pure predicate is reused. Verify11 focused controls (all9 prior plus these2), then the same463 fixed proof. Failure rejects this correction. Runtime remains v60b PID1994712, SHA82d751b1ea32e0736a115392bb13948bd46aa364bd76b94868caa96494f2c245; source PASS is not physical-client PASS. Native/install/release/updater remain NOT_TESTED for v61.

Receipt root: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z`; runtime authority unchanged. Rollback boundary is only the added ordinary-computation alternative, preserving source-prefix A and all established refusals.

### 2026-10-22T03:28:51.078049+00:00 — v61 unrestricted refresh rejected; bounded refresh9/9GREEN

Fixed affected gate463:461PASS/2FAIL, receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-replay-v61-affected/result.json`. Both original assertions remain unchanged: `td121_inherited_full_prefix_refuses_contradictory_final_receipt` and `td121_native_replay_progress_never_authorizes_pre_final_manual_effects`. The unrestricted capability extension permitted a partial SSI request and an immediate manual handoff from missing SSI; never installed, archived `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/rejected-unrestricted-stock-refresh-v61/`.

Causal ablation restores only exact-refresh eligibility while retaining real-source-prefix fix:8/8PASS (`/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-replay-v61-ablation/result.json`). Source-prefix fix preserved. Bounded replacement requires a prior whole source surface or whole replacement word without its boundary for ordinary-client reads. Missing/partial SSI cannot start a manual gesture; existing queued wait retains its700ms deadline. Exact-refresh sentinel behavior unchanged. Focused9/9PASS, including both previously failed unchanged controls; compilation12.89s/execution2.19s. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-replay-v61-refresh-bounded/result.json`.

Next: rerun the same463proof after architecture refresh, then final bounded Harness2 review; no candidate installation before these gates. Live remains v60b. Upstream read-only rechecked2026-10-22T03:20:54.931121UTC:5open PRs68/67/66/65/64; CI5/5,4/5,3/5,5/5,3/5. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/upstream-pr-review-20261022T032054Z.json`; no merges/upgrades/messages.

### 2026-10-22T03:19:27.878934+00:00 — v61 focused GREEN7/7

Existing pending-manual refresh extension now passes all7selected checks after causal RED6/7. Tests cover original delayed and final-letter-without-Space actual receipts, empty/Unicode external prefix, ordinary/exact-refresh capabilities, Space/NBSP and incomplete/contradictory/expired/atomic/sealed/no-surrounding refusals. Source compilation12.94s, execution1.73s. Remote receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-replay-v61-refresh-green/result.json`. No runtime changed. Next fixed affected scope463checks plus architecture refresh, final bounded review, engine-only build/native qualification.

### 2026-10-22T03:18:04.121006+00:00 — v61 source context retained; release hook rejected; existing refresh under test

- Live remote engine remains v60b, PID1994712, SHA256 `82d751b1ea32e0736a115392bb13948bd46aa364bd76b94868caa96494f2c245`; no v61 installation or client claim.
- Source-prefix change: causal RED then5/5 GREEN, including empty/Unicode real external prefix and no invented target SSI/revision/ACK. Preserve this fix.
- Harness2 USED task `20261022T024721Z-67fc0e30`, report `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261022T024721Z-67fc0e30/report.json`: statusok,8calls,0failed, no fallback; bounded review8/10. Independently checked frozen inputs and8source excerpts; review is not native acceptance. Earlier240s-timeout task rejected.
- Rejected final-release request prototype:7th attempt still5PASS/1FAIL because observer-before-callback ordering rejects the shortcut. Never installed; archived `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/rejected-final-release-read-v61/`. Authentication guards retained; prototype metadata/hook removed without removing source-prefix fix.
- Replacement hypothesis: reuse existing pending-manual700ms wait for completed, paired, current replay and prior actual SSI. Extend request eligibility to ordinary surrounding-text capability; final exact SSI remains mandatory for edit. Existing sentinel branch retains exact-refresh capability. Causal RED:6PASS/1FAIL at ordinary-client outcome0 vs expected4, receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-replay-v61-refresh-red/result.json`. GREEN running remotely; no verdict yet.
- Native known v60b scope: LibreOffice5PASS/1FAIL, reverse closed-word gesture fails; Kitty accepted; Chrome TabPASS, typed-prefix underlineFAIL. No full browser/GNOME/release/updater result for v61.
- Upstream checked2026-10-22T02:54:36.527396UTC: open PRs68,67,66,65,64; CI5/5,4/5,3/5,5/5,3/5 respectively. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/upstream-pr-review-20261022T025436Z.json`. Regular read-only review rule is AGENTS.md; no PR state/dependency changes.
- Next: stock/managed refresh-positive and refusal controls, full affected scope, final bounded Harness2 review, engine-only candidate and short native checks if source gates pass. Keep daemon/globalIBus/tray/desktop/config untouched.

## 2026-10-22T02:39:26.091289+00:00 — causal RED: observed source prefix is lost on engine handoff

Remote `stock-replay-source-v61-red/result.json`: four existing tests PASS; new `stock_observed_boundary_handoff_preserves_real_prefix_without_target_receipt` FAILS at actual replay source prefix `None` vs `Some("")`. Fixture uses real SSI, successful local Space with no invented final SSI, authenticated manual RPC, actual factory/activation handoff and suppression RPC. Target still has no SSI/ACK; the failure is retained source provenance, not target acknowledgement. Unicode-prefix case remains behind the first RED assertion and is not yet claimed tested.

Harness2 USED task `20261022T023435Z-586d6f4c`, lay2/gpt-6.1-sol/xhigh, bounded frozen plan review RUNNING; no verdict yet. Inputs matched remote origins before launch. Proposed correction carries explicit actual-snapshot versus observed-word/local-boundary provenance through the existing reducer receipt; a separate real result-read request may be needed after final native key release. No new owner, fake SSI/ACK, relaxed verifier, client-name bypass or delivery route. Live v60b unchanged, LibreOffice reverse/Chrome styling still FAIL. Next: source fix and strict negative checks, independent Harness2 review, then short remote native proof before acceptance.

## 2026-10-22T02:22:58.218994+00:00 — v60b installed; LibreOffice reverse closed toggle remains FAIL

Remote engine-only install at2026-10-22T02:10:03.342822UTC: PID1994712/SHA25682d751b1ea32e0736a115392bb13948bd46aa364bd76b94868caa96494f2c245. Candidate/source closure matches the462/462 remote source/architecture/build proof (1258files/7db8e45bc327d05d3bbb814ab079803d3e500c5f8042b4bbe4b7f668172e5cd2). Deployment `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-local-boundary-v60b-deployment/result.json` preserves8protected processes/config/tray; no daemon/global IBus/desktop restart. No local installation or publication.

Harness2 USED task20261022T014733Z-2b7280e4, lay2/gpt-6.1-sol/xhigh: reportdegraded, coreok,8calls/1timeout/c1fallback; bounded8/10/no demonstrated source blocker. Thirteen frozen hashes/eleven full-origin excerpts/seven remote full source files independently match. Acceptance `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-local-boundary-v60b-review-acceptance.json` is SOURCE_ONLY, not client proof. Full report `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261022T014733Z-2b7280e4/report.json`.

Native LibreOffice v60b default profile5PASS/1FAIL: first/second hint+Tab, active Double Shift roundtrip, physical Shift+A, Space auto-flip PASS. Closed target becomes `Ghbdtn `; independent ordinary input with actualxkb:us::eng and no Lay also yields `Ghbdtn `, proving Writer sentence capitalization. Controlled NEW owned profile with only sentence capitalization disabled retains the six strict assertions:5PASS/1FAIL; first closed toggle gives exact`ghbdtn ` in180.165ms, reverse gives no change. Active toggles198.12/181.522ms. No user profile/config change. All7restorations true. Receipts `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/libreoffice-v60b/`, `libreoffice-default-capitalization-v60c/`, `libreoffice-no-capitalization-v60c/`. Actual screenshots show ordinary prefix without IME underline; application spellcheck/header marks are distinct.

Short native regression `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-local-boundary-v60b-native-controls/summary.json`: ordinary-launch Kitty hint/Tab/closed roundtrip/next decoder PASS; closed samples15.324/16.833ms. Chrome textTab1/1PASS, visual prefix underline remains separate FAIL;6restorations true. No physical-evdev/full browser/GNOME acceptance claimed. Historical browser100PASS/76FAIL/0BLOCKED/144NOT_TESTED of320 unchanged.

Next: causal source fixture for stock-client native replay followed by second closed gesture. Actual replacement letters have real SSI, final forwarded Space has none; readout becomes unknown-context (epochs287/288). Preserve replay receipt/quarantine guards; never promote forwarded key delivery to client ACK. v60b remains live. Chrome attribute-only proposal already rejected; no repeated attribute tweaks.

Fresh read-only PR check2026-10-22T02:21:23.575226UTC:5open; #68/#65CI5/5,#67CI4/5,#66/#64CI3/5. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/upstream-pr-review-20261022T022123Z.json`. AGENTS.md330–339 mandates regular checks; no merges/messages.

## 2026-10-22T02:01:44.190595+00:00 — Chrome prefix-only wire rejects another attribute-only proposal

No production/runtime change. Re-inspected actual v59 native Chrome wire: nonempty compositions contain only owned `п`, `пр`, `про`, `пров`, plus decoder controls `z`/`я`; no combined `проверка` preedit. The continuation is the existing readonly view. Removing explicit prefix UNDERLINE_NONE therefore triggers Chromium's whole-composition default rather than leaving a separately styled suffix span. Reject the proposed attribute omission before coding. Earlier parser assertion that expected combined `проверка` is a diagnostic assumption failure, not a new client test failure. Exact retained evidence: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-prefix-attributes-v61-proposal.json`; wire SHA-256 bebaae7f360e8a8b7596ac2012a6c604eea27d848747d8dda9054732007d4b60. Chrome native presentation remains FAIL. This confirms the existing no-attribute-only-remedy finding; do not repeat it against the same prefix-only output. v60b review/native sequence remains the one active change.

## 2026-10-22T01:52:21.977835+00:00 — v60b related source proof and frozen review

v60b remote graph/build gate PASS: 462/462 selected checks, architecture PASS; engine candidate SHA-256 `82d751b1ea32e0736a115392bb13948bd46aa364bd76b94868caa96494f2c245`. Source closure1258files/7db8e45bc327d05d3bbb814ab079803d3e500c5f8042b4bbe4b7f668172e5cd2. Receipts: `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-local-boundary-v60b-postgraph/result.json` and `stock-local-boundary-v60b-build/result.json`. Existing stale-observed-client refusal retained unchanged. Installed engine remains v59/b1ae6be2; candidate native behavior NOT_TESTED.

Harness2 USED, projectlay2/modelgpt-6.1-sol/xhigh, task `20261022T014733Z-2b7280e4`, still running. Thirteen frozen inputs, eleven excerpts independently verified, seven full origin files match both workspaces. Report pending: `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261022T014733Z-2b7280e4/report.json`. Next only after review: engine-only install and six-row LibreOffice probe, ordinary-launch Kitty and Chrome controls. No daemon/IBus/tray/desktop restart, local installation or publication.

Fresh read-only PR check2026-10-22T01:42:22.155387UTC:5open; #68/#65 CI5/5, #67 CI4/5, #66/#64 CI3/5. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/upstream-pr-review-20261022T014222Z.json`. No merges/messages. Chrome typed-prefix underline remains separate FAIL; historical full browser100PASS/76FAIL/0BLOCKED/144NOT_TESTED of320 unchanged.

## 2026-10-22T01:41:22.048889+00:00 — v60b source lifecycle clarified

Focused r2 proves first pre-Space word has UnknownStart despite an exact real client snapshot. Capture is inert and now requires a live matching token; post-Space manual readout still requires KnownStart. Focused r4 proves the record exists after Space, but the existing authenticated manual handoff republishes identical text at the next tail epoch. v60b carries only its already-current source across that one successful handoff; unrelated epoch changes still refuse it. No exact snapshot or delivery ACK is published. Failed compile in r3 was a missing test-only import, corrected explicitly; all receipts retained. Broader source, review and native verdicts pending.

## 2026-10-22T01:35:23.453310+00:00 — v60a rejected by the existing observed-client guard; v60b narrowed candidate

v60a related gate **460 PASS / 1 FAIL** (`stock_owned_manual_source_rejects_stale_unknown_and_observed_contexts`, observed-client case). A historical callback plus any local commit cannot prove the current word. Existing refusal/assertions are retained unchanged. Receipt: `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-local-boundary-v60-postgraph/result.json`; build stopped before release compilation. Running engine remains v59/b1ae6be2.

v60b hypothesis: preserve exact real pre-Space word observation only across one successful local ASCII Space. Capture in existing managed CommitText path; bind exact tail, existing tail epoch, focus serial, owner lease and actual observation revision. Clear at new input, observation, revocation or field close; revalidate existing KnownStart/current token and all manual handoff/refusal gates. This inert source record creates no owner, generation, timer, queue, executor, synthetic snapshot or delivery ACK. Epoch/owner/revision/text mismatch and native replay quarantine refuse it. Causal test and existing observed-client refusal must both pass; broader proof, Harness2 review and native client acceptance pending.

## 2026-10-22T01:22:13.441048+00:00 — v59 accepted source/native scope; v60 local-boundary source candidate

v59 source459/459, Harness2task20261022T004203Z-1eaf86cb8/10 and engine-only deployment SHA b1ae6be27b67b539e349819a76f51b72464eddfa5ee1cb22bb34bafeb63ef2b0: LibreOffice second-word hint/Tab repaired; latest native5/6 keeps closed Double Shift FAIL. Ordinary Kitty controls PASS, Chrome prefix underline FAIL. Owning preflight contains exact receipts.

v60 hypothesis: known current stock-client word remains a bounded explicit manual source after this engine commits Space, despite earlier letter callbacks and no post-boundary SSI. Causal baselineRED stock-local-boundary-v60-red-r4; r0-r3 invalid fixture setup is not product evidence. Candidate only changes existing stock-owned predicate: successful local commit+trailing boundary+KnownStart+no SSI/floor+no ExactReplay/quarantine, existing field/content/owner guards unchanged. No fabricated SSI/ACK or new delivery route. Decision2026-10-22-stock-local-boundary-manual-source.json.

First green source run1/2PASS: positive causal source fixed, negative replay setup tried suppression before the decoder reached the requested target. Corrected fixture now follows the existing daemon handoff/readout/target-decoder sequence; no production guard was relaxed. All broader source/review/native gates remain pending; runtime stillv59. Preserve prior native replay receipt requirements and rejected unconditional ordinary-commit mechanism.

## 2026-10-21T19:02:21.754237+00:00 — v23 startup repair accepted within scope; native replay lifecycle failure retained

No Rust/core experiment in this milestone. Existing client setup owns ordinary Kitty startup; reversible command fixes the causal direct-vs-desktop difference. Latest19/19remote sourcePASS, exact installed helpera2859159/wrapper984a84c7. Same-wrapper ordinary native hint/Tab,10/10targets andShift4/4PASS; punctuation/old geometry FAIL retained. New user-review window561418 has IBus; no protected app restart. Harness2USED20261021T183803Z-de6d1dd7:8callsOK,8/10review, sole PATH false-success finding independentlyRED/fixed/GREEN after review. Earlier timeout is not review success.

New Chrome omnibox after-Space nativeFAIL has a causal bus/engine trace: first deletion native, then Reset/FocusOut/In cycles, second FocusOut revokes owner, local/shared replay state mismatch consumes Backspace. Do not repeat frame/settle experiments: output keys arrived. No unsafe broad pass-through or retained focus authority patch. Detailed receipts, invalid-fixture distinctions and next source RED requirement are in latest [preflight](../architecture/ime-inline-hint-preflight-2026-10-20.md). Historical browser100/76/0/144 of320 unchanged. Native source pin6d488123/enginecf76bc is not replaced by the Python/doc closure; remote graph/architecture checks PASS with six-artifact receipt `shift-hint-20261021T1242Z/docgraph-v23-independent-acceptance.json`.

## 2026-10-21T18:12:18.096679+00:00 — short native v21 verification, open failures retained

GTK/Qt25/25functionalPASS; active bursts only, separate after-Space roundtrips. Five desktop hint captures reviewed independently. Browser seven-case3PASS/4FAIL remains; one-case latency profile observes a79.78mslayout-list reply and83freshKWin script loads, without proving a safe optimization. Kitty missingrectFAIL persists despite a valid diagnostic capture. Harness2 task20261021T174153Z-6dce90b1:8/8OK,7/10incomplete static review, no demonstrated defect; truncation/omitted-wrapper gaps retained. Current enginecf76bc/source6d488 and8protected processes independently pinned. No production patch at this verification milestone. Exact receipts, visual limits, restored state, untested denominator and review audit: [owning preflight](../architecture/ime-inline-hint-preflight-2026-10-20.md), newest entry; local `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/native-short-checks-v21-local-review.json`. Rejected frame/settle experiments stay rejected.

## 2026-10-21T17:54:00.062569+00:00 — ordinary Space repair passes native controls; open failures retained

Scoped development engine326051/SHA`cf76bc925c96a738e2b4a9a4a37619713e0efb3d544b54d4d9b75f56337604b0` installed17:43:55UTC. Causal real-Space RED1/1, affected isolatedGREEN266/266, graph/architecture PASS. Independently recomputed local/remote1257-file source+mode identity `6d488123b563c16a7972862a88a79cad1cd4257428db6592c067f567eea922cd`. Only engine replaced; daemon1802bb5e, globalIBus, tray, config and protected8 preserved. No new delivery/edit/learning authority.

Native normal-profile browser receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-user-space-browser-native-v21/summary.json`: Firefox iframe ordinarySpace roundtrip+decoder PASS; Firefox iframe and Chrome text Tab roundtrip+decoder2/2PASS. Four after-Space rapid-five cases remainFAIL: all20/20 intermediate targets appeared (v20:13/20), but15/16 intergesture deadlines missed. Twenty release-to-DOM samples median167.92ms,p95234.95ms,max243.08ms; retained clock uncertainty, no relaxed cadence or latePASS.

Native terminal receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-user-space-terminals-v21/summary.json`: Kitty/Konsole Tab+roundtrip+decoder2/2PASS; active/Space five-toggle4/4cases and20/20targetsPASS; heldShift RU/US left/right8/8PASS. RU punctuation2FAIL (`!,Ж()_` instead of `!?:()_`), Lay causality not proved. **Independent screenshot inspection: Konsole ordinary prefix+complete opaque suffix PASS for this capture; Kitty hint absent FAIL**, despite functionalTabPASS. Kitty snapshot has suffix`ерка` but`rect=null`; do not merge functional and presentation verdicts. Chrome prefix underline and Firefox iframe prefix overlap remainFAIL. Restoration checks alltrue.

Harness2 frozen v21 review task20261021T174153Z-6dce90b1 stillrunning; no review acceptance claimed. Local evidence manifest `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/v21-receipts-manifest.json` retains39explicitJSON/PNG files, no browser profiles. Historical full browser100PASS/76FAIL/144NOT_TESTED of320 unchanged. No fullmatrix, GNOME, release, push, local install or global restart. Next: explain first lost Kitty hint geometry and existing browser latency, without repeating rejected frame/settle experiments.

### v21 causal verdict — source only

Old implementation: 1/1 expected causal RED at exact ASCII/NBSP tail equality,
actual Space dispatch (no fixture setup failure). Corrected source: **266/266**
affected isolated checks PASS, including the previous262 and four ordinary-Space
identities. Receipts: `stock-user-space-v21-red/result.json` and
`stock-user-space-v21-green/result.json` under the existing remote audit root.
Current runtime has not yet been changed by this experiment; native pending.
No edit/delivery/learning authority changed. Appearance and historical browser
matrix are still FAIL/partial as recorded above.

## 2026-10-21 — ordinary stock-client Space first receipt: preflight

Native `browser-space-burst-current-v20` on engine882385ae: Firefox iframe after
ordinary Space retains `привет NBSP` through all five gestures (zero targets).
Tab completion passes separately. First unresolved mechanism: no-snapshot owned
Space expectation explicitly excludes UserInput. This is a hypothesis pending
an actual Space-key causal RED, not yet a client fix.

Decision and full consequence analysis:
`docs/architecture/decisions/2026-10-21-stock-user-space-first-receipt.json`.
Reuse conditional whole-field acknowledgement only; output, detector, verifier,
learning and delivery authority unchanged. Preserve prior Tab/terminal controls.
Full browser table and appearance failures remain unchanged. New focused source
and native receipts will be appended at each verdict; no release acceptance.

## 2026-10-21T17:29:19.515707+00:00 — exact new runtime checked; stock completion failure repaired in bounded native cases

Installed scoped KDE development engine249471/SHA882385aeec5233cb721998a22e22fb3f8177bf21b021061a17cce14c999d2f45 at17:20:24UTC. Guarded build and architecture PASS; local/remote canonical1257-file bytes+modes match SHA75470100e8aef679d1c7b7f6d2e897f637de881b3ac45d8f324f6ff39b1011c8. Reused262/262 isolated sourceGREEN; no redundant rerun. Daemon49153/1802bb5e, globalIBus, eight protected processes and config preserved. Delivery and mutation authority unchanged.

Actual owned normal-profile Firefox iframe-rich and Chrome text each PASS: native `пров`, hint screenshot, real Tab to `проверка `, DoubleShift both directions, next-letter decoder. Firefox raw NBSP retained. Receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-completion-space-browser-native-v17/summary.json`; repeat read-only geometry diagnostic `browser-hint-geometry-v19` also2/2functionalPASS. Source fixture setup failures v17/v17b are excluded from valid causalRED v17c.

Short current-byte terminal receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-completion-terminals-v18/`: Kitty/Konsole hintTab-to-DoubleShift-to-nextletter2/2PASS; active/Space five-bursts4/4cases with20/20 intermediate transitionsPASS; left/right ordinaryShift RU/US8/8PASS. Twenty burst transitions median19.88ms,max21.55ms from secondShift press to PTY exact target (not full-gesture/end-to-end browser latency). RU punctuation2FAIL retained; Lay causality not proved. Independently viewed current Kitty/Konsole captures: typedprefix ordinary and entire suffix black on opaquewhite. This visual result covers those two captures only; old Kitty missinghint capture remains historicalFAIL. All restoration checks true.

Current browser captures stillFAIL appearance: Chrome typedprefix underlined; Firefox iframe suffix covers/hides prefix. Prior rapid after-Space browser failures remain open. Historical fullbrowser100PASS/76FAIL/144NOT_TESTED of320 unchanged; no fullmatrix/GNOME/private/fullscreen/release gate. Harness2 new review20261021T171945Z-cece8c8c running; v16 degraded7/8 review independently audited, static scope only. No push/release/local install/global restart.

## 2026-10-21T17:17:45.055918+00:00 — stock first-receipt candidate source GREEN; native pending

`stock-completion-space-v17c-green/result.json`:262/262 exact affected identities PASS in isolated bwrap sandboxes, default stack;12.45s compile plus10.07s execution. Test artifact4041b945407ab517cc0a984fe62844fd5608dab27722dfb072fc1219b2574dd0. Source-only; currently installed174016/aecf29d3 still has the retained native Firefox failure. Conditional whole-field expectation keeps KnownStart/UserInput/output routes unchanged. New negative cases cover old field prefix, wrong word/boundary count, trailing field text, selection/caret, expiry/epoch/foreign owner, current token/mode/owned composition/exact edit and incomplete/stale observed starts.

Harness2 v16 review task20261021T165016Z-bbdbb45b completed degraded:7/8callsOK, dom1 timed out240s, no fallback; selected bounded static review9/10, no findings, explicit missing implementation proof gaps. This does not cover the new v17 delta and does not override nativeFAIL. Build and physical acceptance remain pending. Historical full browser100PASS/76FAIL/144NOT_TESTED of320 unchanged.

## 2026-10-21T17:09:17.464644+00:00 — actual Firefox fails; initial observation absent

Installed engine174016/aecf29d3 retains the v16 source257/257 PASS but Firefox iframe Tab-to-DoubleShift FAIL. Chrome text control PASS. Trace `firefox-iframe-completion-trace-v17` proves stock caps41, exact refresh unavailable, and no surrounding snapshot until AFTER Tab. The v16 regression supplied a prior snapshot, so its qualified receipt cannot run in the actual failure. This native failure is retained and is not reclassified by source success.

Short native receipt `completion-space-short-native-v16`: GTK/Qt25/25PASS; terminal20/20 individual DoubleShift transitions and ordinaryShift8/8PASS; RU punctuation2FAIL baseline. Viewed screenshots: Chrome typed-prefix underlineFAIL; Firefox iframe prefix hiddenFAIL; Kitty hint absent at capture (functionalTabPASS only); Konsole black-on-white complete suffix bounded visualPASS. All protected runtime/config/layout restorations true. Full historical browser100PASS/76FAIL/144NOT_TESTED of320 unchanged. No release/push.

Next causal regression uses stock caps41 and NO initial surrounding callback. A candidate must acknowledge only a subsequently observed exact whole-field owned word plus one boundary, without inventing a prior prefix, downgrading a known stale witness, or changing edit/learning authority. Receipt paths are under `/home/e/projects/lay-development-runner/kde-install-control-20261020/`; local copies under `shift-hint-20261021T1242Z/remote/v16/`.

## 2026-10-21T16:54:11.126138+00:00 — completion receipt source257/257; native proof pending

First failed transition proved in remote Firefox iframe: Tab commits ASCII Space, client reports NBSP, next ManualToggle delegates but V4 sees unknown-context. One real-key source regression RED; existing exact owned-Space receipt reused for matching authorized completion, with all field/owner/prefix/selection/expiry guards. Affected isolated257/257 GREEN, no runtime/delivery authority change. Decision `2026-10-21-completion-owned-space-receipt.json`; owner entry has exact receipts and limits. Harness2 task20261021T165016Z-bbdbb45b running. Current engine4076822/5934db2f and original daemon49153/1802bb5e unchanged; next scoped development engine build/deployment and native Firefox/Chrome/Kitty/Konsole controls. Presentation and browser fast-Space burst failures remain open; full historical table unchanged. Rejected frame-batching review finished8/10, independently audited, candidate still removed. No release/push/global restart.

## 2026-10-21T16:18:36Z — finite-frame fence rejected after native comparison

Candidate0941177b source52PASS including26owned-Xvfb controls, native GTKQt25PASS and terminal controls retained. Browser normal bursts remain10PASS/10FAIL per browser; Chrome45 measured Space targets median183.0→183.6ms and p95283.6→301.0ms. No useful benefit; source and daemon restored to exact prior bytes. Decision2026-10-21-x11-closed-frame-fence.json forbids silently repeating or retaining this failed experiment. Detailed owner entry records snapshots, fixture/setup failures, deployment/rollback identities, Harness2 timeout and pending narrowed review.

Fresh restored-daemon Firefox diagnostic: five DelegateExactImeTail replies1.22–2.35ms, five exact target observations163–173ms, fast deadlineFAIL. This reproduces latency after admission without production logging. Earlier missing targets and Chrome prefix underline remain open; safety/focus/settlement bounds unchanged. Full matrix remains historical, no new release acceptance.

## 2026-10-21T15:56:03.767890+00:00 — finite X11 frame experiment, not installed

Metadata-only native profile `bridge-v7b-space-dbus-profile-v10` retains five Chrome targets but misses fast deadlines. Bounded profile: 85 fresh KWin reads across the run; one getLayoutsList call80.17ms; output also performs serial same-connection fenced writes. Do not infer that frame batching fixes the whole latency. Candidate decision `2026-10-21-x11-closed-frame-fence.json` keeps pacing and all safety/settlement contracts; remote owned-Xvfb proof, source build, bounded Harness2 review and native comparison pending. Current daemon1802bb5e and engine5934db2f unchanged. Full browser table unchanged; Chrome prefix underline and Firefox iframe presentation/Tab remain unaccepted.

## 2026-10-21T15:44:34.075357+00:00 — fresh browser burst split and bounded review complete

Current engine remains PID4076822/SHA5934db2f64e5fee37e376b85eb955b6e1bdc3b2aaa7de7c681156dc846b39b01. `bridge-v7b-browser-double-shift-v9`: Firefox10PASS/10FAIL and Chrome10PASS/10FAIL of20 each, zero BLOCKED/NOT_TESTED. All ten active-word five-toggle bursts pass in each browser; all ten after-Space bursts fail. These are normal-mode diagnostics only and do not replace historical full-matrix100PASS/76FAIL/144NOT_TESTED of320. The original old-geometry and old-timing receipts are retained.

The browser fixture now scales native RFB clicks by measured DPR (Chrome1.0625), records actual gesture starts, and conservatively bounds the DOM/native clock mapping. Five exact alternating targets plus the next-letter decoder probe remain mandatory. Chrome after-Space targets generally arrive but overlap the next gesture; Firefox also loses intermediate targets. Examples: Chrome text137.62/157.31/281.75/218.88/164.62ms; Firefox URL192.07/181.60/288.85/227.38/175.06ms. These failures are not excused by a final matching string. After-Space uses existing delegated daemon replay; first expensive or lost transition still under diagnosis. No performance/runtime bypass has been added.

Harness2 USED task20261021T151518Z-2319fcc6, report/coreOK,8/8calls, zero failures/fallbacks, frozen source unchanged. Selected bounded static adapter review9/10, approve with proof gaps, no concrete findings. Independent evidence: two valid old-code RED identities,242 affected GREEN identities, native Qt former failure now PASS; dedicated cancellation/elapsed-ceiling and full-source gates are not covered by the three new regressions. Review does not accept browser or presentation failures. Report: `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261021T151518Z-2319fcc6/report.json`.

Remote receipts: `/home/e/projects/lay-development-runner/kde-install-control-20261020/bridge-v7b-browser-double-shift-v9/{summary.json,restoration.json,firefox/result.json,chrome/result.json}`. Local copies: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/remote/browser-v9/`. All restoration checks true. Chrome typed-prefix underline remainsFAIL; Firefox iframe presentation/Tab unaccepted.25GTKQt/20terminal transition proofs retain their bounded scope. GNOME, private/fullscreen and release gates not rerun. No push/release, daemon/globalIBus restart or authority/delivery-route change.

## 2026-10-21T15:33:20.095711+00:00 — activation fence source GREEN, native Qt PASS

Current remote engine PID4076822 SHA5934db2f64e5fee37e376b85eb955b6e1bdc3b2aaa7de7c681156dc846b39b01. Candidatev7b:242/242 Rust+14JS+2PythonPASS; all25GTKQt and20terminalDoubleShift transitionsPASS. Same four TD121 stack-crashing fixture cases pass after one-await-loop shaping, with default stack/assertions/deadline unchanged. Full source gate remains NOT_TESTED. Firefox retains five exact burst targets but old onset timingFAIL; Chrome focusBLOCKED due measured DPR1.0625 CSS/RFB coordinate error. Diagnostic-fixture corrections pending native acceptance. Full browser table unchanged. Owning result and receipt paths: `docs/architecture/ime-inline-hint-preflight-2026-10-20.md` latest entry. Harness task20261021T151518Z-2319fcc6 still running. No release/push or global restart.

# TD-121: журнал изменений ядра и запрет повторения отвергнутых подходов

## 2026-10-21 15:11 UTC — exact-replay activation Busy, bounded causal RED

First failed transition: selected-engine change -> VisibleTailV3 mode read
before activation marker publication -> Busy -> exact replay restored without
text mutation. Repeated Qt plain native failure and DBus/engine traces:
terminal-v6-qt-plain-bus-trace. Source RED bridge-fence-red-v7b: two Busy failures
on unchanged production code, concurrent-Bridge refusal PASS. Earlier v7 is
invalid interrupted fixture evidence. Existing-event/20ms wait is proposed
under decision2026-10-21-bridge-waits-for-existing-activation.json; GREEN and
native proof pending. No new owner or executor. Full-stack overflow remains
OPEN. See owning ime-inline-hint-preflight entry for current c542167e terminal
20-flip acceptance, browser gaps and complete receipt scope.


## 2026-10-21 14:34 UTC — current-terminal qualification before manual admission

Candidate059f8334: affected source200/200, hint JS14/14 and Python2/2,
architecture PASS. Development-only deployment-v4 pins PID3863797 and both
actual activation/installed executables; daemon/tray/config and eight protected
processes unchanged. Native `terminal-candidate-v4-{konsole,kitty}-five`:
after-Space five consecutive Double Shift PASS in each (14.36–22.10 ms visible
latency, ten samples); active-word first PASS, second FAIL in both. The table
of complete browser runs is unchanged. Do not claim terminal acceptance.

Trace `terminal-candidate-v4-konsole-active-trace/engine-trace.jsonl` shows
cursor geometry arriving before activation Ready; the second active-word RPC
returns context_authority with a live bridge token and no current terminal
qualification. The existing refresh runs only after eligibility, so UnknownStart
never reaches it. Move the same current-field probe before eligibility and
compute bridge liveness after the await. Preserve all owner/field/epoch/token,
sensitive, atomic, exact-refresh and contradictory-source guards. No new owner,
backend fallback, selection relaxation or delivery executor. Native five-toggle
control is the exact regression: both spaced and active words, then one next
letter checking the decoder. Existing affected source guards also rerun; no
source-order assertion or artificial desktop success is used as acceptance.
Decision: `2026-10-21-terminal-manual-admission-probe-order.json`.
Implementation/proof of the ordering repair PENDING. Chrome typed-prefix
underline, RU punctuation, full-source stack overflow and full GNOME/native
browser matrices remain open.

Remote evidence root:
`/home/e/projects/lay-development-runner/kde-install-control-20261020/`.

## 2026-10-21 14:02 UTC — qualified terminal display-line metadata

First failing transition: after a successful native terminal replacement and
engine handoff, Konsole's unchanged display line arrives with cursor7/anchor0.
The shared verifier rejects the return toggle as a selection despite equal
tail text. RED `shift-hint-selection-red-v2` reproduces it through production
manual execution; red-v1 had an invalid missing-output fixture and is retained
only as a failed test attempt. Do not remove the verifier's selection check or
drop contradictory text. Reuse the selected qualified executor to distinguish
terminal display-line metadata from editable-document selection. Exact-refresh,
revoked-field/probe/cell, atomic, sensitive and contradictory-tail controls are
required. Owning evidence/decision: inline-hint preflight entry14:02 and
`2026-10-21-terminal-display-line-selection.json`. Implementation proof pending.

## 2026-10-21 — ordinary Shift failure is upstream of Lay; module relocation

At09:14:43.250377Z, readback confirms live VNC modtweak=0/xkb=1 and the sole
persisted `-nomodtweak` launch flag; all ten protected process identities and
engine/daemon/config bytes remain unchanged. Baseline RU held-Shift failure
reproduced with IME disabled, with a synthetic Shift release before KeyPress.
Reject a Lay uppercase override: it would mask the transport failure and alter
genuine lowercase input. Reinitializing the original VNC mode did not repair it;
disabling XKB introduced a US punctuation regression and was rolled back.
Selected nomodtweak restores8/8 ordinary Shift controls in Kitty/Konsole. The
pre-existing RU punctuation control still fails in each six-row suite; retain
5P/1F per terminal rather than claiming universal PASS.

Separate mechanical source relocation: existing terminal focus probes moved to
small KDE/GNOME modules behind the existing backend dispatch. Predicate/probe
body parity and unchanged test assertions verified; canonical isolated source
controls7/7 before and after, rustfmt PASS. No core word ownership, replay,
learning, deletion executor, verifier or delivery route changed. No relocated
runtime installed. The last full-source stack-overflow failure remains open.
Owner and exact receipts: preflight2026-10-20, section2026-10-21; remote
`ordinary-shift-*/`, `desktop-focus-module-{before,after}-v1/` and local
`ordinary-shift-20261021T0838Z/module-mechanical-parity.json`.
Narrow Harness2 task20261021T085025Z-03eb4287: 8/8 calls OK, no failures or
fallbacks, selected transport review A8/10; inputs/report independently checked.
Post-review native Double Shift round trip remains Kitty PASS / Konsole FAIL,
so the ordinary-Shift transport repair does not close the Konsole Space defect.

## 2026-10-20 — native Konsole suffix readout regression

Current result: source controls27/27 GREEN; verified installed engine d4215880,
native Konsole hint/Tab/blur2/2 PASS, full Kitty4/4 PASS, full Konsole2/4 PASS.
Whole-word authority is unchanged; failed Double Shift/moved boundary remain
OPEN. Five GTK/Qt kinds22/25 functional PASS but GTK Entry presentation FAIL
(full field-height incorrectly scales the suffix font). The frontend-only
geometry repair and solid-gray user revision are pending native confirmation.
Full canonical source gate FAIL: unchanged deep native-transfer test stack
overflow in `suffix-readout-canonical-source-v2`; do not raise stack limits or
reuse the old943/943 gate. Exact receipt paths and current runtime identity are
recorded in `docs/architecture/ime-inline-hint-preflight-2026-10-20.md`.

Native Konsole candidate `02fb706d1dcca49066c2e21ee95acc7251ce4b2de634ae261726060765a59038` fails the owned raw-PTY run (0/4); prefix remains ordinary but hint/Tab and Double Shift fail. The bounded cause trace establishes current KWin terminal qualification, caps41 without SurroundingText, native key callbacks and UnknownStart. The first failed display transition is the native observer asking only for KnownStart plus an erase-dependent suffix predicate. `suffix-readout-red-v1` reproduces both missing readout and rejected append-only Tab: 25/27 source checks PASS, 2 intended FAIL, compilation/discovery12.836s and execution0.572s. No rollback to owned document preedit, no fake snapshot or KnownStart, and no deletion-route change is proposed. Reuse the existing display suffix identity and isolate append/readout from the stronger existing whole-word predicate. Owning decision `2026-10-20-native-terminal-suffix-readout.json`; native promotion remains OPEN. All receipts are under `/home/e/projects/lay-development-runner/kde-install-control-20261020/`.

## 2026-10-18 — active two-environment residual reduction after frozen C

20:19:30Z: qualified the missing stock KDE prerequisite, not a Lay fix.
The previous private IBus build disabled Wayland/UI; exact Chrome155 defaults
to native text-input-v3. Same pinned IBus1.5.34-rc2 now builds with GTK3/UI and
Wayland in a separate private prefix (BUILD PASS, ldd-r clean). Retain failed
generated-header/Vala-prerequisite attempts; the final continuation follows
the exact upstream VAPI recipe. Source11/11 PASS and fresh diagnostic review9/10
preceded knic. KWin launched its native panel, but setup stopped before actor
input because host1.5.26 GSettings lacks use-custom-theme. knic CLOSED, cgroup
empty, temporary policy absent, VT1. Do not rerun it unchanged. New knid stages
the matching pinned schema privately, preserving system fallback; source13/13
PASS. Review/native pending. GNOME capability package source36/36 PASS with
controlled RED2 baseline PASS ->2 mutant FAIL, fresh review9/10; native pending.
Exact evidence/preflight/source pins are in owner entry20:19:30Z. Full grids
remain GNOME354/46/32 and KDE175/233/24, runtime authority unchanged.

19:54:36Z: revised rich observer diagnostic remains UNQUALIFIED, Firefox0P3F
and Chrome0P3F outside original432 grids. Source19PASS+RED1EXPECTED/app,
review9/10. A seat-label guard caught the first zero-input attempt; corrected
letters-only labels and independent closure are qualified. Both field8 controls
reach all7 physical steps: initial raw empty differs from post-clear LF/caret0;
real Enter gives twoLF/caret1. Fields7/10 parent Text instead contains embedded
U+FFFC objects after Enter. Do not repeat the strict raw-equality assertion or
strip LF/FFFC blindly. Next: bounded native subtree/Text/Hypertext observation
with real-newline negatives; DOM only supplemental. Exact primary hashes,
both CLOSED/no keys/VT1 and limits are in owner entry19:54:36Z. No runtime edit,
new build, installation or original regrade; GNOME354/46/32,KDE175/233/24.

19:44:30Z: first rich diagnostic Firefox0P/3F/0B. All three physical
`hello ` observations are `hello\u00a0`/caret6; the diagnostic's raw ASCII-Space
collector failed before newline qualification. Initial empties exact; no
original90 clear-case conclusion. Chrome not launched with the known-invalid
collector. Seat CLOSED/empty/keys released/VT1. Primary/evidence archive and
unchanged matrices are in owner entry2026-10-18T19:44:30Z. Changed diagnostic
reuses existing positional rich-space observer under a fresh preflight;
no runtime authority or delivery change.

19:41:16Z: trace-observer experiment COMPLETE after fresh review9/10.
Remote guarded private-file controls3/3 PASS; same-inode nonshrinking
compaction defeats legacy offsets, immutable-prefix relation detects it.
Retained URL3 audit stays CAUSAL_WINDOW_UNQUALIFIED; neither absent events
nor producer completeness is inferred. Receipts under
`kde-causal-window-next/remote-results-a/`, top SHA
`2195580bf2cbcf2eae6c58b7a7c66b6f52467a83f44ada725a35039d25f6589f`.
No native input/runtime authority change or matrix regrade. Owner entry
2026-10-18T19:41:16Z records limits and subordinate hashes. Next: reviewed
six-field reversible rich diagnostic on exact frozen C/config/data bytes.

At19:35:35Z the user's target is at most20 FAIL per environment, on the same
fixed complete grids. Actual baselines stay GNOME354P46F32B and
KDE175P233F24B of432, NOT_TESTED0 each. Root owns the remote/native lease;
shared-runtime diagnosis and observer diagnosis proceed in two disjoint streams.
No runtime/build/native change yet. Read-only Chrome Backspace trace hashes
are verified; whole-word refocus proof is absent and may not be manufactured
from a generic SSI or a live bridge token. The20 SuggestOnly typo-undo cases
retain their recorded lexical authority diagnosis, with no literal model fit.
KDE raw-newline clear90 has a written six-field/seven-stage reversible control;
remote source controls7/7 per browser PASS, fresh review/native pending.
The38 selection/focus-return cases formerly labelled seed already reached
Double Shift; preserve all original verdicts. Trace compaction qualification
is separate from producer completeness and native correction quality.
Exact preparation, alternatives, evidence and next gates are in the owning
document's19:35:35 entry and cache `browser-final-fixes-20261018/`.

## 2026-10-18 — current frozen KDE Space-backend C checkpoint

As of2026-10-18T19:14:31Z, current source3260 PASS, final fresh Space-backend code review9/10
(two passes), private C build and four actual-engine/next-letter controls PASS.
Complete KDE J175P233F24B/432, NOT_TESTED0:27 F-to-P, one P-to-F versus E,
148/149 old PASS retained. Firefox URL3/moved_boundary regression remains
UNKNOWN, so KDE acceptance is not passed. Same-byte GNOME J354P46F32B/432
retains all353 preceding E PASS; one Firefox F-to-P, Chrome unchanged.
All eight finite sessions CLOSED. No install/publication, model/lexical or
text-delivery-route change. Exact receipts/hashes, latency coverage, failed
preparations/old verdicts and limits: [current architecture owner](../architecture/firefox-input-stability-2026-10-05.md),
frozen-Space-backend-stage-complete entry; cache `browser-final-fixes-20261018/`
`kde-space-matrix-j/` and `gnome-space-regression-j/`.

Preserve the implemented backend. Next qualify the retained regression window
and independent stock-ingress/rich-clear families under TD156/159, with a fresh
bounded written plan before further runtime edits. Native provider lifecycle
controls remain open in TD157/158. Historical entries below retain their
then-current verdicts; do not restart their completed source/build stages.

## 2026-10-18 — TD-156 first transition and rejected Reset-only repair

Follow-up: final code review 8/10 after two passes. Exact replay/capability
cleanup and Reset hide-failure retry now have entrypoint controls. New atomic
handover regression is causally RED at unsupported auxiliary clear in
`/home/ubu/.cache/lay/development/run-k8bw_66_/RESULT.json` (remote `run-ezO1J4`).
Guard that output by the existing transport capability, preserving authority
retirement and actual composition clear. The unchanged ordinary-stack isolated
native-transfer regression passes after heap-pinning the shared clear-output
future; pinning only the emitter was insufficient. Focused result remains
796P/38F/834: atomic RED plus 37 old presentation assertions at four shared
sites. Align typed-only preedit/auxiliary expectations without relaxing exact
edit, refusal or learning assertions. Full source and changed-byte native
acceptance are pending; original browser matrix remains 349P/50F/33B/432.

Owner: `firefox-input-stability-2026-10-05.md`, TD-156. Unchanged menu-90
Firefox field-1 original fifteen-plan diagnostic **11P/3F/1B** at
`firefox-legacy-native-20261012.6onP5c/firefox-functional-rvdztq1d/RESULT.json`.
Native seat closed 01:43:25Z, all owned processes gone and VT1 restored.
Pinned Firefox 157 TextComposition saves the last preedit before notifying
the IME and can restore it after an empty response. Reject synchronous
Reset-only clearing before implementation; no repeat without new evidence
addressing that saved commit. Plan review reset2/auxiliary8/lookup6 of10.
Bounded next route: standard auxiliary presentation for legacy candidates,
typed owned preedit preserved, same owner/edit delivery and Tab verifier;
atomic protocol unchanged/outside acceptance claim. Full preflight and new ADR
are recorded before production code. No local runtime install/restart.
CLI undo precondition independently remains SuggestOnly/common-L3 refusal;
never convert a timing change into an asserted semantic correction.
Full historical matrix **349P/50F/33B/432** remains; no new full native claim.

Source proof: `run-nk_vyipc/RESULT.json` records827PASS plus the intended
new RED at unaccepted legacy document composition. First implementation
`run-2ii4lknx/RESULT.json` passes new legacy controls but fails the existing
atomic pending-display publication failure control; runner status coverage is
also incomplete. Do not accept that run. Keep atomic failure semantics intact,
scope the new visibility/authority cleanup to auxiliary-capable legacy output,
and cover background publication/clear failures and inert pending retention.
Affected-closure verification and independent code review are pending.

## 2026-10-17 — PR53 explicit hot-material fixture replan

CI39074346533 passes the Reset repair but fails immediate publication after a
matching handled release at `e3557fb5`. Missing exact scene/input cache readiness
is a permitted source path, not a historically timed CI diagnosis. Runtime
correctly schedules background computation on a miss. Preserve the intentional
handler-before-observer release path; do not apply Reset choreography there.

The prior review budget is closed; explicit new bounded plan review9/10 groups
three hot-material fixtures using the existing cfg(test) readout contract and
production materializer. Assert unchanged input/frame, cache readiness, no
publication/learning; keep overlap's display checks and all cold/refusal controls.
Fresh827/827 remote source gate PASS. Private omission of release-time draining
is RED at the prepared fixture's publication assertion; production restoration
and9 exact hot/cold/refusal/Reset/timeout controls PASS. `READOUT-FIXTURE-PROOF.json`
records exact bytes, identities and scope. `READOUT-SOURCE-REUSE.json` byte-verifies
unchanged Rust/dependency/config outside the two private IME test files;
combining fresh827 with prior3211 unchanged targets is composed evidence,
not a new full remote run. Current-head full CI remains required.
The [owning entry](../architecture/firefox-input-stability-2026-10-05.md)
and task receipt directory retain both failed CI runs. No runtime/installed or
native authority change is proposed.

## 2026-10-17 — PR53 handler-first Reset fixture schedule

Baseline `8af0b6b` passes3211 remote source cases; GitHub run39071732596
loses the inert phase before actual SSI in the handler-first cursor regression.
Concurrent handler/observer scheduling against the production1ms deadline is
the hypothesis. Poll the real handler to Pending, complete the actual observer,
then resume the same handler; retain all assertions and production deadlines.
This changes test causality only. Focused827/827 and subsequent full3211/3211
remote gates PASS. Controlled removal of pre-Reset live-source capture makes
the regression RED at the original inert-phase assertion; byte restoration
returns PASS. Unobserved Reset refusal and absolute-timeout/no-waiter-leak
controls also PASS; no production change is retained. The ablation is not an
exact historical revision. Receipts `FOCUSED-PASS.json`, `FIXTURE-PROOF.json`
and `REPAIRED-SOURCE-PASS.json` retain exact source, identities and durations;
keep original failed CI and pre-repair source receipts. Final docs/graph refresh
is metadata-only; current-head CI is still required before merge.
The [owning entry](../architecture/firefox-input-stability-2026-10-05.md)
records scope and `/home/ubu/.cache/lay/development/pr53-serde-20261018/` evidence.
Installed89/runtime owners/native acceptance remain unchanged.

## 2026-10-17 — `ltkfq` refusal reproduced in current learned source-state memory

User redirected work from GitHub to diagnosis only. The exact layout target
is generated and initially eligible, but current feedback has negative
state-specific aliases for complete source `ltkfq`. L4 returns `Rejected`;
DecisionCore records `reason=rejected`; committed_tail.rs:140 consumes the
resulting `NoApply(Rank)`. The prefixed source has a different full-text state
identity and remains allowed. Its apparent first-word dependence is reproduced
with current user data, not by a numeric word-index runtime branch.

Private ablation of only those six source-state rejection aliases restores
the first-word decision while retaining generic negative word feedback.
Removing only `rejected_words[делай]` does NOT restore it. Stored weight8 is
not eight proven user interactions. No production code, guard, installed
configuration/model or user learning was edited; no physical input injected.
See [the complete diagnosis and immutable receipt scopes](first-word-learning-diagnostic-2026-10-17.md).
Browser default432 remains349P/50F/33B, NOT_TESTED0. No native fix is claimed.

## 2026-10-17 — autocorrection phrase diagnostic, installed 1.0.89 unchanged

User input: `Вклюай балансировку скорость точно лучш еубдет `.
Expected streaming result: `Включай балансировку скорость точно лучше будет `.
Two damaged spans contain three edits: missing consonant, misplaced Space and
adjacent transposition. The three intervening clean words must be preserved.

Read-only executable diagnosis ran on e@192.168.3.94 under the existing
dedicated-20cpu resource guard. CLI SHA256
`7ea210de19b96e1c03ccfc6ceed0948d4db035aec56e434d1568ea06eb2c7bfe`
matches the locally installed CLI89. The actual local configuration was copied
privately, SHA256
`20fe9fa76066463698ef4edee29733d9ce61bea7f97c901cf4fce22b03856bf5`:
`auto_replace`, `typing_assist` and `nanda_autocorrect` enabled, normal safety.
Existing remote L1.1 v9, L2 v13/DAFSA/productive v90 and all three phase model
artifacts were verified against the local installed model identities. Only the
private admission receipt's artifact/proof paths were relocated; original model
and quality-proof bytes were retained. Private feedback/usage is a copy of the
pre-existing remote snapshot, not asserted identical to current local learning.

Final authoritative diagnostic receipt:
`/home/ubu/.cache/lay/development/autocorrect-phrase-20261017/RESULT-READY.json`;
remote raw output and receipt:
`/home/e/projects/lay-development-runner/autocorrect-phrase-20261017-ready/`.
The private L1.1 service reported `ready` BEFORE all measured queries; its
PID was reaped in `finally`, with `service_closed=true`. Earlier receipts
`RESULT.json` and `RESULT-MATCHED.json` remain separate: the first lacks the
matching model environment, the latter admits queries before L1.1 readiness.
The first direct L1.1 probe returned `still warming` and establishes no lexical
verdict. Do not use those earlier attempts to diagnose missing lexical support.

Final six CLI cases: 3 expected behaviors observed / 3 unresolved, not native
acceptance and not a new browser denominator:

| Case | Final selected action |
| --- | --- |
| `Вклюай ` | No apply. L2 productive typed exact retains `Включай `, but admission is `SuggestOnly/short_internal_consonant_drift`. |
| `убдет ` | Selects `будет ` through the existing adjacent-transposition candidate. |
| `лучш ебудет ` | Selects `лучше будет ` through the existing boundary candidate. |
| `лучш еубдет ` | No apply. The boundary producer offers only `лучше убдет `; `edit_transition_not_verified` rejects this intermediate pair. |
| Entire reported phrase | Same unresolved final-pair transition; no apply. A single CLI resolution acts on the final tail, and cannot establish earlier per-Space correction of its first word. |
| Entire clean expected phrase | No rewrite selected; clean control preserved. |

First semantic limitations, separately from delivery:

1. Direct warmed L1.1 restore/lattice for `вклюай` abstains
   (`outside_calibrated_basin`) without retaining `включай`. L2 recovers the
   desired candidate, so its final loss of apply eligibility is the generic
   short internal-consonant admission guard. There is no grounded L1.1 Winner
   in this measurement that could justify bypassing that guard. Inspect general
   missing-letter support/authority evidence before proposing a runtime fix;
   never add this word or remove the guard to turn the example green.
2. The existing pair producer moves a boundary character but does not compose
   that operation with repair of the residual right token. Both individual
   operations succeed in controls; their desired combined final candidate is
   absent. The verifier correctly rejects `лучше убдет`, whose right token
   remains corrupt. Any future bounded composition belongs in the existing
   candidate/decision contract with one fully validated final pair, not two
   independently emitted IME edits and not a relaxed verifier.

Next discriminating evidence, before production edits: an actual remote IME
per-Space trace on the owned Kitty test field, with the same model identities
and explicit FieldSnapshotOnly scope. CLI FullReferenceAllowed, cold process
startup/explanation timings (~1.5 s here), direct L1.1 readouts and physical
client acceptance are different scopes. No UI latency or installed-client fix
is claimed. No production code, runtime authority, delivery route, installed
configuration, learning or model bytes changed; no new architecture promoted.
Latest complete native browser receipt remains Firefox170P/27F/19B and
Chrome179P/23F/14B, total349P/50F/33B of432, NOT_TESTED0; those layout results
do not certify this autocorrection phrase.

## V whole native result rejected

Full432339P60F33B, onegain/three lostPASS vsU; all20cursorPASS preserved.
Both scopes closed/VT1/all18primaries hashed. Do not publish or count sourcePASS
as acceptance. Source firstscope-loss proof next; review unavailable, no score.
[Owning evidence](../architecture/firefox-input-stability-2026-10-05.md) and V decision contain all precise receipts.


## V canonical53 PASS; proceed scoped source gate

Final signature cef52d3805060d185cc64a325e389215fb4d08c9c0a4da5b19f969a0f1e260a7,
23.901 s, all208 Rust hashes verified. Early KnownStart routing veto remains
rejected; new fixture checks actual source/effects, including spent-vs-live
provenance. See owning document and V decision. Native unchanged; task OPEN.


## V rejected early guard; no runtime rollback

Canonical source gate841/842 rejected early KnownStart contradiction veto; that
experiment was never built/installed. Original typed routing restored; inert
actual progress repair retained. V3=3 is routing, not accepted source. See owning
V rejection evidence and decision; adverse fixture now checks actual V2/hand-off/
replay/edit-effect boundaries. Do not reintroduce the rejected early gate.


## V focused53 PASS; task OPEN

53/53 source PASS, eight actual Reset schedules and ten adverse cases; independent
review unavailable (thread limit). See [owning evidence](../architecture/firefox-input-stability-2026-10-05.md)
and `2026-10-14-private-boundary-first-target-chunk.json`; native341/58/33 unchanged.


## V adverse handoff: separate baseline-existing contradiction located

The new progress positive test passes all four prefix/source-separator variants;
actual complete SSI confirms native delivery and the real ManualToggleV3 delegates
exactly once. Test-only final readiness now uses the established closed-boundary
contract (`!completed_native_replay_awaits_exact_receipt` + native ACK + actual RPC),
instead of predicates specific to an open UnknownStart suffix.

The adverse owner-change test still FAILs at lease handoff: current actual SSI
contains only partial replacement at the old caret, yet ManualToggleV3 returns
`(3,false)`. Controlled U baseline reproduces the same rejection assertion with
all three affected U production files hash-verified, 0 PASS / 1 FAIL, 13.666 s,
signature `9f13df4fc5ab2576f71ae36d6ee45420ff60e3eea7a828f292139214069b54e3`.
Temporary U source was restored to V in a finally block; private runtime unchanged.
This is a pre-existing admission gap, not a rollback of the retained cursor fix.

First lost guard: factory transfer keeps KnownStart while old native completion
scope is retired; `context_allows_manual_toggle` treats KnownStart as sufficient
despite an actual contradictory document/caret receipt. Recommended repair (9/10)
uses the existing actual-snapshot/owned-tail agreement predicate for this manual
admission; broad pending-replay transfer (7/10) is deferred; weakening or dropping
the adverse fixture (1/10) is rejected. Keep current token/reducer and final
verifier authority, active-preedit ownership, delivery routes and model bytes.

Receipts: `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/V-U-baseline-handoff1-RESULT.json`
and `V-U-baseline-handoff-wrapper.json`. Native matrix remains 341/58/33 of 432;
no new native run and TD-121 remains OPEN.


## V first clearing call measured; minimal inert receipt planned

Remote source proof 50 PASS / 1 FAIL (51), signature
`c6e0ca85fbb9cd78a0b2c5677ba6c01af64c36e8963a9132e3d98316f5cd7452`,
21.513 s, all 208 Rust source hashes match. Actual erasure SSI is present;
`exact_replay_mirror_transition` clears it on the first replacement press.
The pending Reset receipt is absent at that point and is recreated after Space.
This explains why adjacent actual target growth cannot be established from the
current snapshot alone. Native equivalence remains a required later check.

Recommended option (9/10): one inert actual progress receipt in the existing
client observation state, bound to paired replay scope, actual SSI revision,
focus and layout generation, spent at the next adjacent SSI. Shared mutable
scope witness (7/10) has a wider equality/revision impact. Shape-only admission
(1/10) is rejected. Do not restore old client text as current or grant manual,
Space/Tab, learning or edit authority from the retained witness. Final fresh
full text/end-caret receipt, reducer provenance and verifier remain mandatory.

Receipt: `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/V-first-clear-red51-RESULT.json`.
No model training, delivery route change, runtime installation or native input.
U complete native result remains 341 PASS / 58 FAIL / 33 BLOCKED (432), TD-121 OPEN.


## V source-only RED51: actual prior receipt lost before first target piece

Nativeprivate7 firsttargetchunk failure has a source choreography reproducer:
realerasureSSI→nativecompletedSpace→firstgrowingtarget/stationarycaret.
50oldcontrolsPASS/1newFAIL, initial21.6367s; afterprefailurestate assertions
same50P1F21.5750s sig a923a7c6939336982a91753b38534d7dc59eaaa29c1ff5eb50fc52d92f43045d.
Prioractual=None even though actualerasureSSI had beenreceived. Pending/current
boundarytoken match KnownStartlineage7/suffix0 and completedboundaryprovenance
with fullprefix is present. NoRootruntimechange yet: locatefirstactualsnapshot
clearingcall and exactfailedprogressconjunct beforechoosingminimalretention.
Do notinfer permissionfromprefix/geometry or weaken finalidentity/SafetyGate.
CoreU20cursor gains retained; full432341P58F33B is unchanged. GUIOFF/VT1;
sourceproofs/readsfmt executedREMOTEonly. Next test-onlydiagnostic may assert
snapshot after each actualnative key; no unchangedrandomnative retry.


## Current U full browser result:341PASS/58FAIL/33BLOCKED432

Both original9-job matrices completed on Uae225/cbc060; both exactscopes
closed/allfivePID-starttick pairs gone/VT8→VT1. Firefox162P35F19B216:
all10cursor stableIDs gainedPASS, oneRoldPASS lost(privateSpacefield7
rapid5stopsafterfirstflip), no otherchanges. Chrome179P23F14B216:
all216statuses equalR. Combined10newPASS/1lostPASS/9netPASS across432.
Bothbrowsers now20/20cursorcasesPASS; incomplete/no promotion because
58FAIL33BLOCKED and one requiredclass regressed. Keep provedcapture-order
repair; do not blindlyrollback or rerununchangedcaseuntilrandomPASS.
ProofSHAs:FF152185ead8273ea3cd266052c7b3e23743267761051c5d17837b70ce4cebaf39,
Chrome5e6679c4565f1f8bef57159b2ffb4900aeb2fbdcf9127fe88d769132f58128d7.
Speeds standard:p95FF118.806ms416/420, Chrome111.629ms406/420;
functionalDS141.682ms122/210and128.741ms158/210, missingexplicit.
Clockevdevwrite-return→exactAT-SPI, kernelreleaseNOTMEASURED.
Chrome3visitedLayfilesprivateunchanged/publicrecent_actionspositive;
tracecoverageUNKNOWN/no completeauditclaim. All18primaryactorJSON retained
in immutableRAWarchives; localcopy70516pendingthenverifyhashes.
Nextfirstsharedfailure: privateFFspace7 completednativeReplay intermediate
text4/caret0 rejects currentidentity before target7arrives. Exact331-event
packet retained`U-firefox-private7-first-burst-loss.json`; no rootcause
at specific source transition yet. Source840/48PASS retained; newcausal
proof before nextcoreedit. Freshindependentreview NOTRUN agentthreadlimit.
No modelrefit/localexecution/input/install/RDP/publication/TD121DONE.


## U full Firefox complete:162PASS35FAIL19BLOCKED216; Chrome running

All10cursor stableIDs gainedPASS againstR; exactlyone oldPASS lost:
standard/private/space/field7, rapid5 burst stops after firstnativeflip.
All216IDs compared; no otherstatus changes. Uoverall stillFAIL/no promotion.
FFsourcebytesae225/cbc060; original051–059all0/noheldkeys, exactfiveGone/
cgroupempty/VT1; primary9JSON preservedinto rawarchive immutablemanifest.
Proof`nativeae225-firefox-proof.json`, compare`U-firefox-vs-R-stable-ids.json`.
Standard416/420timings:p95118.806ms; panel48/48p95117.754ms;
functionalDS122/210p95141.682ms, Space37/50p9523.996ms, Tab/selection0/10.
Missingexplicit; evdevwrite-return→AT-SPI, kernelreleaseNOTMEASURED.
Chrome samebytes liveactual33036/driver32147, zero-keyUBscope3985161;
normal100 thenprivate101sinkbrackets thenoriginal102–108, activeafseat.
NoheavywhileGUIlive. Rcompleteboth432table332P67F33B retaineduntil bothU216
complete. Source840+48causal/adversePASS does not certify all nativecases.
One private7 regression remains firstnextmechanism afterChromefinish;
do not discard10cursor gains or rerununchangedcaseforrandomPASS.


## U scoped source gate PASS840/840; native acceptance pending

Fresh immutable`run-uA2KuH`, local`run-eorp9z31/RESULT.json`, archive
b4c98b96e437fa9c978b2da6f0f944659885fa000f44236661b4aded1776a88a.
IME789+sixcontracts51PASS; all737Rust hashes match. PriorRdaemon273 reused
on unchangedsource, no repeatedexecution; development scope, not release.
Source48 causal/adversePASS retained; U AST/privatebuild LIVE56245.
Root capture-order repair only, matchedRestore/finalmanualauthorityunchanged.
No newroute/owner/deadline/model fit; Rfull332P67F33B remains native baseline.
Freshcontextfree review NOTRUN due agentthreadlimit; no score invented.
T originalASTreceiptretained; later graph/report artifactsdrifted after edits/
hooks, localcopyhashassertionfailed. Do not claimT artifactverification.
Binding/generatedreceiptstillmatch; UfreshAST willbindcurrentRust separately.
Next fresh finiteownedSeat-af after oldT exactclosed/VT1, fulloriginal9jobs
Firefox/Chrome each withspeed/private-sinks. No localinstall/input or promotion.


## U exact causal RED confirmed; minimal receive-order repair pending proof

Source47:46oldcontrolsPASS/1newcaseFAIL,19.7413s, signature
1ba5e257c6b37f064cc49875e9f71ab3effa717b9399e4d704c3e35271fd1bc4.
ActualReset handler concurrentwith canonicalobserver loses inertphase at the
firstLeftReset, matching nativeT firstloss. All208Rust hashes verified before
codeedit. Root changed only capture_native_cursor_reset: existingexactlive
preReset identity OR existingobservedReset provenance can supply the inert
clone. Restoration stillrequires independentlyauthenticatedMatchedReset,
sameactivation/currenttoken/exactreduceroldsourceprovenance. Otheroldguards,
UnknownStart, manualonly/endcaret/actualSSI, readout/Space/Tab/learningrefusal
and everyroute unchanged. This repairs eventorder; no additional owner,wait,
timeout or wordcondition. Focused47/furtheradverse/sourcegate/native pending.
Rfull332P67F33B remains acceptance; no core success or promotion claimed yet.


## U first loss localized: handler-first Reset capture; causal source running

T same35withoutwire:standard20PASS, functional9P5F1B,cursorFAIL; both
actual83008/driver60771closed0, parent9279280/noheldkeys, exactfiveGone/CGempty/VT1.
Failure trace1178:phasepresent/identitycurrent/localtokenlive, awaitingLeft
actualeffect; resetspent/atomic/sensitive/sealed/quarantine allfalse. Capture
returnsNone BEFORE Reset11620 observer_ingress1180. NextLeft has no phase.
Allothercapture conjunctions proved; required reducerReset provenance was
queried before canonicalreceive recorded it. SuccessfulSpositive logging
allowed observer-first timing; it was not a functionalrepair. Exactpacket
`T-reset-order-first-failure.json`; tracecoverageUNKNOWN/bounded512000B.
New source47 fixture calls real handler-first Reset concurrent with real
observer (futurezip), no withheldreceiver/artificialtimeout. SourceRED before
coreedit. Minimal9/10option:inertclone from existingcurrentpreReset identity
or existingobservedReset, then restore onlyafter authenticatedMatchedReset
and unchangedreducerprovenance/sameactivation guards. OtherResetowners audited,
no blanketpredicate relaxation. Freshreviewspawn again rejectedthreadlimit;
NOTRUN/no scoreinvented. Rfull332P67F33B remains solecomplete acceptance.


## T failure-only diagnostics: source gate running, no core repair

S fresh15, SHnormal20+15withwire and SI same35withoutwire allcursorPASS.
The20normal history and passive wire absence did not reproduce RcursorFAIL.
Built-in positive-path logging can still change scheduling; fullRhistory
remains untested on diagnostic bytes. T removes successful-path diagnostic
calls, retains only records after original refusal/discard/capturefailure.
Original R predicates, mutation, owner/route and deadline remain; no refit.
Fresh scoped IME+6contracts gate LIVE8158, oldSIexactcgroupempty/5PIDgone/VT1.
SI actual75 was owned-model-server descendant cleanup after both actorparents0;
PID3738319/t14390320 stopped with authenticated pidfdSIGTERM; no unrelated
process changed. Receipt`SI-owned-orphan-cleanup.json`, strongSIclosure retained.
Scores/options/limits: `decisions/2026-10-14-cursor-failure-only-diagnostics.json`.
FullR332P67F33B remains acceptance; no partial PASS promotion.


## S native diagnostic complete:10PASS4FAIL1BLOCKED15; cursor PASS only

Original public Firefox field1 15plans +passive wire on metadata-only S167ca/37082
completed. Exact five processes gone, cgroupempty, VT8→VT1. Cursor phase
seeded, allactualreceipt transitions preserved and exacttargetPASS. This is
not a full R-state-history replay or a functional repair: retained R full
cursor10FAIL remains. AllfourRShiftcallbacks in the failing excerpt were
admitted; the invalid source Shift-timeout fixture is not that native cause.
OtherS failures:prefix/undo/selection/focus, TabBLOCKED. DiagnosticDS12/21
p95142.068ms, Space4/5p9521.512ms; missingexplicit. Observer/logging overhead
NOT_MEASURED, asynctracecoverageUNKNOWN, bounded512000Bprefixnotpreserved.
Actor+wire hashes verified/local`S-diagnostic-field1/{RESULT.json,WIRE.json}`.
First failed R cursor-phase transition stillUNKNOWN. Compare retained states
before any new behavior change. Rfull332P67F33B remains the acceptance table.


## S diagnostic source gate PASS837/837; native pending

Immutable remote gate`run-QyJfLT`, local`run-9xuz3ad5/RESULT.json`, archive
925cb3c43883f4a97a7e4a7fb3b12102626811fdb9997f5a0201fa885338bb64.
IME786+sixcontracts51 PASS, all737Rust hashes match; development scope, not
release. R daemon273 evidence retained on unchanged source; not re-executed.
Remote AST/private build sequential LIVE69800. Native diagnostic not yet
started; GUIclosed/VT1. R complete332P67F33B remains sole complete baseline.
Metadata logging only, no new ownership/edit/delivery/training authority.


## S45 coverage PASS; scoped metadata diagnostic pending

Corrected source45/45 PASS19.0167s; all208 source hashes verified, no runtime
fix established. Existing trace switch now records cursor phase/grants,
actual scalar caret/count, last key and Reset capture/restore/discard.
Numeric/boolean metadata only, no word/token dump or new delivery/admission
rule. Two source files only; existing conditions and mutations unchanged.
One original public Firefox field1 diagnostic follows a fresh scoped source
and immutable private build. Full332P67F33B remains R acceptance. Diagnostic
overhead/async writer completeness UNKNOWN. Fresh context-free review spawn
was rejected by agent thread limit; no review or score is fabricated.


## S RED interpretation corrected: artificial Shift stamp timeout

The additional assertions locate loss at the first handler-first Shift
release. The helper deliberately waits for the Shift callback to return
before running ingress observation. Shift is excluded from text-inert
completion by its protected ordered-admission contract. Withholding the
observer past that deadline causes expected refusal; this RED does not prove
a runtime defect or the Firefox root cause. Keep all three RED receipts.
Corrected source fixture uses existing received observer-first Shift callbacks;
original movement/insert release-order variants remain. No production edit.


## S source-only causal RED:44PASS/1FAIL45

Actual prediction publication plus four received Shift callbacks reproduces
loss of cursor manual-source authority on unchanged R production source.
Receipt: `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/S-causal-red-RESULT.json`;
signature6928aa83a832ba5a3db159add7d2261b0155e6b41590bff649b3adfe11211c04,
18.8101s. All44R controls passed. First exact event not yet localized;
assertions added before/after Shift press/release before runtime edits.
This does not change the native332P67F33B table or establish a Firefox fix.
Both GUI scopes closed/VT1, no keys running. R10Chrome gains retained;
no model refit, local execution, delivery-route edit or installation.


## Current R browser result:332PASS/67FAIL/33BLOCKED432

Both original9-job matrices completed on R64dfd/20adb; both exact scopes
closed/all5PID-starttick pairs gone/VT8→VT1. Firefox153P44F19B216,
all216verdicts equalQ. Chrome179P23F14B216:all10cursor scenarios gained
PASS, zero lostPASS across216stable IDs. Combined10newPASS/0lostPASS
across432, no promotion because67FAIL/33BLOCKED remain. This is a native
Chrome improvement, not a Firefox fix or model retraining.
Chrome receipt native64dfd-chrome-proof.json SHA
acf2ea807da3db679563bccf53f7eb17c82cb4c3e1ee25ead7a7ca2e9ac783d1.
Firefox a6747721a0a3d14daf281eb9a909c79ccdde73fcdd559f5a85cb855ead111a76.
Standard:p95Firefox118.867ms420/420, Chrome110.429ms406/420;
functionalDS Firefox142.074ms100/210, Chrome126.096ms158/210.
Space37/50and38/50, Tab0/10each, selection0/10FF10/10Chrome.
Allmissing remainexplicit;evdev write-return→exactAT-SPI, kernelrelease
NOT_MEASURED. Scopedprivate writer proof:3visitedfilesunchanged, public
recent_actions positive; tracecoverageUNKNOWN, no universalauditclaim.
Source1109/1109+review9 retained; R mechanism stays as next baseline.
Next: prove the first native Firefox cursor transition lost in R; source
fixtures currently omit actual visible prediction/gesture/interleaving.
No unchanged failed input retry, no core rollback, no production installation.


## R full Firefox native FAIL153PASS/44FAIL/19BLOCKED216

Original9 jobs finished0/noheldkeys. Exact scope closed, all5 PID/starttick
pairs gone, VT8→VT1. Full R Firefox receipt `native64dfd-firefox-proof.json`
SHAa6747721a0a3d14daf281eb9a909c79ccdde73fcdd559f5a85cb855ead111a76,
localbdir:standard60PASS, panel6PASS, functional87P44F19B. All216stableIDs
match Q:0newPASS/0lostPASS. Native cursor repair remains unproved/FAIL.
Standard420/420 timing samples:p95118.8668ms; functional DS100/210
p95142.0744ms, Space37/50p9526.0197ms; Tab/selection0/10, missingexplicit.
Clockevdev write-return→exactAT-SPI; kernel releaseNOT_MEASURED.
Raw native64dfd-firefox-raw-1791942539350123327 plus all9primary JSON
receipts retained unchanged with supplement. Source1109/review9 remain
separate. NextChrome original9 onR, then causal source/live boundary work.
No promotion, production installation, core rollback or unchanged retry.


## R current native partial: cursor still FAIL, no promotion

New R bytes pass Firefoxstandard60/60 andpanel6/6. Original functional
fields1–2 give18PASS/10FAIL/2BLOCKED30; both cursor cases still refuse the
first exact Double Shift although actual source and caret match. This is
not a native fix. Source1109/1109 and review9 are retained separately.
Excerpt `R-native-cursor-first-failure.json` under localbdir retains the
capped async trace and precise source/candidate binding. It does not log
CursorEditing presence or prove its first exact loss. At firstLeft there
is a visible display prediction, full actualSSI6/caret6 and UnknownStart;
manual RPC later refuses context_authority. No new hypothesis is promoted
without a causal source schedule. Finish original full matrices; no retry
or actor changes and no core rollback. Full Qtable stays322P77F33B432.


## R final source gate PASS1109/1109; native acceptance pending

Focused44/44 and fresh eight-target1109/1109 PASS, immutable remote
run-wznQ1e, archive `0e127076801a8318e4de8fb4d35f3089087f69f0afd42748eaafb5155a6e5e62`. Local receipt
`/home/ubu/.cache/lay/development/run-6x6vdp47/RESULT.json`; all737Rust file hashes match this checkout.
Final independent review2/2 closed9/10; no third review. Old failure receipts
and deterministic six-ID registration RED remain retained. The tested fixture
correction uses the existing exact dispatcher Ping barrier; runtime routes
are unchanged. Next: remote AST, immutable private build and full original
Firefox/Chrome9jobs each with latency/privacy. TaskOPEN; Qfull table remains
322PASS/77FAIL/33BLOCKED/432 until new native matrices complete.


## R current next gate

Final read-only review2/2 is completing. Registration causal RED is retained
and the existing strict dispatcher barrier now covers Cycle09 registration
and the interior fixture's transition to metadata. First barrier44 passed
all old controls/erasure and found one queued exact metadata reply; that
follow-up uses the same barrier, not a runtime or timeout change. Final
focused44 running; then fresh broad gate. Prior full failures remain retained.
No candidate build/staging or changed-byte native result.

## R fixture registration handoff: causal RED six IDs

Second broad1108/1109 failure is retained: manual V3 erasure refusal despite
valid snapshot/revision/epoch and exact authority. New registration oracle
proves six focused fixture IDs entered engine registration with unfinished
exact absent-object callback replies. Erasure:Reset63011+release63012; cursor:
End release95047. Receipt `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/R-registration-causal-red/RESULT.json`,38PASS/6FAIL/44. This proves
the completion gap; the historical receipt does not prove which callback was
auto-dispatched again. The strict existing standard Ping barrier is now reused
by Cycle09 manual/visible/private-visible helpers before object registration.
No runtime change or weakened expected verdict; focused44 running, then a
fresh broad gate. Final read-only review pass2/2 is running on concrete code
and this evidence. Private Q bytes and full browser table remain unchanged.

## R full source first gate:1108/1109, guard preserved

First broad R receipt `/home/ubu/.cache/lay/development/run-sgdcr974/RESULT.json`
(remote run-QFIH5m, archive f77d37cdee89ccc659cd2b403452e4a5c58144609104e3525d50a9ca1b37c00d)
executes1109, passes1108, fails one existing navigation safety test. The
explicit manual gesture correctly refused an unconfirmed/interior cursor
source but did not spend its inert pending phase. Keep the existing test
unchanged: that refusal now discards only the cursor phase. It cannot be
revived by a later SSI. Focused43 running; fresh full gate and final review
remain required. No build/native staging or authority change.

## R focused41 GREEN; full source and native still pending

All eight authenticated cursor re-edit positives now PASS in both release
orders, with empty/prefixed and restored/changed text. Q38 prior controls and
two purpose/adverse-receipt tests also PASS:41/41,18.453s. Receipt
`/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/R-first-green/RESULT.json`. The remaining handler-first failure came from normal
Reset cleanup publishing a new tail epoch before the inert receipt was rebound.
The same existing pending slot is now rebound before cleanup; no release
settlement, word-start grant or extra owner is invented. Generic readout,
Space, Tab and learning remain excluded until explicit manual consumption.
Additional identity/metadata checks and full source gate are pending. No new
private build/native run: full Q table remains322PASS/77FAIL/33BLOCKED.

## R cursor provenance: causal RED and unwired draft — 2026-10-14T00:46:00.937428+00:00

Actual cursor trace first loses locally owned suffix on Left, before End. The
source predecessor is UnknownStart with an existing exact manual grant; this
experiment does not grant KnownStart. Authenticated source RED39:38 prior
controls PASS, one new test FAIL across all eight prefix/edit/order variants.
Observer-first refuses authority; handler-first additionally refuses admission.
Receipt: `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/R-causal-red/RESULT.json`, proof signature
`f0f6fef006b6ddfdd9a5022092778a87d920d2879b320b81ddfc82a40eba6fc0`.

Local CursorEditing helpers occupy the existing pending receipt slot. They are
unwired, uncompiled and uninstalled. Plan review1/2 scored8/10; final review2/2
remains reserved for verified implementation. No general suffix/Space/Tab grant
is permitted. Current installed private test bytes and full432 table remain Q
322PASS/77FAIL/33BLOCKED. GUI is closed; laptop runtime authority unchanged.
Next: wire exact authenticated key effects, actual SSI, matched Reset and
manual-only consumption; reject stale or contradictory receipts.


Обновлено: 2026-10-13T23:24:26Z. Checkout: `/home/ubu/projects/lay-space-boundary-shift-20261007`,
ветка `codex/space-boundary-shift-20261007`, HEAD `d362e7c82cb14f3d2aab123b9130707f1843ba02`.
Владелец архитектуры и полных доказательств:
[firefox-input-stability-2026-10-05.md](../architecture/firefox-input-stability-2026-10-05.md).
Этот журнал индексирует эксперименты и определяет порядок следующего шага;
полные журналы, исходники и измерения остаются в указанных receipts.

## Текущая опорная версия

**Q — SOURCE PASS / BOTH FULL BROWSER MATRICES FAIL / NO PROMOTION.**
Неизменный source gate: `/home/ubu/.cache/lay/development/run-61bj0v7o/`,
remote `run-cht3Zw`, archive SHA-256
`e1f0e3864aeb3f1f9669270960b3b0119367ce2e130d17f5f7a5214a56adf8f5`.
Focused38/38 и свежие восемь development targets1105/1105 PASS;
два независимых review9/9, remote AST734 Rust hashes совпадают.
Это выбранный development scope, не весь репозиторий и не релизный PASS.

Текущие private test bytes:
IME `399ffa890002bc6ce55b869bc30138f77656574b55be173fd59c91d37f7a5291`,
daemon `c49c44cb7776051433fc7d77ad0d5ac4d5f78f04b402895ffe1363950c3e3d97`.
Оба GUI закрыты: exact scopes empty, исходные PID/starttick gone,
VT8→VT1. Локальная установленная версия не менялась.

Q Firefox: standard60PASS/60, panel6PASS/6,
functional87PASS/44FAIL/19BLOCKED/150 — 153PASS/44FAIL/19BLOCKED/216.
Все216 stable IDs сравнены с O: один новый PASS (private/active/field1),
ноль потерянных PASS; остальные215 verdicts совпадают.
Diagnostic private20/20 PASS сохранён отдельно от исходных девяти jobs.
Standard speed420/420 measured, p95 120.982ms; kernel release NOT_MEASURED.
Первичный receipt: `native399ff-firefox-proof.json`, SHA-256
`93af9b30e3faf40622f4c6bda2dee877b5766ec4b6eed1dd35ad762753b72de6`.

Q Chrome:169PASS/33FAIL/14BLOCKED/216; все216 stable-ID verdicts совпали с O.
Standard58PASS/2BLOCKED, panel6PASS, functional105PASS/33FAIL/12BLOCKED.
Standard speed406/420 measured, p95 113.861ms;14missing остаются явными.
Primary receipt `native399ff-chrome-proof.json`, SHA-256
`73a88c47a24bff2d7d54cff2e9db09bec3f06865f8f23f5d74f926a0fd3d1365`.
Private writer-root scoped proof PASS: три посещённых файла не изменились;
public positive control изменил recent_actions.jsonl. Trace coverage UNKNOWN.
Текущая полная Q таблица:322PASS/77FAIL/33BLOCKED/432;1новыйPASS/0потерянных.
Receipts и stable-ID comparison лежат в
`/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/`.

## Реестр последних экспериментов

| ID | Гипотеза / изменение | Проверка | Решение и запрет повторения |
|---|---|---|---|
| M | При действительном replay текст может опережать неподвижный caret; сохранить только строгий парный прогресс до точного конца | causal RED, focused5 PASS, включён в N1092; отдельный native M не заявлен | Сохранить механизм и отрицательные проверки. Не расширять произвольный caret lag |
| N | PRIVATE запрещает обучение/историю, но разрешает явный Double Shift в обычном поле | focused19 PASS, full1092 PASS, Chrome-private20 PASS + реальные writer roots; полные browser matrices FAIL | Сохранить разделение приватности и защищённых полей. Не возвращать общий запрет Double Shift по PRIVATE |
| O-R0 | Уже подтверждённое слово теряется, если managed release обрабатывается раньше observer | causal3:1FAIL/2controlsPASS; `o-late-managed-release-red-ad5ufwag/RESULT.json` | Причина воспроизведена. Старый тест closed-word/preedit не заменяет active managed-commit repro |
| O-R1 | Любой plain release текущего владельца сделать Passive, cleanup обработать раньше ожидания stamp | focused17 PASS, но full1096:1081PASS/15FAIL; `run-epln3f0l/RESULT.json`, remote `run-WE0tvu` | **REJECTED.** Ломает обычный release fence и ordered replay settlement. Не повторять широкую Passive-классификацию. Код сохранён отдельно; ни сборки, ни установки |
| O-R2 | Сохранить обычный Key/fence; только факт уже завершённого подтверждённого release хранить в существующем bounded stamp store и поглощать при точном позднем ingress | Source1101 PASS, review9; full Firefox152P45F19B/Chrome169P33F14B | Сохранён узкий механизм; source PASS не закрывает native FAIL |
| P | Поздний release после подтверждённого Reset должен завершить уже обработанный press, сохранив ранее полученные context metadata без восстановления old word authority | Focused33/full1104 PASS, review9/9; private diagnostic19P1F | Сохранён. Первый новый отказ — точный acknowledged NBSP потерян при held-Space Reset; полный native P не повторяли после диагностического FAIL |
| Q | Сохранить точное acknowledged представление owned Space, включая NBSP, через существующее одноразовое held-Space Reset | Focused38/full1105 PASS, review9/9; diagnostic20P; full Firefox153P44F19B | Сохранён; Chrome Q следующий. Никаких новых owner/route/таймеров или послаблений proof |

## Отвергнутые решения

- Увеличить stamp timeout: маскирует порядок обработки и добавляет задержку;
  не доказывает право на слово.
- Повторять ввода/refresh до случайного PASS: не исправляет первый переход,
  меняет сценарий и знаменатель доказательства.
- Восстанавливать KnownStart по наличию буфера или handled-cache: cache не
  доказывает текущего владельца, содержимое и границу слова.
- Делать observer Passive для всех ordinary releases до исполнения callback:
  отвергнуто полной source-проверкой O-R1, даже при focused17 и review9.
- Ослаблять SafetyGate, edit verifier, protected fields, точный snapshot или
  добавлять исключение по слову/браузеру: не является исправлением механизма.

## Порядок работы, предотвращающий круг

1. Перед правкой прочитать этот журнал и найти первый потерянный переход.
   Записать отдельный ID, точную опорную версию, изменяемый механизм и ожидаемый
   результат. Не начинать второй эксперимент одновременно.
2. Отвергнутый механизм повторять только с новым причинным доказательством,
   которое опровергает прежнюю причину отказа. Указать ссылку на него до правки.
3. Сохранить исходники и receipts каждой неудачи. Возвращать только изменения
   текущего отвергнутого эксперимента, сохраняя проверенные M/N и прежние fixes;
   не откатывать ядро целиком и не использовать dirty main как базу.
4. После узкого causal/controls PASS включить **все ранее упавшие проверки этого
   механизма** в обязательный набор. Затем пройти весь прежний affected scope,
   сохранить совпадающие/новые/потерянные PASS по стабильным ID.
5. Code review и native build после общего source PASS. Review score не заменяет
   проверку. Лимит review каждого описанного эксперимента — максимум два прохода;
   доказательства отвергнутого варианта не переносить на другой код.
6. Native на точных новых байтах: исходные Firefox/Chrome60+6+150, скорости с
   required/measured/missing, реальные writer roots для приватности. Source PASS
   не закрывает native FAIL/BLOCKED/NOT_TESTED.
7. Менять статус на DONE/commit/push только после обязательных доказательств.
   Перед передачей обновлять текущее состояние и ровно один следующий шаг.

## Следующий шаг

R-D0: на неизменных Q bytes выполнить один bounded public Firefox field1
диагностический corpus15 с неизменным actor/body и пассивным exact IBus wire
capture, включая FocusIn/Out, Reset, SSI, key callbacks и output signals.
Это diagnostic, не новая полная матрица. Обычный trace512KiB ротационный,
prefix_preserved=false, поэтому он не доказывает начало всех старых отказов.
Нужен первый измеренный переход для общих focus/cursor failures; лишь затем
варианты решения/score/recommendation, causal source RED и review. Не менять
preedit mode по гипотезе: текущий source уже отправляет CLEAR=0. TD-121 OPEN.

### Исторический следующий шаг O-R2

Закончить source draft O-R2 и его отрицательные проверки: observer-first fence
сохраняется; handler-first matched managed/native release не оставляет orphan;
completion одноразов, связан с полным header и key tuple, ограничен старой
capacity и не даёт прав после FocusOut/Reset/ContentType/owner replacement.
В новый focused набор обязательно включить все 15 упавших строк O-R1, затем
пройти тот же общий development scope N. GUI остаётся выключен до source PASS.

## 2026-10-13: проверка повторов и первый O-R2 source verdict

Проверены22 сохранённые candidate BUILD с неизменными source request:22 разных
отпечатка файлов IME, точных повторов0. Исключены отдельные test paths; inline
tests/comments могут оставаться в файлах. Это проверка точных байтов, не
семантической идентичности и не всех промежуточных незаписанных правок. Receipt:
`core-built-candidate-repeat-audit-20261013.json` в текущем evidence cache.

O-R2 первый source focused28:27PASS/1FAIL, 16.835374405s,
`o-completed-release-source-okgy8u25/RESULT.json`. Все ранее упавшие O-R1 test IDs
проходят. Единственный новый test incorrectly demanded identical generation
after a Reset whose local scope/metadata was not eligible for the fast path.
Требования разделены без изменения runtime: отдельный actual admitted
UnknownStart positive сохраняет точный token/scope; unproved post-Reset negative
не получает KnownStart или manual authority. Старые guard tests не изменены.
Focused29 и общий affected scope ещё не проверены; не начинать native/review.

### 2026-10-13T19:39:31Z: точный повтор найден и автоматический stop проверен

`o-completed-release-source-lw6i8hi9` и `...-y1q6d2oi` имеют одинаковые
source hashes и29 выбранных тестов; оба28PASS/1FAIL. Причина повторного запуска:
локальная замена assertion остановилась на ошибке, но отдельный следующий shell
процесс всё равно передал прежний файл и запустил тесты. Это ошибка исполнения,
не новая гипотеза. Она сохранена явно, не скрыта аудитом22 готовых сборок.

Редактирование и передача теперь выполняются одним Python orchestration: ошибка
редактирования останавливает последующие шаги. В текущий remote source helper
добавлен fingerprint205Rust source + точный набор тестов и stop для неизменённого
FAIL. Старые первичные receipts не переписывались; signatures хранятся sidecar.
Проверка стопа на заведомо прежнем source map: `...-v05x8q54/RESULT.json`,
`STOP_REPEATED_FAILED_SOURCE`, новых тестов0, до компиляции. Это self-test guard,
не новый тест ядра. Helper:
`/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/o-completed-release-source-probe.py`.
Новый исправленный тест требует закрытый bridge для неподтверждённого позднего
callback; допустимые managed/native/UnknownStart positive сохраняют no-orphan
и exact token/scope. Runtime код этой коррекцией тестов не менялся.

### 2026-10-13T19:40:35Z: O-R2 focused29 GREEN

29/29 PASS, 16.580660436s, source proof_signature
`605223c4c965ebf5cc94a386237f614601cfe743988b94e71a9d22348f1ba7ac`, primary
`o-completed-release-source-49f0u4qb/RESULT.json` SHA-256 `54110681c04193e4a2704f885199b166dee6b259cf9240cd21c4e79510d0a17e`.
Все8 ранее упавших стабильных test IDs O-R1 включены, исходные guard tests
не изменены. Допустимые managed/native и UnknownStart сохраняют точный token,
scope, epoch и не оставляют orphan; неподтверждённый post-Reset callback сохраняет
закрытый bridge. Fetch9files включает7 форматированныхRust + manifest3143 и
known_failures; все205Rust SHA совпадают. Общий affected source scope pending;
review/native не начинать до его PASS.

### 2026-10-13T19:46:44Z: O-R2 full development GREEN

1100 selected/executed/PASS,0FAIL,259.9s. Receipt `/home/ubu/.cache/lay/development/run-5erfwyt3/RESULT.json`,
remote immutable `/home/e/projects/lay-development-runner/run-CdwrRH`, source archive
`f30df6eefaee323eff17e0ec81acae2ec8fe7ffa93efbe7d90284870aa1f20de`. Same eight explicit targets as N; FMT PASS.
This is the full recorded affected development scope, not entire-repository
release acceptance. All former O-R1 source regressions remain in the gate.
Current replacement review1/2 starts only now; no native build/acceptance yet.

### 2026-10-13T20:03:16Z: review1 proof issue fixed, production preserved

Review1/2 score8, no confirmed production defect. Authentication negatives used
the same serial as their positive and could be masked by duplicate rejection;
now each row has its own complete HeaderKey. Focused29 refreshed PASS in
`o-completed-release-source-qx3flqni/RESULT.json`. Dirty completion original
assertions now run observer-first and handler-first; a new actual queued
Reset-before-release/handler-first schedule proves old token stays revoked and
late completion leaves no orphan or restored word. Focused30/30 PASS,
16.818284944s, `o-completed-release-source-esjw0_ey/RESULT.json`,
SHA `1cd6b66ba80eaf10b45bcfc5a255d4993ff0eca9b9795de64145a4a9bba9504f`, all205Rust match. Four production files unchanged.
General source refresh needed for new fixture set, then final review2/2.
Previous1100 source receipt worker time is251.6305s;259.9s was controller wall,
not worker latency. Neither is native response time.
Dependency: current zbus async-io observer and callback share the same single
executor thread and ingress apply/refresh/publish has no await. Cross-owner
replacement still has store-level proof; actual Reset schedule now added.
Physical matrices/speed/private-write proofs remain NOT_TESTED for O-R2.

## O-R2 supplemental full1101: fixture FIFO failure retained

`run-9fun3w7c/RESULT.json` / immutable remote `run-bFjOId`:1101 executed,
1099PASS/2FAIL, controller255.2s. The new lifecycle test expected reply92501
but got the earlier92500; handler-first dirty-preedit expected an Error reply
but received its genuine Signal first. Both are raw test-peer FIFO assumptions,
not a demonstrated runtime defect. Focused30PASS does not override fullFAIL.
The new release helper now uses the established serial-aware next_peer_message
filter via the normal output collector; it does not synchronously consume one
raw message or discard signals. Lifecycle and new post-Reset fixture use the
same reader. Production4files untouched, no build/native yet.

### 2026-10-13T20:19:12Z: refreshed source GREEN with unchanged daemon proof reused

After the fixture FIFO repair, focused30/30 PASS16.868418486s in
`o-completed-release-source-0omlkfgl/RESULT.json`, SHA
`eb01a2cdb243ec395c1bfcc17a943e346cca2adf65194abc96278ef03989bf31`.
Fresh full IME bin and six integration contracts:828/828 PASS, worker
104.381220s, local `/home/ubu/.cache/lay/development/run-1t0exf6o/RESULT.json`, immutable remote
`/home/e/projects/lay-development-runner/run-T9RNFT`, archive
`c08324a27694bf79ab515f4cf20b8d61a9ca4f94384168839f55fa1b18d6f483`. Daemon273 passed in the prior eight-target
`run-bFjOId`; its relevant source/dependencies/configuration are unchanged.
Binding receipt: `O-R2-daemon-reuse-binding.json` in current evidence cache.
Combined recorded affected scope is fresh828 plus reused273; this is not a
fresh1101 run or entire-repository release acceptance. Prior full1099PASS/2FAIL
remains FAIL on disk. Four production files unchanged since first full1100GREEN.
Review2/2 now permitted; build/native are pending, N private runtime unchanged,
GUIOFF, laptop unchanged. TD121 remains OPEN.

2026-10-13T20:25:34Z — O-R2 final independent code review2/2:9/10, no blocking production
defect, build/native permitted. Reviewer `/root/completed_release_final_code_review_20261013`
independently verified immutable source and reused daemon identity. Owner generation
replacement remains store-level proof; actual Reset-before-late-ingress tested.
Fresh AST/architecture PASS46.5811s, `O-R2-graph-1791922806460946036.log`,
4 graph/receipt artifacts fetched and hash-verified. Runtime Rust unchanged.
New native/latency/private-writer proof NOT_TESTED. Next immutable build from
`run-T9RNFT`, then private staging/original browser actors; TD121 OPEN.

2026-10-13T20:32:43Z — O-R2 immutable build PASS183.408107s from current
`run-T9RNFT`; IME `c99b31aaa4a37309bc56747c1edcfc5bad5004c010d76da054d0868ab566acce`, daemon
`6e67bfaed56891dec88cc0520a819ac9954a572ac360b2da187c811346be88aa`. Staged only in remote private RUN,
verified N backup `staged-before-O-text-inert-release-1791923355841483469`.
Original actor hashes unchanged. Fresh finite seat-z/owned keyboard ACL and
zero-key PID/tick/executable/CG attachment proof validated; original Firefox
051-059 queued216 required. Scope `0::/user.slice/user-1000.slice/user@1000.service/app.slice/lay-verify-1000-2527394.scope`.
Native semantic verdict, speeds and O private writer proof pending; no promotion,
laptop unchanged, TD121 OPEN. Controller seat activation initially used an
unsupported verb; corrected to `loginctl activate` before GUI/input. No source
edit/build/test repeat occurred because of that controller error.

2026-10-13T20:46:23Z — O-R2 Firefox full native FAIL retained. Standard59PASS/1FAIL,
normal20PASS/private19PASS1FAIL(active field1)/fullscreen20PASS; panel6PASS.
Functional150:87PASS/44FAIL/19BLOCKED, no NOT_TESTED. Source bindings and original
actors unchanged. Primary `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/nativec99b3-firefox-proof.json`; raw
`/home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/nativec99b3-firefox-raw-1791924302611571081/RAW.json`. DS414/420 measured, median105.260/p95118.295/max133.731ms;
functional DS101/210 and Space37/50; Tab0/10/selection0/10. Clock evdev write-return
to exact AT-SPI target; kernel release NOT_MEASURED. Scope2527394 closed, all bound
PID/ticks gone, original VT1 restored before assembly. New private1 failed reverse
after probe removal; trace Reset reason missing_predecessor_or_post_reset_token,
live bridge token but manual authority false. This is measured sequence, not yet
a source causal root. Preserve O-R2 and preceding source fixes; do not repeat O-R1
or weaken authority. Next Chrome same exact bytes, then source causal proof for
remaining native sequence. No promotion/commit/push/laptop change; TD121 OPEN.

2026-10-13T21:02:42Z — O-R2 Chrome full native FAIL retained:58PASS/2BLOCKED standard,
private20PASS, panel6PASS; functional105PASS/33FAIL/12BLOCKED. Blocked seed fields
normal/fullscreen Space are field2 in both O-R2 and N; all216 case statuses match N.
DS406/420 measured median91.789/p95109.825/max124.717ms; functional DS138/210,
Space38/50, Tab0/10, selection10/10. Clock evdev write-return→exact AT-SPI target,
kernel release NOT_MEASURED. Primary `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/nativec99b3-chrome-proof.json`,
raw `/home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/nativec99b3-chrome-raw-1791925219090151196/RAW.json`. Actual private20/20 and3visited writer-root files
unchanged; enabled public positive recent_actions.jsonl changed. Four quiescent
snapshots, no extra audit input; `O-chrome-private-sink-proof.json`, trace completeness
UNKNOWN. Owned scope2584204 closed/all5PIDticks gone21:00:18UTC; VT1 restored.
Both original216row browser matrices remain FAIL. Retain source30/fresh828+reused273
and two reviews(8,9) separately; they cannot close native authority/functional
failures. Next source causal reproduction of managed append/native backspace/Reset
missing predecessor using existing reducer/real headers, then minimal mechanism
repair. No whole-core rollback/broadPassive/newowner/route/guard weakening.
TD121 OPEN/no promotion/commit/push/laptop change.

2026-10-13T21:16:21Z — P causal RED:1FAIL/2controlsPASS, 13.272402s,
`/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/P-source-probes/p-confirmed-release-source-d_r20233/RESULT.json`, all205 current Rust hashes match. New actual managed press,
Reset, exact full SSI, handler-first matched release reproduces lost authority;
observer-first control reaches expected state. Production O-R2 unchanged. First
live failure is release10896 refused_timeout plus later orphan Key, before the
Backspace symptom, correcting the earlier downstream-only diagnosis. Difference
from original simple O test: actual Reset/confirmed receipt between press/release.
Decision2026-10-14-confirmed-reset-owned-release.json:9/10 current-owner handled
zero-effect completion without unrelated local word-scope equality;6/10 rebind
word scope;2/10 longer timeout. Terminal scope guard, unpaired fences, current
owner/metadata/one-shot bounds preserved. Plan review1/2 pending; no runtime edit
or new native claim. Next strengthen exact same source case through Backspace,
then implement the minimal eligibility distinction after independent review.

2026-10-13T22:03:12Z — P33 source30PASS/3FAIL, `p-confirmed-release-source-48tbgg95/RESULT.json`,
16.826417s. New independent reducer unit proves word-only Reset clears admitted
field metadata; original pending confirmed receipt republishes it only on a later
manual request. One eligibility predicate cannot repair this alone. Decision P
now retains existing field attributes only in observed_word_reset; all other revoke
paths unchanged, None never becomes Some, word token/lineage still revoked. No
new owner/cache or input transport. Original observer-first may publish a new
token/scope; exact equality applies to the new handler-first retirement branch.
O-added unproved negative will assert actual manual NotHandled/no edit/learning
instead of using an IPC readiness refusal as a proxy for word authority; all
original canonical mutation/unpaired/lifecycle guards retained. Source repair
pending, both full nativeFAILs retained and no installation/build repeated.

2026-10-13T22:08:18.907214Z — P33 metadata repair31PASS/2FAIL, `p-confirmed-release-source-9v962y99/RESULT.json`, 16.850514s. Real Reset/SSI/release/Backspace/manual positive and reducer metadata unit now PASS. Both remaining negatives stop before exercising release: matching current token/UnknownStart scope is valid and is not word edit permission. Assert explicit UnknownStart plus retained actual ManualToggle NotHandled and exact state/no-output/no-learning instead. Production unchanged for this fixture-only correction; full source/native remain pending.

2026-10-13T22:09:57.874111Z — P33 fixture clarification32PASS/1FAIL, `p-confirmed-release-source-mnfo7dfm/RESULT.json`, 16.879893s. Original O unproved-word actual NotHandled passes. New no-SSI fixture hits existing legacy LocalPending mapping to Handled(current layout), not a text effect. New negative asserts actual RequireSurroundingText/pending flag, unchanged tail/epoch, UnknownStart/no exact handoff, no Commit/Delete/Forward or learning. Runtime outcome mapping untouched; third P33 current rerun10393 has changed source/test fingerprint. Native totals retained.

2026-10-13T22:10:34.881049Z — P focused33/33PASS,16.866132s, `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/P-source-probes/p-confirmed-release-source-5aj0pbhy/RESULT.json`, SHAd1ab1791552004dd1b8b2848dd0b24a09f989c58f115cd5722b4afdb7c22a958. All205 remote-formatted production/test Rust hashes verified against local. Actual handler-first and observer-first Reset/SSI/release/Backspace/manual positive; private/password/None metadata lifetime unit; original O30 controls and both actual word-authority negatives pass. Next fresh full eight targets (IME,daemon,six contracts), independent context-free P review2/2, graph, immutable build. O native321P78F33B retained; no P native claim, no promotion/laptop changes.

2026-10-13T22:16:36.687991Z — P fresh eight-target source1104/1104PASS, worker256.078348s/controller264.3s. Local `/home/ubu/.cache/lay/development/run-daqc9vwf/RESULT.json`, remote `/home/e/projects/lay-development-runner/run-qrlOJ6`, archive2c5e359a99d92b86a7c50c4a9032d59023d8bd112839020704814d2f13b908e3. All205 IME/daemon Rust hashes match local. No reused daemon denominator. Independent context-free P final code review2/2 running; no P build/native yet, previous nativeFAIL totals retained.

2026-10-13T22:18:37.210691Z — P final independent context-free code review2/2 CLOSED9/10, `/root/confirmed_reset_release_final_review_20261014`; no material findings. Existing full-token/auth/metadata/one-shot and terminal-scope fences retained; admitted metadata lifetime repair accepted; actual pending/no-edit and unproved NotHandled negatives accepted; original O controls unchanged. Source33/33 +fresh1104/1104PASS; P nativeNOT_TESTED and prior321P78F33B remain FAIL. Next remote final AST, immutable buildrun-qrlOJ6, private staging/finite seat, focused original Firefox private standard before full matrices.

2026-10-13T22:20:46.801269Z — P remote final AST PASS20.854183s, `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/P-final-graph-receipt.json`; all734 Rust files remain identical to immutable gate request; four generated graph artifacts fetched with SHA verification. Source33/fresh1104/reviews9,9 complete; immutable run-qrlOJ6 candidate build live session32723. GUIOFF; O binaries unchanged until explicit private staging after build. No local AST/tests/input/install, no native acceptance claim.

2026-10-13T22:27:55.785145Z — P immutable run-qrlOJ6 build183.471569s: IME48235f612f8ce4e2c1b19f9a2605ebe6d3f73efe7de3aa2652eeae2f6efca7ae/8242960B; daemon2feb97733e6ff4ac7ae56795248d7ca9e6f3bd4e3a4a29339741839cc544dfd0/9264592B. Private-only stage verified O backup `staged-before-P-confirmed-reset-release-1791930233861523463`. New finite seat-aa PID2875048/t12779527/session3050/VT8. One controller validation failed because loginctl needs repeated -p flags; same new seat verified/resumed, no GUI/input/build repeated. Owned key ACL immediate event11/PID2876945/t12783267/cg2876924. Setup002003005 allparent0/noheldkeys; P-firefox-zero-key.json all5PID/tick/exe/cg/actorpins sourcebound. Original actor private20 diagnostic910 LIVE actualexec9635/read-only monitor7603, source33+1104 and review9,9 complete. No P full matrix or promotion claim yet; prior O matrices retained.

2026-10-13T22:33:55.036992Z — P original-actor private diagnostic19PASS/1FAIL/20; `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/P-native-private-diagnostic/RESULT.json`, SHA8b6c1770c41ed84a4e9f0edc196378c9c5fde0778044483be09d265ebe349057. Old private active1 passes, but private Space8 burst allfiveFAIL while both ordinary gesturesPASS; no same-source full matrices launched. Native clock ordinary40/40 p50105.768/p95117.956/max119.609ms; burst95/100 p50108.678/p95117.061/max117.989ms, five missing samples excluded; kernelreleaseNOT_MEASURED. Matchedtrace1ee794df4feaf0a99a2517d3bf8138095b4f5a908720e797ef192d757882e17d lines2028–2035: actual owned Space NBSP acknowledged and exact SSI7 confirmed at epoch2344, then Reset9439 arms unconfirmed proof and clears snapshot; managed Space release9440 accepted observer-first, no orphan; first manual refused context_authority with bridgeTokenLIVE. Need new source causal test for confirmed owned boundary/late Reset/no newSSI; preserve P fixes and reject timeout/transport/broadPassive repair. Actual9635+monitor7603 CLOSED0, diagnostic parent0/noheldkeys; strongscope2876924empty/all5ticksGone/VT1 restored22:30:00UTC, SIGTERM15 after intentionalSTOP. Source33/fresh1104/reviews9,9 retained; PnativeFAIL/no promotion.

2026-10-13T22:33:55.036992Z — User requires the Firefox/Chrome/total pseudographic PASS/FAIL/BLOCKED/total table in EVERY Lay status. Rule added to AGENTS.md; use latest completed full receipts (currently O321P78F33B/432), display diagnostics/source gates separately, never replace full totals with partial runs.

2026-10-13T22:37:47.856794Z — Q causal plan after P diagnostic: existing owned closing-Space capture still requires literal ASCII Space despite independent exact acknowledged NBSP producer. New decision2026-10-14-acknowledged-owned-space-reset.json rates existing Unicode whitespace predicate9/10; new state4/10, normalization1/10 rejected, timeout/extra SSI3/10. No runtime edit. New source-only actual confirmed owned ASCII/NBSP Space followed by held-key Reset/no newSSI and both release orders; retain P33, original closing-Space14 and contradictory boundary19-case guards. No word/phrase/browser literal exception, transport/owner/SafetyGate change.

2026-10-13T22:39:47.262642Z — Q causal source RED37controlsPASS/1newFAIL/38,17.653259s, `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/Q-source-probes/q-acknowledged-space-source-baf1zjgq/RESULT.json`, SHA8a44eb0d3c3f742e8d4c0aea877f86bbba748f237c7d7be9f174e75f4202549e; all205 hashes match formattedlocal. Actual ASCII held-Space path passed; NBSP exact acknowledgedsnapshot becomesNone on matchedReset while ASCIIretained. No runtime edits yet. All P33 plus original one-shot/missing/select/cursor/foreign/navigation/content/other-separator Space guards pass. Independent Q plan review1/2 next, then minimal existing whitespace predicate if accepted. GUIOFF/VT1; Pprivatebytes unchanged/no new build/fullnative.

2026-10-13T22:44:32.335317Z — Q plan1/2 CLOSED9/10; production delta exactly existing closing-Space .ends_with(char::is_whitespace) plus explanation, no other runtime rule. Focused38/38PASS17.764434s, `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/Q-source-probes/q-acknowledged-space-source-x49x5hkq/RESULT.json`, SHA4548d4e7e6a30f8031ad38ac80d1aaf4f1990d07d8e8661891e7ad6d36e143f0; all205 formatted Rust hashes matchlocal. Actual ASCII/NBSP/empty+nonemptyprefix/bothreleaseorders/heldReset/no freshSSI/ManualDelegate positive passes; all P33 and original held-Space14/contradictory19 controls unchanged/pass. Next freshfull8-target gate, finalQreview2/2, AST/build/privateNative. Existing fullO432321P78F33B remainFAIL, P diagnostic19/20 retained; no Q native/build/promotion yet.

2026-10-13T22:50:25.959739Z — Q fresh eight-target1105/1105PASS, worker255.938386s/controller264.9s; `/home/ubu/.cache/lay/development/run-61bj0v7o/RESULT.json`, remote `/home/e/projects/lay-development-runner/run-cht3Zw`, archivee1f0e3864aeb3f1f9669270960b3b0119367ce2e130d17f5f7a5214a56adf8f5. All734Rust files match frozenrequest; no reused daemon/test counts. Context-free Q final review2/2 running, root production unchanged after source gate. Next final AST/immutablebuild/native; QnativeNOT_TESTED and both previous full matricesFAIL remain, no promotion.

2026-10-13T22:52:25.251774Z — Q final independent context-free code review2/2 CLOSED9/10, `/root/acknowledged_owned_space_final_review_20261014`; no material findings. Sole runtime predicate bounded by exact acknowledgement/heldkey/current snapshot/one-shot Reset; original adverse14/19 assertions unchanged. Source38/38/fresh1105/1105 and all734Rust hashbinding complete. Next finalremoteAST, immutable run-cht3Zw build, private stage/renewfiniteownedseat, originalprivate20 beforefull9browserjobs+speed. NativeQNOT_TESTED, priorfulltableunchanged/no promotion.

2026-10-13T22:56:27.366662Z — Q final remote AST PASS20.821410s, `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/Q-final-graph-receipt.json`; all734Rust remain identical to immutable run-cht3Zw. Four graph outputs fetched/SHAverified. Source38/full1105/reviews9,9 complete; private candidate immutable build16080LIVE. GUIOFF/VT1, Pprivatebytes unchanged pendingQstage. No localAST/tests/input/install or new native claims.

2026-10-13T23:00:26.868337Z — Q immutable buildrun-cht3Zw183.311931s: IME399ffa890002bc6ce55b869bc30138f77656574b55be173fd59c91d37f7a5291/8243216B, daemonc49c44cb7776051433fc7d77ad0d5ac4d5f78f04b402895ffe1363950c3e3d97/9264592B. Private stage Q backup verified `staged-before-Q-acknowledged-space-1791932221320869900`; original actors unchanged. Verifiedownedaasentinel stoppedafteroldGUIclosed; newfiniteab2979358/t12975486/session3113/VT8. Native actual74111 LIVEscope2980379, immediateownedkeyboardACL event11/PID2980400/t12977453. Setup002003005 all0/noheldkeys; zeroQ-fivePIDsource/CG/pinsPASSsetup only. Originalprivate20diagnostic911/monitor87364 LIVE, receiptfirefox-standard-private-fg01xqzw/RESULT.json; no fullQ/nativeacceptance claim. Source38/fresh1105/reviews9,9/AST734 unchanged complete; fulltablepriorO321P78F33B retained. NoheavyworkwhileGUI/no laptopinstall/input/RDP/promotion.

2026-10-13T23:02:52.488396Z — Q original private20 diagnostic20/20PASS; `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/Q-native-private-diagnostic/RESULT.json`, SHA6a200e40701f9adce1e1b0afa8b83392b5cc12b169c2210a7be9b0bdde5572de. Both prior private active1 and privateSpace8burst pass. Speedordinary40/40 p95120.396ms, burst100/100 p95118.921ms; kernelreleaseNOT_MEASURED. Parent9110/noheldkeys. SAMEownedGUI actual74111/scope2980379, all5 identities revalidated; original9 Firefox jobs051-059 nowqueued, full216 completion monitor72210LIVE/autostopafterall9parent0/noheldkeys. One controller filename lookup initially lacked leadingzero and queued zero jobs; corrected before enqueue, no native tests/build repeat. Diagnostic never aliasedas052. NoheavywhileGUI; primary432table remainsO321P78F33B until fullnewreceipt.


2026-10-13T23:24:26Z — Q full Firefox original9 complete; standard60P/panel6P/functional87P44F19B =153P44F19B/216. All216 stable IDs vs O:1newPASS private-active-field1,0lostPASS,215same. Immutable native399ff-firefox-proof.json SHA93af9b30e3faf40622f4c6bda2dee877b5766ec4b6eed1dd35ad762753b72de6; RAW native399ff-firefox-raw-1791933808802713777/RAW.json. Standard420/420 p95120.982ms, panel48/48 p95120.451ms, functional DS101/210 p95136.333ms/Space37/50 p9523.736ms/Tab0/10/selection0/10, missing remain explicit/kernelreleaseNOT_MEASURED. Diagnostic20/20 remains separately indexed. Actual74111+monitor72210 CLOSED0/ownedSTOP/SIG15; exactCGempty+fivePIDticksGone/VT8→1 receiptQ-firefox-closed.json at23:22:08UTC. No promotion; ChromeQNOT_TESTED, current mixedtable QFF/OChrome322P77F33B/432.

Collector primary-role scope fixed because Q diagnostic20 plus original3 standards produce four receipts. New assemble-scoped-candidate-browser-proof.py selects exact original9 jobs, validates parent0/noheldkeys/terminalCOMPLETE/receiptstatus/full dimensions/speed/actor+candidate pins, retains mapped diagnostic20 separately, rejects unknown same-candidate attempts and failed diagnostic evidence; never picks latest/best or discards a current attempt. Independent context-free infra reviews1/2 score6 and2/2 score8; three false-PASS gaps fixed, finalP2 historical-candidate binding fix applied after pass2/no third review. Remote10/10 fixture checks PASS Q-collector-fixture-checks.json, scopeCOLLECTOR_FIXTURES_ONLY_NOT_NATIVE_ACCEPTANCE: real216dimensions+diag40/100speed, terminalsave/cleanup/status mismatch, unknownkind, missing/duplicate diagcells, bad/nonfinite speed, older failedcandidate retained without blockingcurrent. First fixture harness glob omitted Q in diagnostic filename and failed before any collector scenario; corrected glob then10PASS, no native/code/source rerun. Next exactsameQbytes Chrome original100–108, publicpositive/privatewriter brackets, then stableID comparison before source work. Runtimeauthority/routes unchanged.


2026-10-13T23:38:07.284338+00:00 — QChrome native firstlaunch blocked sharedheavy lease beforeGUI/input; unrelated L3scope3068225 was not stopped/bypassed, resumed onlyafter lease becameavailable. Next startup actual68855/CG3079574 setup002003005/zeroSHApassed but native seat3113/VT8 Active=no/foregroundVT1 after priorFirefox restoration: allnormal20 BLOCKED exacttypedseed (340 emitted keys/firstfieldempty); private terminalBLOCKED/20NOT_TESTED. Monitor31077 CLOSED1 and ownedSTOP, actual68855CLOSED0, exactCGempty/all5ticksGone. Preserved complete attempt/archive Q-chrome-inactive-seat-attempt-1791934375202890764/ATTEMPT.json; receipt hashes0293af... and9e9129...; not erased or claimedas productregression/fullmatrix. Root preparation error: startup lacked ownedseat activation after restoringVT. Added controller require_active_seat beforeanyinput/everyoriginaljob, exactUID/PIDtick/loginctlActive+VT+Leader/foreground8. Remote no-input controls rejectinactive oldseat and acceptverifiedownednewseat, Q-chrome-active-seat-gate.json. Verifiedownedab stoppedonlyafterGUIempty; renewedfiniteac3093791/t13194367/session3181/VT8 onehour and actualActive=yes. Q-chrome-finite-seat.json properties are BEFOREactivation (Active=no); following positive gate records actualactivated seat. Source/actors/newprivatebytes unchanged. Freshactual9896/CG3094715, immediatekeyboardACL event11/owner3094736/t13196213; setup002003005all0/noheldkeys/QchromezerofivePIDpins. Originalfullmonitor92118 LIVE:100 normal19P1B, snapshotsnormal-before/after/private-beforequiescent3files, original101private running. NoheavywhileGUI. Fulltable remainsQFF/OChrome322P77F33B432 until original9 verified. Runtime/laptoproutes unchanged.

Read-only residual inspection: Firefox44F groups prefix7/undo10/cursor10/selection7/focus10;19B Tab10/prefix3/movedboundary3/selection3. Several seeds expose unaccepted suggestion after caret (e.g. fullприветное withtypedprefixпривет/caret6); focusreturnedcaret9 andselectionrawаж/caret1 are recorded observations, not root attribution. Hypothesis that output mistakenly uses PREEDIT_MODE_COMMIT is rejected by current source: preedit.rs31/632 already sends PREEDIT_MODE_CLEAR=0. No renderer or focus edit based on this hypothesis. Need actual first-transition/wire evidence after bothQmatrices before a new core experiment.


2026-10-13T23:49:40.941365+00:00 — QChrome original9 complete706.906s; primary169P33F14B/216 =standard58P2B+panel6P+functional105P33F12B. ALL216stable-ID verdicts matchO,0new/0lostPASS. Primarynative399ff-chrome-proof.json SHA73a88c47a24bff2d7d54cff2e9db09bec3f06865f8f23f5d74f926a0fd3d1365; RAWnative399ff-chrome-raw-1791935217299974275/RAW.json plus separateprimary9receiptretentionindex. Native9896/monitor92118CLOSED0/ownedSTOP/SIG15; CG3094715empty/all5ticksGone/VT8→1 at23:46:56.746492UTC. Privacy3visitedfilesunchanged+normalpositive recent_actions changed, Q-chrome-private-sink-proof.json PASS_VISITED_LAY_SINK_ROOTS, no universalcoverageclaim. Standard406/420p95113.861ms, panel48/48p95109.729; functionalDS138/210p95127.697,Space38/50p9523.970,Tab0/10,selection10/10p9521.469; allmissingexplicit/kernelreleaseNOT_MEASURED. BothfullQ432322P77F33B/0NT; across432 IDs1newPASS/0lostPASS; sourceQ38/fresh1105/reviews9,9 unchanged. Compactrepoevidence tech_debt/evidence/td121-Q-full-browser-native-2026-10-14.json; QdecisionFULL_BROWSER_NATIVE_FAIL_RETAINED_NO_PROMOTION. ResidualChrome33F undo9/cursor10/focus10/prefix1/spaceEN-RU1/spaceRU-EN1/cleanEN1;12B Tab10/undo1/movedboundary1, plusstandard2searchSpaceB. NextR-D0 diagnostic unchanged Q bytes/publicFirefoxfield1 original15plans+passive exactwire, after activeownedseat/zero setup; source edits onlyafter firstcausaltransition/plan. Routine512KiBtrace hasprefix_preserved=false so firstfield sourceattributionUNKNOWN. TD121OPEN/no publication/laptopchanges.


2026-10-14T00:02:09.383916+00:00 — R-D0 unchangedQbytes/publicFirefoxfield1/originalunmodified15plans/passiveexactIBuswire COMPLETE:9P5F1B, equals previousfullQfield1 statuses; NOTprimary216 replacement. WireR-public-functional-wire-9r0p60_3/WIRE.json, wire1698153B SHA5354a52c07cead7645253a87cede2cb5dfa2e874b5c2466cf60e6f90dc56de86; actorfirefox-functional-b38lucfg/RESULT.json, exactactor/bodypins76d329.../45ae44... preserved. Monitor89850parent9200/noheldkeys/ownedSTOP, actual38026CLOSED0, CG3151956empty/all5ticksGone/VT1restore R-firefox-closed.json. FivePIDsourcebinding R-firefox-zero-key.json, ownedseat3181Activeyesverifiedbeforeallkeys; immediateevent11ACL owner3151977/t13300102/setup002003005 all0. No source/core changes.

Measured focus: initialclientSSI textпривет/caret6, engineghostное/CLEAR0 atserial1569; clientReset2214/engine1481 -> engineclear empty,false,CLEAR0 signal1571 -> inputcontext forwards clears2785–2789. Focusreturns clientSSI2224 textприветное/caret9 beforeengineSSI1495; no engineCommitText ofное in this captured focus interval, only following typedы commit1584. Thus client text changes before new typedletter despite actualclear; further frontend/presentation root unknown, separate from cursor.

Measured cursor: sourcealreadyUnknownStart BEFORE1350 (1347/1349 settlements), exact locally observed typedtail6/currentSSI6/caret6 supplied prior suffix-manual eligibility. FirstArrow1350 clears tail6→0 via close_committed_tail_field, ghostcleared; nativearrowReset/SSIs walkcarets5/4/3, BackspaceSSI5caret2, managedиCommit+SSI6caret3 butlocalbufferonly1. End1370 -> actualSSI6/caret6 serial1371 BEFORE Reset1372, resetrejectmissingpredecessor token/clears snapshot, release1373 accepted. ActualManualRPC1257 context_authority refused, bridgealive/manualallowedfalse/refreshfalse. Cannot fix by treatingarbitraryUnknownStart asKnown or onlyretainingEndSnapshot: first owned-suffix provenance lost earlier. R-wire-focused-excerpts.json preserves all matchingclockedwire forfocus/cursor/prefix; routine512KiBtrace now containscursor tail and correspondingserials. New independentcontext-free cursorplanreview1/2 /root/cursor_authority_plan_review_20261014 READONLY running; directionsboundedexisting-editproof versusunsafe genericrefresh/no-opworkaround. No production changes until causal RED+defensible minimalplan. FullQtable still322P77F33B432; source38/1105/reviewsQ9,9 complete/no promotion.


2026-10-14T00:11:12.886616+00:00 — R cursor plan independentreview1/2 CLOSED8/10; measured initialUnknownStart plus confirmedreset exacttail6, firstArrow clearslocaltail6. Revised recommended8 typed inert manual-only editing phase in existing single receipt slot, one expected effect/currentactualsnapshot, sameowner/purpose guards, no general confirmation/Space/Tab promotion. GenericUnknown SSI1/10, End-onlysnapshot3/10, extraSpace2/10 rejected. Decision2026-10-14-manual-cursor-edit-provenance.json. Root test-only native_cursor_edit.rs/include in existing residual harness prepared: actual3Left/Reset/SSI/release, nativeBackspace, managedinsert(c or z)/Reset/SSI/release, End/SSI-before-lateReset/release, realManualToggleV3/exactVisibleTailV2; prefix/empty/bothreleaseorders; oldtokeninvalid/noKnownStart/no extra text/learning. OriginalQ38 controls selected; source R39 causalRED next remote, productionQ unchanged. Fulltable322P77F33B unchanged; GUIOFF/VT1.


2026-10-14T07:31:41.532363+00:00 — W configured repeated closed-source54 and delayed final Backspace-release54 BOTH PASS (23.965s/23.910s; receipts /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/W-configured54-pass-RESULT.json and /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/W-delayed-backspace-release54-pass-RESULT.json). Source fixture does not reproduce V fullscreenSpace9 native failure; first loss UNKNOWN. Next WD diagnostic adds only numeric/boolean metadata after existing exact-replay rejection (scope pair/current, command modifier, unexpected key or failed mirror transition), before scope revocation, no successful callback logging. No functional predicate/route/owner/timer/model changes. Decision2026-10-14-native-replay-failure-only-diagnostics; one originalstandard60 normal/private/fullscreen sequence after fresh scoped gate/AST/private byte proof, no passivewire. Partial diagnostic never replaces fullV339P60F33B432. Independent review NOT RUN threadlimit/no score; TD121OPEN.


2026-10-14T07:38:59.124904+00:00 — WD fresh scoped gate843/843 PASS (IME792+sixcontracts51; worker116.301s/controller124.8s), immutable remote run-P4dPQe/archivebec4e26e89e7271e5288992bf2d6c43b711c3e5281fb85de8a11eece70aa4847; all737Rust hashes verified against local source. Remote AST20.797s, all4 emitted artifacts fetched/hashverified. Root audit: remove only failure-only metadata helper+five calls and production tail_memory exactly equals V frozen source. No predicate/positive path/owner/timer/route/model fit changes. Private immutable build still running actual84885; no new native result yet. User says current сборка good; local installed bytes not established by that remark; preserve local runtime. Latestcomplete full432 remains339P60F33B; diagnostic-only/no publication/taskOPEN.


2026-10-14T07:49:51.288202+00:00 — WD standard60 diagnostic COMPLETE60PASS0FAIL0BLOCKED, original3parents0/noheldkeys, actual3321/driver32363 CLOSED0; exact5originalticksGone/CGempty/VT8→1. Archive /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/WD-standard-diagnostic-1791963994703664507/RESULT.json SHA66f029589a4c787c1938e184dae8b4173ad0fddb5cff04bb85cd3b12eab7beb6; all80files copied/hashverified. ZERO ibus_exact_replay_rejection records. V fullscreenSpace9 did not reproduce, causeUNKNOWN/no functional fix claimed, no unchanged repeat. Ordinary p95normal121.472/private119.020/full120.476ms all120/120; burst118.723/116.910/115.019 all300/300; kernelreleaseNOTMEASURED. Next WE one original057 field5,6 functional30 using unchanged gatedWDbytes, no passivewire; snapshot existing capped trace once at observed row completion (bounded30x512KiB) to retain failure-window callbacks missing in V. Originalactor/inputcadence untouched. Same decision extended; no source/build repeat, authority/route/model/laptop changes. Latest complete full432 still339P60F33B; taskOPEN/reviewNOTRUN/threadlimit/no publication.


2026-10-14T08:06:33.894355+00:00 — WE original057 fixed30 COMPLETE20PASS8FAIL2BLOCKED/64.105s; captured30 row traces/no errors, copied/hashverified41files; resultSHA9c3f7e23ac6a8db002b9b2ff1b76de05a35afd5cd80c2385dad9a715e54abf93 /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/WE-functional-diagnostic-1791964524400800201/RESULT.json. actual48580/driver47466CLOSED0/WE5Gone/CGempty/VT1/oneparent0/noheldkeys. ComparedV stable30 two Space losses nowPASS, allotherstatuses equalV; no functional code change, no complete matrix promotion. Prefix5 actualreplacement succeeds then layout_sync false; nextz decodedя onoldRUowner. Prefix6 layoutsyncfalse thensecondRPCbridge_admission refusal. Both start actual printable_legacy_preedit, so regular-preedit-mode speculation ruledout. First refusing ownership/dispatch predicateUNKNOWN; do not alter layout guards. Selection actualCommitа/SSI1 thenvisibleuncommittedж may be observationissue, verdictunchanged. Undo leaseNotReady3458us thenoldworksuperseded, no model/ranker/deadline fix justified yet. Allfivefailurewindows retained withactualcallbackanchors11/19/15/15/8 andcoverageUNKNOWN. LatestfullV432339P60F33B unchanged; taskOPEN/reviewNOTRUN/threadlimit.


2026-10-14T08:09:09.265446+00:00 — WF diagnostic planned from measured WEprefix loss, not an assumed functional fix. Existing owned-preedit false result with nonempty composition emits only guard booleans; existing failed blocking layout dispatch emits its enum. No successful callback logging, guard/policy/route/timer/owner/model edits. Decision2026-10-14-owned-preedit-manual-refusal-diagnostics; fresh scoped843/AST/immutableprivate build then original057fixed30/case-end trace capture once. First rejecting guard stillUNKNOWN; no broadened mode scope or optimistic decoder. GUIclosed/WEexact5Gone/CGempty/VT1. Latestfull432339P60F33B/taskOPEN/reviewNOTRUNthreadlimit.


2026-10-14T08:26:49.865780+00:00 — WF original05730 reproduces exactlyWE20P8F2B/64.100s; all30rowtraces+41files retained/hashverified, resultSHAf521df86c405005cd1744ad8cf69ae7940979f60b45ae4a8dff14e8f39babab4. actual56847/driver94588closed0/WF5Gone/CGempty/VT1. Measured prefix5/6 solefalse owned-preedit condition exact_refresh=true; all17otherguardfacts valid (legacy owner/mirror/visible/currenttoken/scope, no selection/pending/etc). Blocking dispatch ContextConflict switchedfalse follows. First producer mistake localized; no functional edit yet. WG newdecision9/10 bounded birth-witness-based admission under existing owner/InputMode transaction; broadveto removal2/10/backgroundfallback6/10. Test-only builder preserves unmarked41default and supplies markedcap from birth, real prefix/SSI/typedword,8manualgestures/decoder/Backspace/sameowner+snapshot. Nextcausal57 RED incl54controls+existingknownOwnedpositive+16refusalguards. Latestfull432339P60F33B unchanged/taskOPEN/reviewNOTRUN/threadlimit/no promotion.


2026-10-14T08:50:46.048180+00:00 — WG focused57GREEN24.179s sig4439f4e... after explicit bounded marked-prefix proof and actual localBS restoration. Focused58GREEN24.732s sigce143f87... adds12refusal classes; allold16guards (including raw marker flip) remain. New marked8gestures preserve owner/path/widgetprefix snapshot/revision and assert nextz decoder pluslocalBS, noCommit/Delete. Actual source afterprobe witness loss wasgenericBSrevocation; boundedexisting prepare/finish localBS nowretains samebirthwitness afterverifiedonechar/oneepoch, currentprefix/token/identity. Final pending-display-on-localerase check and authorize-before-negative mutation are in fresh scopedgate80258 currentlyLIVE; no nativeWG yet. Reviewdiff /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/WG-review-diff.patch relativeimmutableWF source contains only3WGsource files. LatestfullV339P60F33B unchanged; TD121OPEN/no install/promote/push/refit.


2026-10-14T08:54:27.645506+00:00 — WG first fullscoped845=844PASS1FAIL (all794IMEPASS including final pending-displayBS/new12refusals). Failure canonical typed_authority_mints_have_only_named_runtime_callers refused new fixture direct plan_ime_manual_toggle_edit. Production unchanged; no weakening of guard/canon/test. Corrected fixture calls actual named runtime manual producer, then asserts no new InputMode/visible owned-preedit effects when birthproof invalid; older independently proved routes permitted. Fresh845 source required beforebuild/native. Context-free WG reviewer spawn failed agentthreadlimit/NOT_RUN/noscore. LatestfullV339P60F33B/taskOPEN.


2026-10-14T09:01:32.977661+00:00 — WG fresh scoped845/845PASS (IME794+sixcontracts51; worker116.261s/controller124.6s), run-LItDwT/localrun-r32mz8sc/archive0d08b7e50a1996d3e17759a80686bb904a59b01a53fdb0dae5ed5256c22ea4f9/all737Rust verified. New marked-owned positive8gestures includes pending-display-beforelocalBS; 12negatives invoke named runtime producer and prove no owned InputMode/preedit transaction. Allold16guardadverses remain; no fixture mint/canon weakening. Sourcegate includes latest negativeordering and local erasure proof-only retention (no manual authority while pending). Currentbuild97576LIVE AST+immutable private binary; no nativeWG acceptanceyet. Full original9/browser protocol next, all432 stable IDs/speeds/privacy retained, no rowwatcher. ContextfreeWGreviewNOTRUN agentthreadlimit/noscore/taskOPEN; latestfullV339P60F33B/nopublish/laptopinstall/refit.


2026-10-14T09:40:16.451011+00:00 — WG Chrome zero-key setup twice rejected before any behavior input, bothclosed exact5Gone/CGempty/VT1. Root cause second capturedFocus payload unchanged (clientgnome-shell, lay_ime_ru/1), only wire serial35→47/time changed. Existing zero setup dictionary equality conflates repeated observational header with identity. Protocol decision2026-10-14-browser-zero-key-focus-identity: compare nonemptyclient+engine path and retain bothheaders; existingfreshIC/globalRU/IMEPIDticksha/focuswindow/kernelpeer/portal rechecks unchanged. Add pure helper+five semantic tests (header-only change allowed; missing/malformed/client/path changes refused), revise005pin only; no sourceRuntime/model/deliveryRoute/binary change. CurrentWGfullFF164P33F19B/216 (5Vgains1lostSpaceRuEn1), all9primary+RAWmanifest copied/hashverified, partialnotfulltable. Original432baselineV339P60F33B staysuntilChrome216. ReviewerNOTRUNthreadlimit/TD121OPEN.


2026-10-14T09:49:43.073719+00:00 — WG fullFirefox216 COMPLETE164PASS33FAIL19BLOCKED/712.986s; standard60PASS/panel6PASS/functional98P33F19B. V5gains1lostPASS(spaceRuEn1)/U3gains1loss, all10FFcursorPASS. Exact5Gone/CGempty/VT1/original9parents0/noheldkeys; all9primary+RAWmanifest locallyhashverified. Std420/420p95118.485ms/panel48/48p95118.855/functionalDS124/210p95137.233/Space36/50p9525.347/selection1/10/Tab0, missingexplicit/kernelreleaseNOTMEASURED. Oddprefix1/5stillfirsttargetFAIL, even2/6PASS; nextcauseUNKNOWN/no speculativefix/rollback/promotion.
Chrome original behavior neverstarted in two failedzero setups; bothclosedexact5Gone/CGempty/VT1. Measured Focus payloadclient+enginepathunchanged, ONLYwireheader serial/time changed. Protocolhelper5unitPASS/new005SHA dde6db54.../helperbd2bc86f...; allotherPIDticksha/window/IC/RU/kernelpeer/portalchecksunchanged. PostPythonAST20.705s/all4hashverified/all737Rustunchanged/no rebuild. Newownedfiniteaj855015/t16866706/session4022expires1791974636. Chrome ZEROreadyPASS now original100–108 LIVE actual86410/driver55556/WGfourprivacybrackets. Original normal20=19PASS1BLOCKED; privatequeued. No sourceedit/heavywhileGUI. Latest completeBOTHtable remainsV339P60F33B untilcurrentChrome216 complete. ReviewNOTRUNthreadlimit/TD121OPEN/no publish/laptopinstall/model fit.


2026-10-14T10:02:47.127755+00:00 — WG BOTH original216/browser COMPLETE432=343PASS56FAIL33BLOCKED (FF164/33/19, Chrome179/23/14). Chrome696.994s actual86410/driver55556closed0/exact5Gone/CGempty/VT1/9parents0/noheldkeys. Chrome ALL216statuses exactly V/U; FFV5gains1loss =>net4morePASS/fewerFAIL, NOT complete/promotion due56F/33B+lostFFspaceRuEn1+reviewNOTRUN. All20cursorPASS. BothRAWmanifests andALL18primaryJSON locallyhashverified WG-both-primary-retention-verified.json; FFproofSHAf8e190.../ChromeSHAba7c69c0235ae4a35a4edf61bb0e265130a2b1d972b21c13ab50941e31796a02. WGChromeRAW1791971933462849002 manifest1dc10ee... retained. StdChrome406/420p95110.127ms/panel48p95108.761/functionalDS158of210p95124.664/Space38of50p9525.409/selection10p9523.074/Tab0; FFspeedspriorentry. Missing explicit/kernelreleaseNOTMEASURED/no statisticalimprovementclaim. WGprivate3filesunchanged/publicpositive recent_actions changed; notfullaudit/modeltraining. Compactrepoevidence tech_debt/evidence/td121-WG-full-browser-native-2026-10-14.json. Nextfirst newfailedprefix-bindingpredicate +SpaceRuEn1firstauthorityloss unknown; no wordbranch/guardweakening/unchangedrandomretry/blindrollback. Latestcurrenttable343P56F33B; taskOPEN/no publish/laptopinstall/refit.


2026-10-14T10:07:50.009976+00:00 — WH failure-only diagnostic planned from completeWG343P56F33B432. Oddprefixfirsttarget failures unresolved, currentcappedfunctional traces don'testablishnewbindingpredicate. Trace birthcap/focus/lease/layout/revision/currentfullprefix andmode fields onlyafter originalmanual-entry orpost-publication refusal. No new positive-callback logging, authority/predicate/expiry/effectorder changes. Fresh scoped845/AST/privatebuildthenoriginal055fields1,2fixed30once+row-endtracecapture, nopassivewire/cadencechange/wordorfieldruntimeexceptions. Decision2026-10-14-marked-preedit-birth-binding-failure-diagnostic. FFSpaceRuEn1 firstauthorityloss remainsseparateUNKNOWN; no ranker/model/deadlinefix. AllGUIclosed/VT1/taskOPEN/reviewNOTRUN.


2026-10-14T10:28:06.548781+00:00 — WH diagnostic original055 fields1,2 complete20PASS8FAIL2BLOCKED/30 in65.101s; all41artifacthashes verified, receiptSHA2bf4a45c..., actual90438/driver30713closed0, exact5ticksGone/CGempty/originalparent0/noheldkeys/VT1. Metadata-only bytes; no full432replacement (WG343P56F33B remains). First field1prefix RPC refuses context_authority before owned manual branch, bridge token live, manualToggle/refresh false, UnknownStart. No new binding-refusal records; deeper cause UNKNOWN. Field2prefix firstownedmode/nextz/localBS pass, secondgesture sole birth-binding failure revision10→12; focus/lease/layout614/fullunchangedclientprefix/cursor/unselected/currentowner allvalid. Must reproduce actual duplicate SSI path before bounded inertbirthwitness refresh; retain stale-revision-without-real-receipt refusal and all priorguards. No dropping revisionguard/counterfeitSSI/client-specific code/deadline/model change. Diagnostic SpaceRuEn1 FAIL→PASS andprefix2 PASS→FAIL with identicalfunctional logic show timing sensitivity, not fixes. TD121OPEN/reviewNOTRUN/threadlimit/no score/no promotion.


2026-10-14T10:34:38.798112+00:00 — WI real repeated unselected prefix SSI causal RED59=58PASS1FAIL/25.088s sig627929b3... remote wi-marked-refresh-source-l2b76iqx; actual callback advances revision while same owned birth remains pinned. Earlier fixture private-field compile error is not causal RED and was corrected without exposing private fields. Minimal production observe_external_surrounding_text refreshes same birth armed_revision only if pre-ingress full marked-owned proof/currenttoken valid, previous actualsnapshot exists, new fullsnapshot exactly same, revision consecutive. No new authority/snapshot/payload/route; all old guards unchanged. Expanded positive8modegestures/probeBS/16actualreceipts and new14adverse classes now focused60 running. Field1 earlier UnknownStart context_authority remainsseparateUNKNOWN. LatestcompleteWG343P56F33B432; TD121OPEN/reviewNOTRUN/threadlimit/no nativeWIyet.


2026-10-14T10:41:00.717849+00:00 — WI fullaffected847PASS/worker118.484s/controller129.2s/sourcearchivea208be55.../all737Rustmatch, remote run-QaJV76/localrun-ow_hrxg8; source-only, nativeNOTTESTED. Before expensive candidate build, investigate separate WHprefix1 failure with source-only WJ causal actual closingSpace→Reset→prefixSSI→pairedrelease→ownedword ordering. Native KnownStart2002 becomesUnknownStart2016, fullownedword starts2025, RPCcontext_authority2208. Key preedit_chars means suggestion suffix, not compositionword; no partially-owned inference. Test-only optionalhelper keeps alloldbehaviordefaultfalse; no furtherproductionchangeyet. WJ61 focused running, causal validity notassumed. LatestcompleteWG343P56F33B unchanged; reviewNOTRUNthreadlimit/TD121OPEN.


2026-10-14T10:43:14.826506+00:00 — WJ source causal61=60PASS1FAIL/25.090s sig e13e46a7..., actual closingSpaceResetSSIrelease reproduced UnknownStart with wholeownedlegacyword/currenttoken/fullbirthsnapshot; failure is explicit marked-boundary KnownStart requirement. Minimal manual-only proof now uses exactbirth/fullprefix/revision/metadata/currentowner and permits unchangedUnknownStart; no promotion, no genericedit/Space/Tab/SafetyGate change. New sourcepositive8gestures+decoder/localBS/actualSSI asserts UnknownStart and genericmanual refusal remain; WI14adverses expanded tobothreal lineages (28variants), oldknown/unmarked controls retained. WJ61GREEN running. LatestcompleteWG343P56F33B432; source ordiagnosticnotnativeacceptance; independentreviewNOTRUNthreadlimit(no additionalspawnattempt), taskOPEN/no publication.


2026-10-14T10:58:38.956923+00:00 — WJ broad KnownStart removal FAILED full848 (844P4F) beforebuild; oldC06 append/manual-denial, staleSSI, externalepoch andowned-return epoch guards remained unchanged. Refined UnknownStart grantrequires retired handled input; focused65 (old4 failures included) passed. Additional bothlineage released-epoch adverse thencausalRED65=64P1F sig7333505b... exposed latent markedmanual missingepoch binding. Barebirth+chars guard failed three positives after actualpublish_tail_handoff increments epoch1 (signature53b57...); itwasnot promoted/retriedunchanged. Final bounded scalar manual_tail_epoch_offset inexistingbirthslot updatesONLYafter sameverifiedproducer exactone-step actualhandoff (androllbackhandoff); Space/deletion do notreadit; existing localBSrebasesoldstart andzerosmanualoffset. Focused65 passed sig052dfc..., finalheld press/release assertions+failure-onlyepoch/retired metadata passed65 sigac996d..., no new positivecallbacklogs. Nowextendexisting outputfailure proof toallthreeactualmodes (oldunmarked,markedKnown,markedUnknown), including propertyfail rollback+nextsuccess; finalfocused66 running. No newowner/SSI/knownstart/timer/model/deliveryroute, nativeWI/WJNOTTESTED, fullWG343P56F33B unchanged, reviewNOTRUNthreadlimit/TD121OPEN.


2026-10-14T11:02:05.493161+00:00 — WJ FINALfreshscoped848/848PASS: IME797+sixcontracts51, worker116.147s/controller124.700s, localrun-ab157r6z/RESULT.json remote run-w03rUs, archiveb46f7c455b4aa50f6dae7cd72df68e8f0b91feccb3b43c5d4a3c22355f089d45/all737Rusthashesmatch. Finalfocused66PASS26.469s/eae59bd0..., old4fullfailures preserved andpass; heldmutableinput/releasedepochfault/currentowner/15outputfailure variants andmodefailure rollback+nextsuccess proved. Private immutablebuild+AST requested; no GUI until actualbuild0/4ASThashesfetched/oldWHscopeempty. Stockroutes/knownstart/snapshot authority unchanged. Sourceproof isnot nativeacceptance; fullWG343P56F33B table remainsuntilneworiginalboth432. TD121OPEN/reviewNOTRUNagentthreadlimit/noscore; no laptopruntime/publication/refit.


2026-10-14T11:04:11.461242+00:00 — USER_STEERING: user requests finish build now and explanation, stops further improvement/native-test phase. Complete alreadyrunning immutableWJ build48504 from final848PASS source; produce reviewable paired artifacts and manifest. No new functional tests, browser input, runtimeinstall/restarts, commit/push/tag/release inferred from this build instruction. LatestcompleteWG432343P56F33B remains previousbytes; WJchangedbyte nativeNOT_TESTED/reviewNOTRUN preserved, TD121OPEN. Source3causalmechanisms fixed underoriginalguards; remaining native failures mixed/firstcausepartlyUNKNOWN, no browserceilingsclaim.


2026-10-14T11:14:04.842486+00:00 — USER_STEERING_ADD_NATIVE_APPS: exact completedWJ build84f851/084169 requested in Telegram, WezTerm and other GTK/Qt windows, with native IME appearance and speed. This revokes only earlier no-further-window-run scope; productionsource staysfrozen848PASS. No remote Telegram orWezTerm installed/authenticated; hostGtk3/gedit/textEditor/GNOMETerm exist, privateguest lacksQt/editors. Provision officialapp packages onremote withinowned profiles, reuse existingfiniteGNOME/IBus/keyboardfixture, no RDP/laptopruntime/IMEroutechanges. Telegramcomposerrequiresuserauth; asyncquestionpending, no message send/Enter/clearinguserdrafts. Newappresults mustseparate currentbytes frompriorWG full343P56F33B browsermatrix; no universalacceptance/platformceiling claims.


2026-10-14T11:42:47.104472+00:00 — WJ otherclient native scope LIVE54582/driver50662, zero attachment PASS exactIME84f851/daemon084169/stockGNOME50/IBus. Newfiniteak1228560/t17536201/session4242VT8. Guardedsameprivatecontext, source/scriptsfrozen6hashes WJ-native-app-protocol.json, 88scenarios290latencies planned; realGtk2/Qt3fields/defaultWezTermPTY/image+TelegramloggedoutUI. User permits actualTelegramdrafts, sendsforbidden; accountstillmissing, no credential/sessioncopy ormessageinputperformed. Full browserWG343P56F33B separate; testsQtframeworknotTelegramcomposer. Runtime/transports/model/userlaptop unchanged; no newcodefixes.


2026-10-14T11:53:02.319349+00:00 — WJ native-app setup1 BLOCKED before device open/keys: host stock IBus discoveryNone; private guest/host machine IDs differ. Archived setup +13hashes /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-setup1-1791978664353212704/ARCHIVE.json; exact5 original ticks gone/CGempty/VT8→1. No appcase verdict (88NOT_TESTED). Test-only decision2026-10-14-native-app-stock-ibus-shared-machine-identity: app-only bwrap ro-bind host machine-id, stock discovery/owner guards retained; GTK observer returnsFalse; early actor errors produce bounded receipts; missing native caret BLOCKED. ExactbuiltIME84f851/daemon084169 and source848 stayfrozen; no global IBus/laptop/production routes/model changes. Next setup must prove ordinary host discovery equals existing private GNOME-owned bus before first key. Telegramdrafts authorized/sendforbidden, no authenticated remote composer; fixtureQt acceptance separate. Latest complete WG343P56F33B432 unchanged.


2026-10-14T11:56:23.548210+00:00 — WJ native-app setup2 confirms stock host discovery now CONNECTED toexactowned private IBus. Nexttestguard failedbeforekeys: default vendor path /usr/bin points hostUbuntu22, while ownedGNOME50IBus uses officialguestUbuntu26. Exactownedsha24338c equalsrootfs-v2privatevendor, differshostcb8cca; no corefailure. Setup2 archive /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-setup2-1791978934553235625/ARCHIVE.json; actual15548CLOSED0/driver64007CLOSED1/5GoneCGemptyVT1/88NOTTESTED. Extendtesthelper with explicitprivatevendorfilepath forhostactor only, retainingallotherguards/browserdefault; preflight fullhostguard before firstkey. Source848/buildbytesunchanged;WGmatrix unchanged.


2026-10-14T12:01:16.731291+00:00 — WJ native-app setup3 fullordinaryIBus/owner/package preflight PASS. Actor reached realGTK defaultwindow but aborted BEFOREfirstkey because host Atspi has clear_cache(), not clear_cache_single(); InputDevice needsEV_SYNwrite, notsyn(). MeasuredAPIinventory verifies replacement methods, old nonexistent methodsfalse; script corrected, no runtime source change. Setup3archive /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-setup3-1791979158775405222/ARCHIVE.json; actual70082CLOSED0/driver66485CLOSED1/5GoneCGemptyVT1; keys0/rows0/88NOTTESTED. Terminalwholephysicalkey/windowledger enabled andperappledger retained; frozennewtestprotocol8hashesrevision4. source848/build84f851/084169/WG343P56F33B unchanged.


2026-10-14T12:11:30.937575+00:00 — WJ firstnativepartial4:4PASS0FAIL1BLOCKED83NOT_TESTED/88planned, keys380/noheldkeys. RealGTKTextView short8,long8,mixed8,english8 all8gestures+nextletter/backspace PASS; prefix8 BLOCKEDactualnativepreeditcaret unavailable. Archive remote WJ-native-app-partial4-1791979559627252021/ARCHIVE.json. Native screenshot hostCLI timedout8s beforeburst gestures, actoraborted; actual61978CLOSED0/driver66371CLOSED1/5goneCGemptyVT1. Preserve5finalized rows/noretry; remainder83 continueafter boundedtestcollectorrepair. ReadonlyprivateGNOME capturemethodusing officialShell.Screenshot(stream), before/afterFG/pixelSHA; exactremoval restoresunchangedalloriginalinputmethods; noIMEroute/source/runtimeauthority/laptopchange. Source848/build84f851/084169/fullWG343P56F33B remainseparate; TelegramcomposerBLOCKEDnoauth.


2026-10-14T12:25:46.396906+00:00 — WJ nativepartial5 completedbothGTK32:15PASS13FAIL4BLOCKED56NOT_TESTED/88; exactsamecorebytes,632newkeys plusprior380. ActualcompositorPNGs nowcaptured/noFocuschange,4originalinputmethods byte-subtraction unchanged. DefaultQtstartup writesnewIBusdiscovery1334619/addressAp3BE075 replacingbound1331237/vGKsEUpY; strictguardstopsBEFOREQtkeys, firstparentcauseUNKNOWNafterteardown. actual80654CLOSED75(descendantcleanup)/driver90161CLOSED1; lateownedL11descendantgoneBEFOREroot signal0, exact5Gone/CGempty/VT8→1. Archive /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-partial5-1791980456252180239/ARCHIVE.json. App-onlysession prewarm/focusdefaultQt0keys beforeoriginal5s/finalGNOMEownedbusfreeze, reuseexactQt process; noafter-inputbusrebind/routeflag/productionchange. Retainall32GTKrows/noretry, continue56. Source848/buildfrozen/fullWG343P56F33B unchanged.


2026-10-14T12:34:57.278877+00:00 — WJ setup6 Qtzero-keyprewarm/focus andfinalGNOMEchildIBus binding PASS, but exactFirefoxbyteguard refusedactualdc8d81e againstoriginalb30896 BEFOREappactor; keys0. Archive /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-setup6-1791981057620922261/ARCHIVE.json; actual10085CLOSED0/driver51423CLOSED1/5goneCGemptyVT1. Restoreoriginalcachedofficialtar0d92bf exactfirefox-binb30896 (guarded18641CLOSED0), preservechangedtree/profile, privateDisableAppUpdate policy/newemptytestprofile (no allow-downgrade/guardweakening/IMEroutechange). Finiteak retired/newownedal1393969/t17871395/session4321VT8; native7 willretain32GTK15P13F4B andrun56remaining. Source848/buildpair unchanged/fullWG343P56F33B separate.


2026-10-14T12:40:37.899485+00:00 — WJ setup7 ordinaryQtprewarm/busbind/originalFirefoxbyteguard PASS. Actornewkeys0: Qt widget grab_focus acknowledgment doesnotensuretoplevelactive; exactFGguardstops. actual41643CLOSED0/driver73536CLOSED1/5goneCGemptyVT1,56remainingNOTTESTED. Newprivatecompositorsetupmethod activatesonlyoneexistingwindowofpinnedprocessinsameownedCG; actoralso pinsPID/tick/CG, waitsactualFG+fieldfocus, no SSI/inputauthority/IMEroutechange. Capturemethodremainsreadonly; focusactivationdeclarednativeUIsetup, originalinputmethodsbodiesunchanged. Retainall32GTK including13FAIL; source848/buildpair/fullWG343P56F33B unchanged.


2026-10-14T13:13:40.965631+00:00 — WJ NATIVE88 COMPLETE scoped32PASS49FAIL7BLOCKED0NOT_TESTED. BasicWezTerm inlinepreedit/candidate-at-caret andSpacecommit image pair PASS (PTYemptybefore; preciseприветSpaceafter); focus-renderotherpositions outside88NOTTESTED. Perapp GTKTextView12P2F2B,Entry3P11F2B,Qt5Line/plain/rich each4P11F1B,Wez5P3F. Speed44/290 measured,246missing/13early-marker samples,median75.906/p9586.828/max91.946ms; notkernelrelease/paintproof. Telegramnoauth composerBLOCKED; firstlaunchthreadlimit512 refusal/noceilingbypass, send0, imageactuallyWez/notTelegramproof. Finalactual5286CLOSED0/driver33110CLOSED0/3setupparents0/noheldkeys/5GoneCGemptyVT1. Immutablearchive /home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/WJ-native-app-acceptance-1791983329525303054/ARCHIVE.json35files, rawSHAec139383..., rootvisualassessmentseparate; allprior32GTKresults carriedbynativehash/noretry. Newnativefirstmeasurement/regressionbaselineWGUNKNOWN/runtimefirstrefusalUNKNOWN; no newsource/model/IMEroute/laptopchange. Owningreport docs/development/wj-native-apps-2026-10-14.md. FullWJbrowsersNOTTESTED; oldWG343P56F33B remains. TD121OPEN/reviewNOTRUN/nopublication.


2026-10-14T13:31:13.911550+00:00 — WJcore artifact packaged (guarded14642CLOSED0) andfetched/localall11payloadhashes verified: lay-1.0.82-WJ-core-candidate-20261014.tar.gz8150727B SHAe31fbb4fbc8462d8b41b5fb9b2fa06426f158535f82bd74560d88b65cc1937de. Telegramsolo4CPUaffinity underunchanged512task/20CPU ceiling failsbeforebind/keys: TDWebViewsocket pathname>108 underlongprivateXDG_RUNTIME_DIR. Failedsetup31787CLOSED1/driver82220CLOSED1/ownedCGemptyVT1/0keys/sends; archive remoteWJ-telegram-failed-launch-1791984600374689538/CLOSED.json. AddonlyhostTelegramshort/runtimealias /run/user/1000/lay-tg-6onP5c tosameexistingdirectory (sameinode/device), no endpoint/IMEroutechange; source/binaries/native88/fullWG unchanged. Newownedfiniteam seat replacesretiredal. Actor preparesloginUI only; auth remains userboundary, no composerinputbeforelogin.


2026-10-14T13:45:54.489206+00:00 — Telegramactual7.3.1 loginUI nowvisuallyconfirmed inownedprivateGNOME scope actual96785LIVE, TG1584358/0keyssends0. Separateauth-onlysetup hasnoIME/nativebehaviorverdict; original005browserattachment archived (requiredrestorebeforefunctionalinput). Reducednativeappconcurrency/TelegramCPUaffinity4 withinunchanged512task/20CPUceiling; shortexistingruntimealias sameinode/dev fixes108-byteTDWebView pathnamefatal. FirstdirectAtSpiStartMessaging returnsack butscreenstillwelcome; actuallogin remainsuseraction/authboundary. Authquestionpending; elapsedtime notauth/permission. Source848/corepair/native8832P49F7B/fulloldWG343P56F33B unchanged. Pairedcore8.15MB archiveSHAe31fbb4f...all11payloadhashesverified; no installer/publication/localruntimechange.

## Local Firefox1.0.83 iframe diagnostic — 2026-10-14T15:24:54.088336+00:00

User reports Double Shift failure and explicitly requests checking here on the local machine; identifies actual field10, “Редактор внутри iframe”. This authorizes the local diagnostic exception to the prior remote-only test scope. Installed CLI/IME/daemon bytes and user profile are preserved. Actual Firefox157.0 snap8995, PID767837; own standard test window4063878607, all native input bound to that title/window/PID/starttick, actual field focus and existing daemon-attached AT keyboard. Browser/account profiles unchanged; no native text input into WhatsApp or other user sites. No runtime install/restart, delivery-route change, model fit or learning cleanup.

Exact field10 test with simplytyped `просто`: active roundtrip PASS (both surfaces and next-character decoder/Backspace), post-Space5-gesture burst FAIL. First conversion becomes `ghjcnj ` with native caret7 in108.444ms, then gestures2–5 leave it unchanged. All4 reach a live bridge but manual RPC returns `context_authority`; first refusal at authority.rs706, word_known=false, managed_word_mode=false, snapshot present/unselected, witness absent, manual toggle/refresh both false. Between first delegation and second refusal the newUS owner109 sees Reset serials3246/3256/3260/3276/3279; final3279 has refused_timeout. Second marker313 settles in under1ms, so the observed failure is edit admission after successful dispatch, not a missing gesture. The exact first loss of replay/reset authority still requires a causal source test; timeout alone is not asserted as cause. Do not weaken the guard or use a literal word/frame bypass.

Scoped transformation timing3/7 samples,4 missing; median103.207ms, p95/max108.444ms; evdev write-return→AT-SPI observation, not human-release or paint. Input2plan verdicts1PASS1FAIL; no conversion failure excluded from timing denominator. First observed refusal, raw sequence and all earlier setup scopes retained at `/home/ubu/.cache/lay/development/firefox83-local-sequence-kwjodjvq`; root assessment `/home/ubu/.cache/lay/development/firefox83-local-sequence-kwjodjvq/ASSESSMENT.json`, raw SHA1c6e2634a55e57b0aaa831d0666d33805b3cf8a582142f1a5b0bf5a17b6e98ff. Field1/7 local active roundtrips and field1/7 five-target controls pass in separate scopes; they do not certify iframe10. Remaining8-field actor sent0keys because Firefox was behind Kitty while user replied; classify16plans BLOCKED_SETUP, not product failures. Earlier observer artifacts are explicitly retained rather than silently promoted.

Latest complete WG browser counts remain Firefox164P33F19B/216, Chrome179P23F14B/216, total343P56F33B/432. FullWJ/1.0.83 browser acceptance NOT_TESTED; TD121 OPEN and independent WJ review NOT_RUN retained. One local reproduction finished; no product source edits or rollback.


2026-10-14T16:32:23.959123+00:00 — Local iframe10 follow-up hypothesis: complete native replay delivers target to actual editor, while prior/partial same-client SSI remains unconfirmed (`observed_replay_prior_surface`); next bridge marker is live, manual/refresh admission false. Owner remains existing ContextAdmissionReducer/WindowInteraction. Proposed9/10 reuse same-gesture exact client refresh for only a current fully completed paired replay; zero text effect until actual exact final receipt. Local-buffer promotion2/10 and deadline widening3/10 rejected. Test-only late_native_replay_refresh.rs added under existing residual harness: replay completion, actual Reset and old SSI, next real ManualToggleV3 must request fresh exact receipt without Delete/Commit; exact final SSI then same gesture delegates. Prefix/ASCII-NBSP variants. Baseline1.0.83 coreb742b64/bc89b4, local RESULTkwjodjvq1P1F, full oldWG343P56F33B. No production change yet.


2026-10-14T16:48:35.800357+00:00 — CausalRED exactRPC0vs4 confirmed in iframe-refresh-red-7e7n5ns2 after preserving earlier797PASS and correcting fixtureKnownStart-vsReset provenance check. Manual-only current completed-paired-native refresh implemented via existing RequireSurroundingText/pending_manual_toggle/700ms; final exactSSI required, no sourceKnownStart/candidate/verifier/route/model change. Decision2026-10-14-completed-replay-same-gesture-refresh.json. Telegram user grants any available field/noauth needed; currentSnapATSPItree onlyapplication/nochildren, do not cloneprofile or waitlogin. Installed83 untouched; source/native/review pending.


2026-10-14T17:12:42.739789+00:00 — Completed-replay refresh: causalRED0vs4 retained; minimal four-file manual-only wait predicate, same marked client and final receipt. Focused2GREEN plus full799IMEPASS, six contracts/ASTpending; installed nativeNOT_TESTED. NoReset unmatched projection is an adverse control, not an expanded admission claim. Context-free reviewer spawn rejected threadlimit/NOT_RUN/no score. Telegram existing profile activated normally, any empty nonsensitive field allowed without auth/sends. TD121OPEN/latestcompleteWG343P56F33B/432.


2026-10-14T17:36:14.668777+00:00 — Installed330eda0c... causaliframe10 active2targets+postSpace5 nowPASS7/7 (median115.234/p95max222.170ms), oldkwjodjvq fail retained; source850/850+ASTPASS. Telegram search2endpoint/composer1endpoint visually observed, user explicitly acceptsTelegram; NO MORE Telegram tests. Scope/proof report completed-native-replay-refresh-2026-10-14.md. ReviewerNOT_RUNthreadlimit; full new-byte matrixNOT_TESTED/latestWG343P56F33B; TD121OPEN/no push/tag/release.


2026-10-14T23:03:55.418448+00:00 — Performance authorized: diagnostic two-file daemon timing only, actual first expensive stage stillUNKNOWN. Same fixed actor/native baseline next; old seven mixed samples/observer gaps retained. No accepted local/TG retest or runtime change.


Performance follow-up2026-10-15: independent fresh-context read-only review completed via separate ephemeral Codex after built-in thread quota rejection:9/10, no blocking source defect; receipt `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/PERF-pacing-review/REVIEW-1.md`. Applied its two nonblocking test-only suggestions (explicit2ms×n then16/4ms schedules; prohibit an extra ordinary delete). Runtime production sections unchanged; follow-up source gate pending. Clean PLAIN Firefox original first8 jobs186 rows complete; final30 interrupted at field9 pre-input SHOWING guard, six priorPASS/remainingNOT_TESTED retained in `firefox-functional-c3xe2k7g/RESULT.json`. Added only pre-input750ms visibility wait; no key/target/clock/deadline or guard relaxation, new SHA67f5012c... explicitly pinned. Failed zero-key pin mismatch0behavior input retained. Finish original final30 in fresh exact-owned scope; do not erase interrupted evidence or substitute it for final complete acceptance. Candidate/native speed stillPENDING; accepted local bytes untouched.


Performance attempt1 closed2026-10-15: clean PLAIN Firefox216=170PASS/27FAIL/19BLOCKED. Standard420/420 measured, median106.640ms/p95119.943ms. All216 IDs preserved in `/home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/PERF-PLAIN-firefox/RESULT.json`. Four-ms daemoncc65fbe7... rejected after normal20=19PASS/1FAIL: field6/space/burst lost a baselinePASS. Same-window clean baseline140 samples median106.081ms/p95117.449ms; shortened candidate137/140 observed samples around89ms, three missing. Speed does not permit promotion. First failed transition is third burst bridge_context_authority refusal (missing witness), before that gesture deletion; causal dependence on4ms NOT_ESTABLISHED. Do not weaken admission or retry unchanged untilPASS. Raw primary `firefox-standard-normal-k9zlr898/RESULT.json`, SHA7963d6c9732369749f1c3e1afe8849c1f4d7800736706e2b287c586b81587449, rejection `/home/e/projects/lay-development-runner/firefox-legacy-native-20261012.6onP5c/PERF-FAST4-REJECTED/RESULT.json`. Incomplete private job stopped; all pinned GUI gone/scopeempty/VT1. No current full candidate matrix, ChromeNOT_TESTED. Next single bounded replan8ms (predicted8ms saving); no other production change. Fresh327 source check running. Accepted local runtime remains unchanged; no model training or route edits.


Eight-ms Firefox A/B complete: all216 stableID verdicts identical (170PASS/27FAIL/19BLOCKED), no lostPASS or changedverdict. Same-source actors/60standard+6panel+150functional, closure5pinnedgone/CGempty/VT1/noheldkeys. Standard420/420each: median106.640→93.547ms,p95119.943→115.286ms, pairedmedian improvement11.133ms(n420). Panel48/48each:102.928→92.392ms; functionalDoubleShift134/210each:104.109→93.041ms,p95140.378→131.893ms,76missingretained. Space37/50each:17.538→18.004ms, pairedchange-0.243ms; no speedupclaim forSpace. Tab0/10 and selectionbaseline0/10/candidate1/10 remain insufficient for speedclaims, neitherconvertedtozero. Compare receipt /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/PERF-FAST-firefox-vs-PLAIN.json,SHAe0ea886f21657229fd92c4840a13ef74a22e2c89acb8378111f917282161c8b3. Raw9primaries/logs/bodies retainedlocallyBDIR/PERF-FAST-firefox and remotelyRUN/PERF-FAST/firefox. Nativeclock evdev write-return→exactAT-SPI, notkernel/paint. PLAINChrome nowrunning; both-browsercomplete current-source verdict stillPENDING, latestcompleteWGmatrixretained. Acceptedlocalruntimeunchanged.


Clean PLAIN BOTH baseline complete: Firefox170PASS/27FAIL/19BLOCKED +Chrome179PASS/23FAIL/14BLOCKED =349PASS/50FAIL/33BLOCKED of432,0NOT_TESTED. Exact acceptedBC89daemon/330IME in both, same private frozen data/usage and fixed216/browser; compare with futureFASTboth, never mix phases. Local primariesBDIR/PERF-PLAIN-firefox/RESULT.json and PERF-PLAIN-chrome/RESULT.json; remoteRUN/PERF-PLAIN/{browser}/RESULT.json. Chrome standard406/420measured,14missing retained:median92.055ms,p95111.443ms. ChromeprivacyPASS_VISITED_LAY_SINK_ROOTS normalpositivecontrolrecent_actions.jsonlchanged/privateunchanged (localBDIR/PERFPLAIN-chrome-private-sink-proof.json); scopevisitedLaywriterroots only. Closureall5goneCGemptyVT1/noheldverified. Latestcompleteboth table now this349/50/33baseline, replaceshistoricalWG343/56/33 forstatus. New8msChrome running; final8msboth gatePENDING. Runtimeauthority/installedbytes unchanged.


Eight-ms attempt REJECTED after fullBOTH: Firefox170P27F19B,Chrome178P24F14B,total348P51F33B/432,0NOT_TESTED; acceptedcleanbaseline349P50F33B. Chrome lost exactlyfunctional/normal/space_ru_en/field8: expectedlaySPACE, actualдфнlaySPACE. FirstobservedfailureSpace target, not a DoubleShift action; exactcausaldependenceon8msUNKNOWN, no waiver. Chrome406/420standardmedian92.055→86.585,p95111.443→102.286,paired6.147ms; privacybothPASS. Gains do not justifylostPASS. ComparisonlocalBDIR/PERF-FAST-chrome-vs-PLAIN.json, raw9primaries/logs/bodiesBDIR/PERF-FAST-chrome andremoteRUN/PERF-FAST/chrome. Closureall5gone/CGempty/VT1/noheld. PreparedinstallergatesrejectlostPASSand wasNOTRUN; acceptedlocalBC89daemon/330IME unchanged. RevertONLYown3-filepacingincrement toexactaccepted83copies, retainallfailedsource/build/native/reviewproofs. Do not silentlyreintroduce4or8ms or retryuntilPASS. Next bounded alternative: measuredread-onlyIBus engine query cost5.362msCLI vs0.386msnative; inspectexistingconnectionfirst, no input-route/owner/cache changes withoutdecision.


ObservedIbusEngine source1133/1133PASS,0fail,272.7s; local/home/ubu/.cache/lay/development/run-trdx7u5g/RESULT.json,remote/home/e/projects/lay-development-runner/run-d9azvU,archiveab3839443c57f28ae5f69da22a9cd31f6a83a25cfcf2e047ece79d2c8f63bf03. Selectedbothprivatebinaryowners+sixsharedcontracts, notlibrary/releaseacceptance. Tennewtyped-wire/realRPC/fallback/mismatch/timeout/latereply regressions; actualbackendfresh whileSharedprojectionpoisoned, nogetterstateaccess. Newconsumeronlyverify_engine_once. Query150ms usingexistingstdpoll/async_ioTimer, existingdaemon250ms; legacyerrorfallback remainsoldunboundedCLI. Generalread/ensure andphysical16ms/2msunchanged. Firstcompilefailureretained(run-tqfufdi9); twoAPI/dependencyassumptionscorrectedwithoutnewdependency. NoGetGlobalEngine subscriptions in existingnarrowadmissionstreams(adapter.rs:199-245), no exemptionadded. Newbinarybuild/review/nativePENDING, no localinstall, rejected4/8msstillrejected.


Observed-engine finalsource1134/1134PASS,0fail,271.9s; local/home/ubu/.cache/lay/development/run-3recp7ey/RESULT.json,remote/home/e/projects/lay-development-runner/run-dWWz50,archiveaf0d9b36e84e9612b54708a485c2df608fb0a82afeedd7a6135fd20ccea67d4f. Finalcontext-freecodereview2=9/10,noblockingfindings,receiptBDIR/PERF-readback-review/CODE-REVIEW-2-RESULT.md. Review1=7/10rejectedunsafe150mswhole-callcancellation+uncheckedDict. Corrected: no backend cancellation, one pending observation viaRAII atomic resourceflag; existingdaemon250msONLYreplywaitafterfullysentsessionframe, serverhandlerdetached. BackendcompletionandlegacyCLI remainunbounded,no150ms/overall250mspromise. TypedattachmentsEXACTa{sv}. FivefocusedtestsPASS includingactualone-bytepartialwrite/backpressurepastcaller250, continuedframeandfreshfollowingquery,latebackend350replynotcached,busybudget1,poisonedSharedandtypedwire. Nonblockinggapbackenddisconnectnotdistincttest(clientdisconnect/errorcleanupcovered)retained;notnativewaiver. GeneralCLIread/ensure,allinput/outputpaces16ms+2ms,modelsanddeliveryrouteunchanged. Newdefaultbinarypair/zero-keyactualRPCparity/native432+privacy stillPENDING. Nothinginstalled.


Safeobserved-engine defaultpairbuilt183.905s aftercanonicalAST/architecturePASS. IMEf633f6aac492817031b025c02c8746a27eac6541f345ea60873415a4b52fedc3; daemonba6d9d77163a13284c3540481806c8b710570160bb8e571164309014a318a19e; immutableRUN/PERF-read-build/BUILD.json,frozenfinalrun-dWWz50/source+explicitmetadataoverlays. Threephysical-outputsourcehashesexactaccepted16ms/2ms;no codechangedafter1134/review9. Fourgraphartifactsfetchedverified. READFirefoxzeroattachmentPASS,newpairloadedwithpinnedUID/CG/PIDtick/peer/windowIC. ActualObservedIbusEngine30pairsallmatchCLI,zero keys:RPCmedian0.541ms(first1.542),CLI5.398ms,p950RPC1.199/CLI6.130. APIprobeR/PERFREAD-firefox-engine-readback.json,notnativeinputspeed. Original9READFF216running;no install/localruntimeauthoritychange.


READFirefox attempt1 incomplete duepreinputvisibility: originalnormal20PASS,private18PASS+field9setupBLOCKED+field10NOT_TESTED,remaining176unqueued(aggregate38P1B177NT/216). No field9behaviorinput/runtimefailureobserved. RetainedRUN/PERF-READ-visibility-blocked-1 includingalloldactors/pins/rawreceipts. Strengthenedonlynativefocus_editor precondition: ownedforeground+scroll_toANYWHEREifhidden+originalfocus+750msSHOWINGwait. Guardunchanged; scopevalidationexactnonfocuscodeparityPASS,0keys; newexplicitactorhashes standard4678321d/functional33091ab0/panel850f2b1a. No source/binarychanges: samef633IME/ba6daemon,source1134/review9valid. WholefreshREADFF216restartedtoavoidmixingdifferentharnessmetadata, unitread-visible, matrix43682/GUI33921; oldpartialneverpromotedorreplaced. Decision2026-10-15-browser-fixture-native-viewport-preparation.json,publicprotocolupdated.


READ Firefox attempt2 NOT_PROMOTABLE / INCOMPLETE, retained RUN/PERF-READ-firefox-incomplete-2 (all9 primaries, jobs, actor versions, candidate metadata, logs; local BDIR mirror). Counts156PASS23FAIL15BLOCKED22NOT_TESTED/216. Fullstandard60cells andpanel6PASS, standard420/420:median98.687ms,p95111.197ms vsPLAIN106.640/119.943. Preliminarygain only, notbothbrowser acceptance. LostoldPASS functional/normal/prefix/field1: firstRU→US16.552ms, reverse textcorrectonfailure snapshotbutmode evidence absent inoldactor; daemonlog says focusedIMEhandledbothgestures, nofallback. CauseUNKNOWN; donotwaiveorinstall. Lastjobfield9/space_ru_en BLOCKEDbeforebehavioralinput: hiddenafterfocus/setup, remaining22NOT_TESTED. Boundprocessesgone/CGempty/VT1. Newboundeddiagnostic: oneprefixroundtrip with existingmodeRPCsamples;15preinputiframefocus/layoutsetups with nativeobjectidentity/states/rect, zero behaviorletters. No production sourcechanges/rebuild/review or localinstallation; source1134/review9 unchanged.


Matched native initial-stack protocol prepared, decision2026-10-15-matched-native-initial-stack-readiness.json. Exact frozen Rust parity accepted83run-Qq20tO vsgetterrun-dWWz50 verified: exactly6 intended source files differ, no physical-output changes. Old prefix loss remains unresolved/causalityUNKNOWN. Bounded diagnostic15preinputsetups/300SHOWING samples+freshobjects didnotreproduce; parent finalizationNameError __file__ meansnotcompletedPASS. Newharness strengthens preinputreadiness100ms focus/SHOWING + independent source/mode/CLI agreement withoutactivation; records existing targetmode read, no newtimedRPC. Fixed single matched PLAINV+READV216/browser, no unchanged retries; allhistorical losses retained andmustbeexplained beforeinstall. Productsource1134/review9unchanged.


PLAINVFirefox full216 complete170PASS27FAIL19BLOCKED,0NOT_TESTED; unchanged acceptedBC89daemon/330IME, newstrictsetupharness. Original9elapsed776.247s. Iframe last30complete20P5F5B; prefixfield1PASS with observedRU. AllboundgoneCGemptyVT1. Primary RUN/PERF-PLAINV/firefox/RESULT.json. PLAINVChrome nowrunning; do not mix this newFFrow with olderChrome phase. Fourfixedphase sequence continues with no core/source/review changes.


PLAINV BOTH full control complete: Firefox170P27F19B +Chrome179P23F14B =349P50F33B/432,0NOT_TESTED. RUN/PERF-PLAINV/{firefox,chrome}/RESULT.json; identical strictsetupactorhashes/frozendata; original9elapsed776.247/774.219s. ChromeprivacyPASS_VISITED_LAY_SINK_ROOTS, normalrecent_actions.jsonlchanged/privateunchanged3files. BoundgoneCGemptyVT1/noheldeach. This is latest COMPLETE BOTH status, replacing rejectedFAST8 table. READVFirefox newf633IME/ba6daemon nowstrictzeroPASS;30actualgetter/CLI namesmatch, RPCmedian0.649738/p950.757272ms vsCLI5.469076/5.757048, firstRPC1.274141ms. Not native latency/acceptance. Newfull216FFthenChrome remainsrunning. No source/core/review/install change.


READVChrome firstfunctional30:19PASS8FAIL3BLOCKED versusPLAINV19PASS7FAIL4BLOCKED. Exactchangefunctional/normal/undo/field2: baselineBLOCKED/setup exactfunctional seed(rawпревеликое,caret6);candidate obtainedexactпревет seed, thenSpace targetFAIL(rawпреветSPACE,caret7). No baselinePASS lost inthisgroup. This isadditionalobservedcoverage of previouslyBLOCKED behavior, notproof of regression orrepair. KeepB→F explicit; no correction/model/routechanges, and no retry ofthiscase. FullChrome216stillrunning; release84metadata onlyPREPARED/notbumped, no installation. VERSIONING.md requires synchronizednewreleaseversion; ifremainingproofgatespass, prepare84coreCLI/daemon/IME+extensionmetadata asbyte-identicalRust-source/dependencylogic descendant oftested83. Reusefunctionalproofpermetadata-onlyexception; build3corebinsremoteunderexistingguards, no broadbump-script/modelrefresh.


READV BOTH full native complete349PASS51FAIL32BLOCKED/432,0NOT_TESTED. All349historical/matchedPASS retained; Chromeundo/field2 BLOCKEDsetup→FAILSpace explicitlyrecorded. Firefox420/420107.254→98.507median118.259→111.112p95,paired8.235;Chrome406/420(14missing)92.161→83.306median112.631→100.073p95,paired9.801ms. BothprivacyPASS. Lastguardexit75cleanupretained; onlyownedprivateL1.1PID3971292/tick23111169 closedbyverifiedpidfdSIGTERM,CGempty/5boundgone/VT1/seatclosed,0repeatedinputs. Full9COMPLETEreceiptscollected unchanged afterrecovery. Decision2026-10-15-observed-readback-release84-metadata-only.json. Sourceversion84metadataONLY manuallysynchronized perVERSIONING; installed83unchanged(SOURCE_BUMPED_RUNTIME_STALE), full3corebins84buildpending. AllRust/input/dependencies/extensionlogic parity required; no newfunctionaltests forversion-only change. No models/globalIBus/sourceIDs/deliveryroutes changed.


TD-141 COMPLETE / installed1.0.84. Build RUN/release84-build/BUILD.json:232.239s, all739Rustfiles/dependencies/extensioncode exactlyequal tested83 except version surfaces, canonicalarchitecturePASS. CLI60de3f20…, daemon6d0237e6…, IME7e338ae2…. Local transaction /home/ubu/.cache/lay/development/remote-firefox-setup-j2he3qf6/install83-20261015T033053Z/INSTALL.json: CLI/tray84 and/procSHAverified,24protectedfiles, globalIBus/L11/L3processidentities+config/source/mode unchanged,0functionalkeys. NativeREADV432 logicproof349P51F32B/0NT,0lost349previousPASS, Chromeundo/searchB→F retained; metadata-only84 proofcarryexplicit, no localfunctional84claim. Freshsource/harnessreviewsfinal9/10(twoeach),1134sourcePASSunchanged. TD121legacyfunctionalworkremainsOPEN. No models/deliveryroutes/runtimeauthority change; endpointremainsfreshread-only onexistingconnections.


## TD-147 opt-in shortcuts — before production edit

2026-10-16T08:25:11.537592+00:00; baseline05e1e448 source88, installed87 unchanged. Hypothesis: new opt-in Backspace must reach the existing exact undo owner before next-key invalidation; double-Space needs ordinary boundary accounting and exact suffix count before the existing gesture dispatch. First failures and accepted plan8/10 are recorded in tech_debt/147-explicit-undo-and-double-space.md and decision2026-10-16-opt-in-existing-owner-shortcuts.json. No early KnownStart veto, parallel legacy detector, transport bypass, models or training changes. Start with real executable RED; source, native, timing and installed evidence remain separate. Historical complete matrix349P51F32B/432; new bytes NOT_TESTED.

## TD-150 — completed native replay Reset capture, focused verdict

2026-10-16; baseline e6f3227c, built88/installed87. The single same-byte full
Firefox confirmation completed216 at169P28F19B but lost fullscreen/space/field8;
its per-cell trace records late matched Reset without a predecessor and a live
bridge context_authority refusal. Both complete E6 Firefox receipts and original
short4 failure remain immutable; no third same-byte full rerun. Existing deferred
observer/callback stream reproduces the exact authority failure in
td150-observer-red-wtmv6a4m,2/3 controlsPASS. Remove only the whitespace rejection
in the existing completed-replay capture fallback, preserving all proof gates.
td150-focused-proof-vfotdhss11/11 PASS, controlled old guard1/1 detected; fresh
plan9/10 and independent code review9/10(pass1), root all implementation.
Full source3210 expected is running; no new-byte build/native/install claim.
[Owning task](../../tech_debt/150-retain-completed-native-replay-across-reset.md)
contains exact hashes, failed fixtures, adverse cases, consequences and limits.
No early KnownStart veto, new owner/route/timeout/model/learning change.

TD-150 full source verdict: td150-full-source-5m8befqy3210/3210 PASS,
3174 correctness+36 package, zero failures/exemptions,694.58s. Manifest3236
keeps all old classifications/15ignored/11performance and adds only the causal
regression. MSRV1.88 both configurations, strict lints530/354 unchanged, canon15,
architecture/audit50, Node/harness/panel PASS;994 tested files matched locally.
Fresh source review9/10; final canonical/matched build/new native pending.
Both original rejected E6 full Firefox receipts remain unchanged.


## TD-151 / TD-152 — new b411 release blockers before production edits

2026-10-16. TD-150 final build a0620bf..., IME d0ef253..., Firefox complete
169P28F19B/216. Captured fullscreen/space8 repeat now5/5, standard60/60,
420/420timings median98.694ms, p95112.273ms.
One lostPASS functional/normal/space_en_ru/7: exact inline preparations14/15
at epoch11522 precede matched Reset46045, pairedrelease and Space46047;
lookup NotReady worker15/wait0. Trace /home/ubu/.cache/lay/development/td150-install88-20261016/space7-failure/firefox-functional-l3nq1f8n-7-space_en_ru.jsonl.
Preparation trace alone precedes finish_request; causal test must establish
stored readiness and precise identity loss. Hypothesis: temporary post-Reset
capture mismatch retires a same-word prepared slot before restoring the exact
owned observation. No runtime edits; actual adapter RED pending. Chrome full
continues under sole remote heavy lease; do not splice the current pair.
[TD-151](../../tech_debt/151-preserve-prepared-space-frame-on-matched-reset.md).

Separate CI38901069439 failed overlapping_handled_releases_publish_only_the_latest_completion;
no raw panic/artifact, same remote3210 passed. Diagnose exact material readiness
and bounded callback order without assuming a runtime defect or adding retries.
[TD-152](../../tech_debt/152-control-overlapping-release-test-readiness.md).
Installed87/config/models/routes unchanged, installation blocked by both gates.


B411 complete matched new pair: Firefox169P28F19B / Chrome179P23F14B /
348P51F33B/432,0NOT_TESTED, both9jobs/emptyerrors/cleanupVT1. Only new
lostPASS Firefoxnormal/space_en_ru/7; Chrome0lost. TD-150 oldfullscreen8
now5/5; FFstandard420/420median98.694,p95112.273ms, Chrome406/420
(14missing)82.307,p9597.386. Release/installation blocked pending TD-151/152,
no unchanged-byte repeat. New source-only causal diagnosis snapshot frozen
3fc2c350..., td151-reset-diagnosis-359fg2lz, contains tests only/no runtime edit.


TD151 causal RED td151-reset-diagnosis-359fg2lz2/3PASS17.25s: real inline
exact-ready before matched Reset; after Reset slotgone although pending/current
frames exactly equal pre-Reset prepared. Old exact-refresh and CI baselinePASS.
First loss is existing soft-reset retention before owned observation restoration;
prefer existing stable pending predecessor frame, then former managed-echo
fallback. Decision2026-10-16-retain-stable-pending-space-frame-on-reset.json;
no changed identity guard, verifier, timeout, route or model. Green/control/full
and new native pending; installed87 unchanged. CI originalcause stillUNKNOWN.


TD151/152 fresh full source td151-full-source-gvt96j4h3211/3211 PASS,
3175correctness+36package,0failure/exemption,693.46s, archive844618fc... .
MSRV1.88both/strictlints530-354same/canon15/architecture-audit50/Node/harness122
(oneexplicitSkip)/panelPASS. Newmanifest3237 addsone TD151regression only;
oldclassifications/15ignored/11performanceunchanged. Finalgraph+test-only TD152
encoding assertion check pending, then matchingbuild/native/CI; installed87.


TD151 final canonical td151-final-canonical-1gumzyss PASS48.56s,17currentPython
encoding/fixed-only cases +15canon +15privatehelperAST;4canonicalmetadatafetched,
993functionalfullproofinputsidentical. Final independent TD151/TD152 code reviews
both9/10 pass2/2/noP1-P2; newcontext-free thread unavailable(platformlimit),
reused unrelated reviewthreads explicitly. Rootallimplementation. Source tasks
complete; genuine newCI/matchingbuild/native432+options80/install remainpending.
All oldrejectedreceiptsretained; no route/model/deadline/learning change.

## TD154 — consecutive owned Space acknowledgement, before production edits

2026-10-16T20:19:23Z. Baseline fe614235 / installed release88 IME8cb7bca... .
Default whole432 remains349P50F33B. Optional normal80 remains58P18F4B;
Double Space40=26P14F. Read-only preserved trace35041eb5... field7 rapid10:
first owned Space confirmed asNBSP, second owned Space then matched Reset and
adjacent SSI rejected despite matching identity/length/cursor. The source
acknowledger forbids a previously observed separator immediately before its
new final Space. Hypothesis: retain exact previous separators and acknowledge
only the newly appended character using current owner/receipt guards.
[TD154](../../tech_debt/154-acknowledge-consecutive-owned-space-boundaries.md)
records alternatives9/3/1, scope, adverse tests and native limits. Six FF rich
cases share this mechanism. Four Chrome failures are strict ASCII target
comparison despite projected surface; two fail only a later probe. Two FF
release-order cases remain independent, no causal repair claimed.
Causal source RED and plan review pending; zero new native keys/runtime edits.

TD154 causal RED td154-consecutive-space-red-bcubbzg9:1/2PASS14.724s,
archive6c666828... . Original single-boundary cases pass; actual second complete
Space callback with adjacent exact SSI leaves abc+NBSP+ASCII instead of observed
abc+NBSP+NBSP. Existing adverse receipt test PASS. Production unchanged; causal
transition identified, new protected-path decision recorded before runtime edit.

TD154 first green td154-consecutive-space-green-zftayg2t10/10PASS17.231s:
second owned boundary retained under exact raw previous-prefix equality;
mixed/multiple boundaries and all existing/new adverse controls PASS. One
runtime expression; fresh-context plan review8→9/10, two passes complete.
New1.0.89 metadata prepared, installed88 unchanged. Controlled reversion and
full source gates next; no new native success claimed.

TD154 full preflight _7ih78_h stopped before full tests at Clippy's new fixture
MutexGuard/await diagnostic. Replace explicit drop with lexical scope, retain
all assertions and strict lint gate. Controlled one-expression rollback did
detect original second-boundary failure; no runtime revert or guard weakening.

TD154 final full source td154-full-source-final-50j7ij8d PASS3211/3211,
0failure/exemption,715.353s; archiveb2793f28... . All3237 IDs unchanged, both
actualMSRV1.88/strictlints/canon/architecture-audit50/Node-harness-panel PASS.
994 functional input hashes verified locally, controlled old guard RED detected
and exact source restored. Actual private observer predicates17/17 PASS including
ghost refusal, zero native keys. Independent code review/new build/whole native
and installation pending; installed88 and historical349/50/33 unchanged.


TD151 new-byteFirefox216 complete170P27F19B/zero lostPASS, Space7 nowPASS;
standard60/panel6,420/420DS median98.548/p95111.391ms. ChromeREPAIR2running,
source e34/build119269.../IME8cb7bca..., installed87. Source3211 unchanged.
FreshCI38908900651failed exact oldoverlapfixtureNone!=Some(ерка) atlastrelease,
no timeout; newboundedreportingexposedactualpanic. Security38908900839PASS.
[TD153](../../tech_debt/153-establish-overlapping-release-material-readiness.md)
now owns controlled readiness proof/test-only repair; no runtime edit or CI retry.
If finaltest-onlybuild allsix installedpayloadsarebyteidentical, explicitlybind
wholeoldnativeevidence ratherthan repeatinput; otherwise changed-bytegate required.


TD151 paired e34 native complete349P50F33B/432, NOT_TESTED0; FF170/27/19,
Chrome179/23/14, zero lostPASS in each vsREADV. Both scopes empty/five pinned
processes gone/no heldkeys/VT1. Chrome406/420standard DS med82.533/p95100.712ms,
14missing retained. TD153 plan review1/2=9/10; narrow cfg(test) exact-input/cache
accessor allowed, actual frame/display prerequisite + MISS/materialize/HIT proof
required before fixture repair; original CI missing-cache cause not yet proven.


TD153 controlled diagnosis td153-readiness-diagnosis-hvepdrsr PASS25.411s:
unchanged baseline PASS; exact authority/display-ready + usage-refresh cacheMISS
reproduces same None/Some(ерка) RED; actual materialize/cache-onlyHIT makesboth
releaseorders PASS, originalsourceSHAs restored. OriginalCIcachecause unproved.
Minimal cfg(test) prerequisite now owns readiness atlastrelease, no runtime edit;
plan review2/2=9/10, current focused/full/CI/equivalence pending.


TD153 focused11/11PASS21.95s; code review1/2=9/10/noP1-P2. Full private-helper
preflight falsely marked unchanged manifest as changed, canon rejected correctly
before full tests; actual3237 IDs/SHA unchanged. Corrected helper does not weaken
canon and resumes remaining gates from byte-identical fe493... frozen source,
reusing only independently recorded successful MSRV/lint/discovery checks.


TD153 final full completion PASS3211/3211/0fail/exempt,564.631s, all3237IDs
unchanged,994proofinputs verified. Exact snapshotfe493... priorMSRV/lints reused;
canon/architecture/audit50/Node/harness/panel PASS. Private6payload whole432
equivalence +mandatoryoptional80/CI-firstattempt-main qualification now explicit;
actualnewbuild/equality/options/CI/install still pending, installed87 unchanged.


TD154 source76361aff built89candidate203.644s, not published/installed. First
optionalFirefox40=25P12F3BLOCKED_PRECONDITION, complete native-shortcuts/firefox/RESULT.json
under td154-install89-20261016. Raw trace field7rapid10 confirms ACK24/46,
receipt25/47, consumed56, exact delegation57/status3at59. Daemon log rejects
exact replay requires preserved ASCII spaces or one acknowledged Space. TD154
producer repair confirmed through handoff; final replacement NOT_MET. TD155
owns the next existing exact-replay consumer, no producer revert. Default432
and Chrome optional newbytes NOT_TESTED; old349/50/33 remains unchanged.

TD155 causal unchanged-production td155-exact-series-red-lggpkxju:5/6PASS,5.310s,
archivedf8eb00b703b1be766b1bfd2e108b6b16b363ace80e70291810ed040d9e62b4d.
Extended actual existing executor regression fails two-NBSP representability
after single-boundary controls; other five current safety controls PASS.
Production unchanged; next uniform exact literal/count consumer validation
requires explicit decision and actual replay-stream regression.

TD155 first focused11/12PASS17.342s, archive89cb6922..., actual daemon6/6PASS.
Actual IME completed multi-Space stream loses exact manual authority at final
raw two-NBSP receipt: existing outer acknowledgement and paired-tail mirror only
change final Space. No new native run. Task amendment requests existing complete
replay witness for exactly its newly emitted Space positions, preserving byte-
exact old prefixes and every current owner/counter/provenance guard; fresh plan
review pass2 and new protected-path decision precede any IME runtime edits.

TD155 second focused mq6xj6cd:11/12PASS16.740s, archive89875b89... .
Stopped at a new negative fixture assertion: missing boundary is inert
AwaitingExactSnapshot(status4), not NotHandled(status0). No text mutation or
daemon delegation occurred. Preserve strict0 for all original adverse cases;
new contradiction assertions permit only inert0/4 with zero text effects and
no authoritative handoff. Do not change runtime to satisfy an overspecified
fixture. Complete multi-NBSP positives remain unproved until next run.

TD155 focused td155-series-green-9qqzqfio:12/12PASS25.671s,
archive1dc6f8200beb96ac4fd2ec432df723f5c243cb36c406ca115b4f658365f7ed89.
Uniform exact consumer + existing completed paired Space-series acknowledger
pass real callback/Reset/raw-SSI and strict contradiction controls. No state,
route/model/config/default changes. Full controlled/source gates pending; no
new native or installed evidence. Only later test failure diagnostics add the
explicit boundary count; assertions/runtime unchanged.

TD155 full wstyurem FAIL716.943s: unchanged3237IDs/no waivers; IME827 has2
old owned-prefix regressions. New outer candidate confused full owned tail with
pending token suffix. Correct geometry uses suffix only, retaining exact old
prefix for the same tail/scope owner. Both original one-boundary failures and
new two-boundary owned-prefix controls join focused proof. No publication/build/
install and no producer revert. First independent code review9/10 did not
identify this gap; pass2 required after corrected source proof.

TD155 corrected prefix-focused-jnf0564c14/14PASS30.197s, archivedf903f2a... .
Both old one-Space/owned-prefix failures and added two-Space owned-prefix
variants pass. Geometry compares only current pending token suffix; full owned
prefix stays exact for the same atomic tail/scope owner. New full will detect
three independent counterfactual restrictions/errors, no waiver or route change.

TD155 final g48ali01 sourcePASS3211/3211,0failure/exemption,730.988s,
archive47036521... . All3237IDs/classifications unchanged, actualMSRV/lints/canon/
audit50/Node-harness122/panel PASS. IME827/827 including both old regressions;
daemon294/294. All3counterfactuals detected and source exactly restored.
994proof inputs matched locally after verified generated/lint metadata sync.
Final code review2/canonical+observer17 and new89 build/native/CI/install next.

TD155 final canonical rwecv4fk PASS48.657s, archive9cd6b176...,993functional
inputs equal full g48ali01;18helper AST/hash identities and actual remote
observer17/17PASS,0nativekeys. Generated graph copied back; no runtime delta
after full3211. Final code review2/build/new native/CI/install pending.

TD155 final fresh-context code review9/10 ACCEPT pass2/2, noP1/P2,
/root/td155_space_series_final_code_review. Corrected suffix/full-tail boundary
and18helper pins verified; no runtime delta after final3211. Source task DONE;
new matching build/native/CI/release/install still pending, installed88 unchanged.


TD155 source8562c2bb published normally to public/main and both working branches;
matched89 build83.417s archive48ce41a5d4ad8b23e16be3a06dfef6205879313f3c6a0452964493801cfb0737,
daemon9b9f7dca / IMEb69b4ba0. BASE td155-install89-20261017 holds BUILD/REVIEW/
SOURCE-PUSH. Setup metadata errors caught before any functional job: invalid numeric
seat label, then reused TD154 zero-key output name. Alphabetic guards retained;
only fresh private names changed, recorded separately from independent source
review. Original partial40 NOT_TESTED and prep retained as SETUP-ATTEMPT1;
current cgroup/pinned processes/keyboard owner independently confirmed gone before
restaging. No false native PASS; first actual Firefox optional40 now running.
Security main first attempt succeeds; CI running. Installed88/source3211 unchanged.


TD155 actual first functional Firefox optional40 COMPLETE27PASS/10FAIL/
3BLOCKED_PRECONDITION,0NOT_TESTED,5jobs. Single pair10/10PASS including7/8/10;
rapid10=3/10, undo-first7/10, undo-second7PASS/3BLOCKED. Old installed88 FF40
25P12F3B gives5gains but3lostPASS (rapid fields1/4/6), no causal regression verdict
or unchanged retry. Whole contrast OPTIONAL-FIREFOX-CONTRAST.json. DoubleSpace
latency106.802median/137.423p95ms,33/60 measured,27missing; not an all-client speed claim.
Captured one failed field2 rapid second pair in bounded ring: marker nonce53
sees unsettled callback741, bridge rejects with18.494ms left in20ms; same Space
release then enters/settles normally. No replay delegation for this failed gesture.
OPTIONAL-FIRST-BRIDGE-REFUSAL.json SHA da9bef0a41bf50b7c183d6b845e279653ad6e4db1abe9502fcd83d53e5bac806
under td155-install89-20261017; trace completeness UNKNOWN. No admission edit yet;
all lostPASS causality UNKNOWN. DefaultFirefox216 now running; standard normal/
private40/40PASS is partial evidence only. Installed88/default349P50F33B preserved.


TD155 new-byte default Firefox216 COMPLETE170PASS/27FAIL/19BLOCKED,
0NOT_TESTED, all9jobs and cleanup valid, no lostPASS or gains vs whole88 REPAIR2.
Native DoubleShift420/420:98.465median/111.253p95ms; functional134/210 measured,
76missing, retained separately. BASE td155-install89-20261017/native/firefox/
RESULT.json and firefox-vs-REPAIR2.json. Chrome216 now running; latest complete
both-browser table stays old349P50F33B until new Chrome whole completes.
CI38972539257 and Security38972539134 exact8562c2bb firstattempt SUCCESS,
BASE/CI.json. No source edit, v89 release/install still pending; installed88.


TD155 new-byte default BOTH COMPLETE349PASS/50FAIL/33BLOCKED/432,
0NOT_TESTED. Firefox170/27/19, Chrome179/23/14; whole comparisons both0lostPASS/
0gains, all18jobs COMPLETE, no primary splicing. BASE td155-install89-20261017/
native/{firefox,chrome}/RESULT.json and browser-vs-REPAIR2.json. Native standard
Firefox420/420:98.465median111.253p95ms; Chrome406/420:82.182/98.873ms,14missing.
Functional/other timing coverage remains separate in full receipts. Firefox
optional40 already27P10F3B; Chrome optional40 now running on same exact build.
No release/install yet, no source changes after final3211 or first-attempt CI.


TD155 new whole native432=349P50F33B,0lostdefaultPASS, optional80=64P12F4B
(FF27/10/3, Chrome37/2/1),9observedgains/3lostoptionalrapidPASS recorded explicitly.
Chrome DoubleSpace60/60 observations98.756median118.154p95ms; both remaining
ChromeFAIL are field2 Backspace-return extra raw`zoom`, not failed flips; third
case undo-second seed BLOCKED. Entire native/CI/review gate qualified and owned
finite seats CLOSED. First install FAILED panel version and automatically restored
six88 files, recovery VERIFIED; loaded old hashes independently confirmed.
Root cause exact APP_VERSION='1.0.88' while Cargo/metadata='1.0.89'. Fix only exported
version literal, preserve3exact native-tested binaries/all old receipts. ADR
2026-10-17-panel-version89-metadata-alignment.json and PANEL-VERSION-ALIGNMENT.json
pin old/new bytes; private aligned installer requires full exact parity with that
single reversible literal difference, fresh output/backup, original limits intact.
Metadata graph refresh/package review pending; no rebuild/functional retest needed.


TD154/155 final installation1.0.89 VERIFIED, publication pending. Whole new
native432349P50F33B with0lostdefaultPASS; separate normal80=64P12F4B,
9gains/3lostFFrapidPASS and all prior receipts retained. Source3211/3211,
source review9/10 pass2/2; metadata package review9/10 pass2/2 is separate.
Metadata canonical fy4002ss PASS48.443s:992exact inputs+one APP_VERSION literal,
3core binaries unchanged; graph/links/decisions valid,0newfunctionaltests/keys.
BASE td155-install89-20261017/install-aligned/INSTALL.json verifies CLI/daemon/
IME/panel89, loaded IMEb69b4ba0/daemon9b9f7dca,23protected files and identical
globalIBus/L1.1/L3 process identities, config, sources and RUmode. Initial failed
INSTALL.json remains immutable with verified88 rollback. No delivery/model/input
route changes or localfunctionalinput. All owned remote finite seats CLOSED.
Source/native mechanism scope complete; retained compatibility failures belong
also to TD121 and do not become PASS. Source-only public tag/release next.


Publication verified 2026-10-16T22:44:16.720061+00:00: source-only tagv1.0.89 ->
e9d40144fff79c59ea7189599b6957b2cec326bb, public releasehttps://github.com/radislabus-star/lay-public/releases/tag/v1.0.89.
Normal publicmain+both working-branch pushes/readback, private origin/main untouched;
no force/delete. #46 material updatehttps://github.com/radislabus-star/lay-public/issues/46#issuecomment-6226098048
posted once and exact body read back. #47 remains NEEDS_REPORTER_RETEST; prior
#59/#60/#43/#44/#48 closures unchanged. Source/runtime work DONE for TD154/155;
TD121 known compatibility limits remain OPEN. Only publication metadata changes
follow the exact tested core; no repeated tests/builds/input/install/restarts.
BASE/PUBLICATION.json, METADATA-PUSH.json, ISSUE46-REPLY.json.

### TD-156 source closure checkpoint — 2026-10-18T02:28:18+00:00

Remote focused IME closure is PASS: **834/834**, receipt
`/home/ubu/.cache/lay/development/run-aozwx8jf/RESULT.json`, remote
`run-lfWZP1`. The actual first Atomic V1 Backspace handover regression and the
unchanged ordinary-stack isolated native-transfer test both pass. No protocol,
stack limit, safety gate or delivery authority was relaxed.

The preceding `run-rg14z0xt` / `run-ftkZO2` was 809 PASS / 25 FAIL. The failures
were grouped presentation contracts and historical document-preedit fixtures.
Current legacy publication fixtures now assert auxiliary updates and exact
hide/Space/Tab effects; historical delayed-document controls replay an explicit
document-preedit publication through the existing output and witness entrypoints.
They no longer pretend that a new auxiliary hint is document composition.
Current deferred publication and stale-release tests check auxiliary effects as
well as preedit; ownership, refusal and learning assertions remain.

Canonical manifest refresh `tab-manifest-ds_n3fce` / `tab-manifest-meIIjJ`: PASS,
3245 discovered; the focused closure selects 834. Independent production review
remains the completed two passes (7/10 then 8/10); no third review was added.
Full source gate, changed-byte native acceptance, visible panel, latency and
Plasma remain pending. No local installation/restart and no runtime authority
change occurred. The historical 349 PASS / 50 FAIL / 33 BLOCKED native matrix
remains the latest complete receipt.

### TD-156 complete test execution, stale inventory binding — 2026-10-18T02:38:48.108823+00:00

Canonical full run `run-0st554ds` / remote `run-y5ihP7` returned **FAIL**,
not a release proof. Anchored per-target execution records show 33 selected
targets, 3219 tests and zero test failures. Final aggregation refused the stale
`known_failures.json.manifest_sha256` after the regression inventory refresh.
Rebind that hash only; keep zero allowed failures, the historical observation
and every runner check. No runtime source change or rerouted delivery is made.
Refresh the graph and rerun the canonical full gate before the private build.
Native changed bytes and KDE remain NOT_TESTED.

### TD-156 complete browser candidate — 2026-10-18T03:30:51Z

Both original changed-byte native matrices are complete: Firefox 176/20/20,
Chrome 178/25/13 (PASS/FAIL/BLOCKED), total 354/45/33 of 432. No missing cells;
both exact GUI scopes/seats closed, no held keys, VT1 restored. Identity delta
against the immutable local v1.0.89 receipts, successful timing coverage and
all residual first transitions are recorded in the owning stability document
under “TD-156 complete browser candidate and KDE preparation”. Supplementary
Chrome actual-panel/Tab observation is 8 PASS / 2 focus-caret FAIL, separate
from the original matrix. No passing source test or engine-only output is
claimed as client acceptance. Remote Plasma packages are installing under the
canonical resource guard; its native gate is pending. No local install/restart,
new production edit or authority change in this checkpoint.

### TD-156 source closure — 2026-10-18T02:49:43Z

`run-zri9cql9` / remote `run-y0fkQZ`: **PASS, 3219 selected**, zero allowed
failures. Only the stale inventory hash was rebound; no additional runtime edit.
Private source-bound build is now running. Exact archive/receipt and the pending
native/Plasma gates are recorded in the owning Firefox stability document under
“TD-156 full source closure”. Historical native matrix remains 349/50/33.

### TD-156 Plasma zero-key startup checkpoint — 2026-10-18T03:51:26Z

Minimal installed Plasma starts on real VKMS DRM/libinput. Old host IBus1.5.26
causes candidate zbus5.15 InvalidName panic before input; complete stack/signal
trace and exact owned-scope closure are retained. The owning stability document
records temporary setup authorization removal, package versions, and a separate
pinned IBus1.5.34-rc2 coverage plan. No production edit or native PASS is inferred.

### 2026-10-18T04:05:03Z — TD-156 sequential Plasma native proof

Matching host-built private IBus 1.5.34-rc2 build/relocations PASS; the mixed-version client diagnostic and concurrent-client 512-task-cap attempt remain unaccepted and preserved. One actual client group at a time in genuine Plasma/Wayland now runs under the same ceiling. GTK ordinary-input preflight precedes its cells. Native KDE/menu NOT_TESTED pending receipts; original full browser matrix remains 354P/45F/33B and source3219PASS. No candidate bytes, model, delivery route or local runtime changed. Full evidence/limits in the owning Firefox stability document.


### 2026-10-18T04:14:51Z — TD-156 KDE GTK and wire diagnosis

Ordinary GTK input PASS after correcting private IBUS_USE_PORTAL presence and
restoring original private Plasma setup. GTK32 raw8PASS/22FAIL/2BLOCKED;
6 Space median15.51ms/p9516.95ms. Confirmed product refusal is GNOME-only
exact-focus lease, before replay; no guard/route weakened. Remaining KDE
clients running. See owning firefox-input-stability entry at this timestamp
for raw receipts, rejected hypotheses and observation limits. Original full
browser354PASS/45FAIL/33BLOCKED unchanged, candidate bytes unchanged.

### 2026-10-18T04:32:35Z — TD-156 KDE partial native milestone

Complete genuine Plasma grids: GTK 8P/22F/2B of32, Qt12P/33F/3B of48,
Chrome21P/132F/7B of160. KWrite accessibility setup and Konsole focus setup
do not certify their functional cells. Production tray registration observed;
visible menu labels BLOCKED. Shared confirmed product refusal is exact focus
lease being GNOME-only, not a delivery-route failure. Retain 45 Chrome empty
prerequisite failures and preedit/caret gaps as raw evidence. Successful Space
medians15.29–15.90ms exclude missing operations. Firefox exit-capture diagnostic
running; no crash reason claimed. Completed scopes closed with receipts. Owning
stability document records exact paths, cleanup, limitations and next gate.
Original browser354P/45F/33B and source3219PASS unchanged; no local installation.


### 2026-10-18T04:40:53Z — TD-156 KDE baseline completed; browser repair remains open

Unchanged candidate: KDE-native grid69P312F19B32NT/432, Firefox completed
28P125F7B/160. No repeated unexpected exit in the final diagnostic; first exit
cause remains unknown. KWrite/Konsole functional coverage untested, actual tray
labels BLOCKED. Ninety browser cells failed empty-newline prerequisites before
the intended operation. Confirmed KDE Double Shift refusal is the GNOME-only
exact-focus lease; no guard bypass. Final RESULT/CLOSED and local FINAL-FETCH
are at `browser-final-fixes-20261018/kde-native/`. Empty owned scope, no held
keys, VT1 restored, finite seat stopped at04:37:20UTC. Owning architecture entry
at the same timestamp records scope and successful-only Space timing. Original
browser354P45F33B, source3219PASS unchanged; no local install, source-byte or
route/authority change. Continue the original browser first-transition work.


### 2026-10-18T05:07:00Z — editor follow-up and Search observation evidence

KDE KWrite/Konsole now have complete 16-cell native receipts: 3P11F2B and
3P10F3B. Their original setup failures remain immutable. Cumulative same-byte
KDE432 is 75PASS/333FAIL/24BLOCKED/0NOT_TESTED, not one run or KDE acceptance.
The editor first manual refusal is IME context_authority, earlier than the
GNOME-only exact-window lease observed in GTK. Clean Space timing n2 each:
KWrite median16.01/p9517.80ms; Konsole14.44/14.64ms. No correction/DS speed or
terminal visual-preedit acceptance. The finite scope/seat are closed, VT1 and
key cleanup verified; local runtime untouched.

Six native Chrome Search probes with a read-only document mirror support stale
AT-SPI text in two after-Backspace failures, including the no-Double-Shift
control. Two other mirror controls have an early-frame sampling race; this is
diagnostic evidence only, not a new PASS matrix or permission to alter delivery.
Exact receipts, hashes, setup failures and next gates are in the owning Firefox
stability entry at this timestamp. Local KDE evidence:
`browser-final-fixes-20261018/kde-editors/evidence/` and `COMBINED.json`;
Search: `browser-final-fixes-20261018/search-document/`. Original full browser
354P45F33B and source3219PASS unchanged. Main task remains IN PROGRESS.

### 2026-10-18T05:31:15Z — TD-156 focus and rich seed first-transition proof

Focus-return End diagnostic: six native FAIL remain at context_authority after
correct letter/Backspace targets. Rich seed helper: 11 guarded unit PASS; one
nine-cell supplemental native series each gives Firefox6P3F0B and Chrome9P0F0B.
Six previously blocked Firefox prefix/selection operations are now observed PASS
in this separate series; three moved-boundary failures reach the core Apply but
lose the ASCII-only physical pair scope, then correctly fail adapter verification.
Initial NBSP parsing and post-commit separator canonicalization must both be
proved before a production patch. No normalization/authority/delivery bypass.
Owning architecture entry contains exact receipts, hashes, closure, timings and
next options. Original full354P45F33B and core3219PASS retained; no local install.

### 2026-10-18T05:49:38Z — TD-156 bounded raw pair presentation

Two ASCII-only adapter parsers lose an already selected NBSP BoundaryShift.
The existing core preserves the raw separator; do not normalize or reseal that
initial decision. The existing pending client commit now validates the entire
observed snapshot with ASCII/NBSP allowed only at the two already owned Space
positions, retains every authority/deadline check and stores the actual raw
source for exact recorded inverse. Same delivery routes and decision owner.

Corrected-fixture controlled RED overlays only its test module on 1717 unchanged
preceding production archive members. First GREEN and focused 22 owner + five
sealed gate tests pass, including 14 contradictory-state rejections. Initial RED
was a fixture failure and is not counted as root evidence. Exact hashes, receipts
and scope are in the architecture owner's 05:49:01Z entry. Full new source and
changed-byte native proof remain pending; original354P45F33B retained, no install.

### 2026-10-18T06:02:41Z — NBSP full closure: protected source chain refusal

`run-mcm5gdsg/RESULT.json` FAIL, remote `run-PNDFPe`, 509.5s: one reported
TD113 source protection failure at the old gate.rs successor hash. Preserve that
valid negative result. Add the explicit October18 predecessor/successor binding
and exact pinned-chain assertions; no guard bypass, old receipt edit, production
change, failure waiver or ranking change. Focused27PASS remains unchanged; new
seven-contract/full source closure, build and native acceptance are pending.

2026-10-18T06:03:41Z: protected-chain follow-up7/7PASS, `run-6tdb482o/RESULT.json`,
12.7s. Same existing test identities, predecessor decisions immutable, actual
successor hash/mode still enforced. Full source/native acceptance pending.

### 2026-10-18T06:15:09Z — NBSP full correctness/package closure PASS

`run-kf2jyn8d/RESULT.json`, remote `run-dUQNEJ`, archive
`8688ea790ec8d4e3a545c133ed0210011cf792873ee03f084c1449a1b6343cf2`:
3222 selected tests PASS, 3186 correctness + 36 package; zero reported failures.
Worker493.16s, overall501.6s. Formatting and runner self-test also pass. This is
the first full PASS for the additional bounded NBSP source; old failed receipt
and protected artifact chain remain intact. Build and native proof are next;
preceding native354P45F33B is unchanged. No local installation or authority bypass.

### 2026-10-18T06:18:32Z — NBSP build preflight rejects test-decision schema

`build-nbsp/BUILD-RUN.log`: actual changed-file canon rejects the test-only rich
seed ADR's missing required fields before release compilation. Retain the failed
stage; repair only its unpinned metadata. Preserve the full3222PASS receipt and
require exact executable/test/package parity before a separate build stage.
No Rust change or repeated full suite; native behavior remains untested.


### 2026-10-18T06:23:30Z — NBSP private release built, native phase started

The second, distinct private build passed the strict actual changed/added-file
architecture inventory, 15 canon tests, the 50-pass audit, architecture/lint
checks and guarded offline release compilation. The preceding build's ADR
schema refusal remains preserved; its only repair was test-only ADR metadata.
No Rust bytes changed after the 3222-test source closure. The new frozen source
archive is `f4e9ac774848485d3856443cfb49656cecdda870a0fd86b72dd63d0c72e10648`.
Exact build receipts: local `browser-final-fixes-20261018/build-nbsp-b/BUILD.json`,
`RESULT.json`, `CHECK.log` and `FINAL-AUDIT.json`; remote
`/home/e/projects/lay-development-runner/td156-nbsp-build-20261018-b/`.
Build status is BUILT_VERIFIED_SOURCE_NATIVE_PENDING, version 1.0.90,
227.359 seconds including preflight; source HEAD c8b244ef609ad9c5610b3e441311342abf17e9c5
plus the frozen dirty snapshot. Exact executable SHA-256:

- lay: `f8aec338504dadd72bd06fa78f4b3e8bd1863376897fce95dd3081e2d2e0c3c9`.
- daemon: `e6792f7cb165735e5052e48865490c96110973619c5bc5656d32e7c99de68cd7`.
- IME: `959d828c2d0557281ce8a30ee31689501538bb2e89f9506f5ecfa05b9ea05d35`.

Before staging, all old pinned native processes were dead, the owned cgroup
was empty and VT1 was active. The private harness preserved its old binaries,
extension, manifest, jobs, results and learning/usage data under
`TD156-nbsp-candidate-20261018`, restored the frozen isolated test data and
original double-lshift/undo-disabled configuration, then bound the three new
executables and matching extension. Local staging receipt:
`browser-final-fixes-20261018/nbsp-native/STAGED.json`.
Only this stopped private harness changed; no local installation or service
restart. Delivery routes, runtime authority and model bytes are unchanged.

The finite nine-cell Firefox rich-editor native phase has now started. Its
result, new-byte full browser matrices and speed measurements are PENDING.
The complete preceding-byte matrix remains Firefox 176P20F20B / Chrome
178P25F13B, total354P45F33B of432. KDE remains unaccepted with its separately
recorded cumulative75P333F24B of432; do not combine these denominators.


### 2026-10-18T06:25:54Z — NBSP changed-byte rich-editor native 18/18 PASS

The two finite supplemental native phases completed against the new private
IME `959d828c2d0557281ce8a30ee31689501538bb2e89f9506f5ecfa05b9ea05d35`:
fields7/8/10, prefix + moved_boundary + selection, nine cells per browser.
Firefox9PASS/0FAIL/0BLOCKED; Chrome9/0/0. Actor errors are empty. The unchanged
key/target functions were pinned by SCOPE.json; only the previously documented
bounded raw-rich seed observer admits the actual NBSP seed. No DOM setter,
normalization of runtime text, changed expected word or output-route bypass.
All three Firefox physical pair seeds are raw `должн\u00a0ыбыть`; final exact
observed targets are `должны быть\u00a0`. The preceding-byte supplemental result
was Firefox6P3F and Chrome9P, so the three reached Firefox pair failures now
pass while all previously passing supplemental cells remain PASS.

Exact primary receipts, also fetched and individually hash-verified:

- Firefox `firefox-functional-mwmo_m9n/RESULT.json`, SHA
  `c96063ee95d9f0122f9be359f33cbdee78d8573e72a101bc21a3147416cd6aa5`.
  Local archive `nbsp-native/evidence/firefox/evidence.tar.gz`, SHA
  `775866b66279e8c6d2c75185b8aa1a877e35e38f2e8062124544608705391e85`.
- Chrome `chrome-functional-j3c2_zmp/RESULT.json`, SHA
  `c8ba1779fe03d0fa595075a20e94206c565818cf300e8ae1a79e4c1b1b2fbcd7`.
  Local archive `nbsp-native/evidence/chrome/evidence.tar.gz`, SHA
  `ee6a42d197119a62fe8dbe3bf20880ca87f6495eaed17dae9b3fa80dc54e447e`.

Each archive has19 verified files including full actor/IME trace, candidate
binding, scope and CLOSED receipt. Both phases returned parent exit0 with no
held/released keys; all pinned processes dead, owned cgroup empty, seat stopped,
VT1 restored. Closed at06:24:01.100308Z and06:24:48.011451Z respectively.

Action-only physical-write-return to exact AT-SPI target latency (ms):
Firefox DoubleShift n12 median41.61/p9580.43, Space n3 median18.95/p9519.93,
selection n3 median18.87/p9521.06. Chrome DoubleShift n12 median50.22/p9575.50,
Space n3 median18.84/p9520.33, selection n3 median17.41/p9520.01. All attempted
actions measured; n3 p95 is the sample maximum. This supplemental series is
not a matched full-matrix speed claim or evidence for the unreached old failures.

Full original-protocol216/browser remains pending. Its first controller setup
was rejected before any session/input because `tdnbsp-full-firefox` violates
the existing two-word seat-label allowlist. Preserved original phase
`TD156-nbsp-native-20261018/full-firefox/FAILURE.json` records input_keys0,
empty scope, dead old pinned processes and VT1. No runtime defect inferred.
A distinct `run-full-b.py` changes only phase directory (`full-b-`) and valid
seat label (`tdnbspfull-`), not actors/key actions/targets. Controller SHA
`278747675701756462e475decf052d08003a8f25383aa11d26e1a613af43843b`;
local FULL-CONTROLLER-CORRECTION.json records the old/new binding. Its fresh
Firefox full phase has started once; no product retry-until-green.

Verdict: bounded NBSP pair mechanism has source3222PASS plus18/18 supplemental
native acceptance. No full-matrix, focus, undo-precondition, Search-observer or
KDE acceptance is inferred. Complete preceding matrix354P45F33B remains the
status denominator until the new full closure. Runtime authority unchanged;
no local installation, model change or delivery-route change.


### 2026-10-18T06:32:35Z — controller isolation and Search causality plan

Full-controller two pre-matrix setup refusals are preserved; distinct proof tags
and a static chain audit precede the running full-c Firefox phase (40 baseline
cells PASS so far). The owning Firefox stability entry at this timestamp records
exact hashes, closure and the selected9/10 read-only Search event-barrier
diagnostic, rejected alternatives, negative gates and limits. No Rust change.

### 2026-10-18T06:55:43Z — complete NBSP-byte browser closure and diagnostic boundary

The owner's06:39:28 source-audit entry,06:44:49 Firefox entry and06:54:10 Chrome
entry retain the current3222-test source proof,18/18 supplemental rich-editor
proof and complete original browser354PASS/46FAIL/32BLOCKED of432 (zero untested).
Chrome is unchanged at178/25/13. Firefox176/21/19 includes a newly observed
email short-word FAIL and a separately reached visibility precondition; neither
is hidden by supplemental success. Six Search causal controls are BLOCKED at
the trusted-keyup evidence barrier, not a native acceptance proof. Exact hashes,
closures, fixed latency coverage and first-failure limits are owned by the
Firefox stability document at these timestamps. The two-cell original Firefox
email diagnostic is finite and separate. No Rust, model, route or local-runtime
change follows; whole candidate acceptance remains FAIL and TD156 IN PROGRESS.

### 2026-10-18T07:19:40Z — Search representation separated; first-refusal capture bounded

The owner's07:01:49 entry closes a causally fresh six-cell Search supplement:
native4PASS/2FAIL, raw document value/caret6PASS. Those two native failures show
stale AT-SPI after the actual field completed deletion. They do not justify a
production edit or relabel the original matrix. The owner's07:16:49 entry retains
the two successful short controls (two-cell and30-cell24P4F2B), the zero-input
nested-lease setup refusal and exact closure, hashes and constraints. The original
short FAIL remains unexplained. One full-prefix original Firefox216 observation
is now running with nine byte-identical native jobs and a passive capture hook in
the existing bounded controller wait; four observer source controls PASS, zero
input scope audit PASS. No extra worker, changed key/target/deadline or production
Rust change. Source3222PASS and original complete354P46F32B/432 remain the status
boundaries pending native closure. TD156 IN PROGRESS; local runtime untouched.

### 2026-10-18T07:34:56Z — finite full-prefix observation closed

The unchanged Firefox216 replay closes176P21F19B; aggregate354P46F32B/432
with Chrome remains unchanged. The numeric field4/short now passes while
field1/prefix fails reverse Double Shift after a successful first transformation
and letter/Backspace. No short capture was triggered; capped final traces do
not preserve the prefix failure. This is neither a fix nor new causal evidence.
Archive `ddc6fd32a76fa7f6e12b0beeb55dd33d5a9f2207cbe5785ffbdbb1452af9ef2b`,
38verified files in `full-prefix-capture/evidence/firefox`; CLOSED07:31:45Z,
scope empty, pins gone, VT1 restored. No more identical repeat without a causal
change. The independent first-pass NBSP static review scores9/10, no blocker;
raw physical inverse remains an explicit native gap. No runtime code change.

### 2026-10-18T07:54:28Z — distinguish native deletion from local preedit cancellation

The retained daemon excerpt now confirms both gestures in the intermittent
Firefox prefix cell: handled, then blocked by the focused IME after letter/BS.
Its IME reducer trace remains incomplete. Two invalid closed-preedit fixture
extensions are retained as exploratory failures. A dedicated active-native source
regression passes8 receipt-order controls:4 exact handoffs with an actual final
erasure receipt,4 refusals without it. It preserves CommitText plus client
Backspace and cannot authorize an unobserved return. No production edit follows.
The source receipt is `active-probe/green-6zamm44h/RESULT.json` under the TD156
cache; final formatting/full closure pending. Current visible-Tab supplements
close20BLOCKED before any Tab, due the bounded GNOME tree/application evidence
provider. Both exact owned seats close cleanly. Six separate raw-pair native
inverse cells are prepared for review. Original354P46F32B/432 and preceding-byte
KDE75P333F24B remain distinct; TD156 IN PROGRESS, local runtime untouched.


### 2026-10-18T08:02:32Z — raw inverse evidence is not yet qualified acceptance

The finite six-cell raw inverse supplement closes0P6F0B with exact cleanup.
Both first corrections pass; Chrome's immediate inverse passes, but its letter
canonicalizes NBSP. Firefox restores the word surfaces with a different internal
Space presentation. The pre-Space seed cannot establish the actual post-Space
source of the sealed inverse. The first inverse records negative learning in
both isolated phases; later fields stop before correction. Preserve all raw
failures and do not infer six new product bugs or change runtime/learning to
satisfy this oracle. The owning architecture entry at this timestamp retains
exact hashes, timings, source review10/10 and evidence limits. Source-only active
word regression formatting is complete; final source closure remains pending.
Original354P46F32B/432 and preceding KDE75P333F24B are unchanged; TD156 IN PROGRESS.

### TD-156 — 2026-10-18T08:24:09Z: Qt connection diagnostic and metadata closure

One current-byte KWrite physical `п` reaches stock Qt IBus and Lay: two accepted
press/release serials33/36; actual empty field -> `п`, caret1. Old KDE zero-key
trace is not a universal Qt-disconnection proof. No causal runtime repair or
functional acceptance follows. Actor succeeds; overall run ABORTS on launcher
descendant-cleanup refusal. Independent CLOSED verifies empty scope, pinned
processes gone, no held keys, VT1 and stopped owned seat. Receipt39files:
`browser-final-fixes-20261018/kde-link/evidence/`, archive
`e3813d3c09034910bb429de2396d6b7024f06d37bd65d172e7151f5181540c5f`.
Two static review passes6/10,8/10; final interruption finding fixed, no third
score claimed. Production Rust, runtime authority and delivery unchanged.

Full source run-r4_246uk executes3223 selected tests with zero actual target
failures, then FAILS stale known-failure/manifest binding. Corrected manifest
hash only; zero failures permitted, no guard weakened. Clean closure pending.
Original browsers354P46F32B/432; old KDE75P333F24B/432 remains separate.
See the architecture owner entry 2026-10-18T08:24:09Z for exact proof boundaries.

### TD-156 — 2026-10-18T08:36:04Z: clean source closure; bounded prefix diagnosis

Full development gate now PASS3223, zero actual test failures after the
known-failure manifest hash correction. Receipt run-90h0cm7a/RESULT.json; archive
ea727cffbf60a42c06599f5d9964da05d6870a2d1d6bf99a7057a304e872f315.
No runtime Rust change or installation. Next first-transition evidence is one
unchanged original Firefox field1 prefix round trip; the prior trace capped
before inverse refusal. New diagnostic is prepared, not yet executed; first
static review6/10, fixes pending final review. Never bypass missing erasure
authority. Source PASS does not reclassify original354P46F32B/432 or KDE
75P333F24B/432. Owning architecture entry at this timestamp retains the limits.

### TD-156 — 2026-10-18T08:53:23Z: prefix controls; complete-line log repair

One unchanged fresh original prefix control passes2/2 Double Shifts through
active composition; it does not reproduce the original refusal. Archive
1078c251aea93efcdfc74120b0f1fba01bdf91d88d8c9d82070d4e162303b3ab.
A distinct unchanged first-five-plan predecessor comparison records five raw
actor PASS but orchestration ABORTS on its fragmented first capped trace line.
Archive f72dc1943fcd25fd4d9e0ec34aa49379f8fd0c1c70f0bc7add3e095635c12be7;
41 raw checkpoints retained, independent CLOSED/VT1 verified, no rerun to seek PASS.
Both are supplements; asynchronous log delivery completeness remains UNKNOWN.

First diagnostic defect reproduced in source: the debug-log byte cap selected
an earlier newline then hard-sliced its first JSON record. Fixed by keeping the
newest whole records within the same500KiB cap; oversized record dropped whole,
exact fits and UTF-8 retained. Options5/10 collector tolerance,3/10 larger cap,
9/10 whole-line compaction selected. Remote RED0PASS/3FAIL, GREEN3/3; isolated
read-only review10/10, one pass. Receipts under browser-final-fixes-20261018/
log-compaction/{red-4826a6ya,green-mau5ulk_,format-lulrdapm}/. This repair does not
identify or fix the intermittent Firefox refusal. The previous full3223-test
receipt certifies preceding bytes only. No new candidate or installed runtime.

KDE production code has layout switching but rejects exact focused-window
identity outside GNOME. A production KDE provider needs its own contract stage;
never replace it with the observer or remove the identity guard. This source gap
does not classify all333 KDE failures. Original354P46F32B/432 and separate KDE
75P333F24B/432 unchanged. Detailed boundaries in the architecture owner08:53:23Z.

### TD-156 — 2026-10-18T09:01:51Z: inventory and KDE capability task

Remote manifest refresh tab-manifest-uctnv_cj/RESULT.json PASS:3188 correctness
+36 package =3224 selected,15 ignored,11 performance. Known-failure binding is
updated with zero failures permitted. This is inventory, not a new full-suite
PASS; retain preceding full3223 and later focused debug-log3/3 separately.
Final graph/check-architecture evidence is read through the TD156 cache
GRAPH-CLOSURE.json pointer; this planned step does not predict its verdict.

KDE exact-replay layout handoff independently requires GNOME. A foreground
provider alone cannot close it. Planned TD157 now includes stable backend-scoped
identity admission and bounded recovery from the current unavailable latch;
exact-replay handoff remains a separate capability. Isolated description review
8/10 ->10/10, two passes; no implementation/native acceptance claimed.
Latest original46 FAIL group20 Space preconditions +20 focus-return +1 prefix
+5 Chrome Search/Backspace observations; the last five are not established
product defects while raw client text contradicts stale accessibility. Original
354P46F32B/432 and separate KDE75P333F24B/432 retained. No runtime authority change.

### 2026-10-18T09:24:15Z — TD156 observer-only published Tab supplement

The first shared failure is the old accessibility traversal budget, not Tab
delivery. Bounded visible bus/path traversal, no partial evidence and post-Tab
BLOCKED classification pass source21/21; isolated review7->9 in two passes.
Three later namespace/immutable-receipt setup refusals and exact independent
closure are preserved; no diagnostic cell ran in them and the final metadata
corrections are later than the review snapshot. Native supplement completes
Firefox10P and Chrome7P3F, all20 Tab targets reached, three further probes FAIL.
The original Tab plan also requires Double Shift and is not replaced. Exact
receipts and qualified/action timing are in the architecture owner at 2026-10-18T09:24:15Z.
Permanent byte-identical Python helper+seed controls21/21PASS remotely; this is
not new runtime or Rust full-suite acceptance. Original354P46F32B/432 and older
KDE75P333F24B/432 remain separate. No core authority, route, model or local
runtime changed; TD156 remains open, KDE capability is planned TD157.

### 2026-10-18T09:48:38Z — TD156 full source closure and lexical refusal boundary

Current remote full development check PASS3224, zero failures, receipt
`run-1ygbhlgc/RESULT.json`, source archive6e8c3e89196e. It covers the later
debug-log regression; it is neither release nor physical acceptance.

Space diagnosis review7/10 ->9/10, two passes, correctly requires consumer evidence. The
ready-service read-only trace now retains72 suggestions and target `привет`;
separate direct L1.1 restore ABSTAIN/outside_calibrated_basin (not a measurement
of live composite original_l11_verdict), L3 not_applicable/no pairwise
certificate, no exact positive state-specific L4 witness, Normal safety and no
CLI lexical frame. Both resolutions keep the original. This does not establish
the native prefetch's final outcome or an undo defect. No promotion, deadline
change, model fit or delivery/authority edit is justified. Preceding mount,
absent-service and warming diagnostics remain separate. Exact hashes, unchanged
inputs, owned-service closure and limitations: architecture owner09:48:38Z,
TD156 cache `core-authority-d/`. Original354P46F32B/432 and older
KDE75P333F24B/432 remain unchanged; source PASS does not erase native failures.

### 2026-10-18T10:05:25Z — TD156 native Space lease READY, producer remains SuggestOnly

One fresh remote native Firefox normal field1 undo-plan prerequisite reproduces
`превет ` instead of `привет `; undo is NOT REACHED. Matching generation11,
tail_epoch16 and engine path show72 SuggestOnly candidates, no selected
transition, terminal no_apply/rank and a READY lease after3277us within4ms.
This resolves the old not_ready ambiguity for this cell: waiting longer cannot
repair a result which already has no eligible correction. Internal3392us Space
fallback time is not correction acceptance latency. Native candidate identities,
actual composite L1.1 verdict and the other19 prerequisites remain unmeasured.
Do not infer them from the separate CLI target or matching candidate counts.

Exact pins,19 hash-verified fetched files,435 trace records and owned closure
09:57:24.130792Z are recorded in the architecture owner10:05:25Z and TD156 cache
`space-native-authority/`. Runtime implementation final independent review9/10,
one pass, no new blocker; it does not grant native acceptance. Full source3224
and original354P46F32B/432 remain distinct from older KDE75P333F24B/432. No
model, gate, ownership, route, production install or release changed.

### 2026-10-18T10:13:25Z — TD156 full published-Tab native supplement

The new supplement reuses the original two-direction roundtrip after accepting
the actual complete visible auxiliary hint. Native Firefox10P/0F/0B and
Chrome9P/1F/0B of ten fields each; all20 Tab targets,39/40 Double Shift targets
and38/40 decoder/Backspace probes complete. Chrome Search fails first Backspace
return and never attempts its second direction. It is not a passed row or proven
IME defect; prior raw-client/AT-SPI contradiction remains relevant. Both exact
seat sessions close and are independently verified with zero keys at10:11:14Z.

Reached-action Double Shift median/p95: Firefox117.829/134.797ms n20/20;
Chrome105.440/131.041ms n19/20. Tab has n10/10 per browser. Clock, maximums,
hashes,20-file archives per browser and limitations are in architecture
owner10:13:25Z and `published-tab-roundtrip/SUMMARY.json`. Capped old native debug
logs are causally unqualified; exact client receipts are separate. Diagnostic
review9/10, one pass; terminal-receipt filtering corrected before native input,
inherited finite-seat setup-cleanup gap preserved. Original fixed-literal cells,
354P46F32B/432, older KDE75P333F24B/432 and source3224PASS stay separate. No
runtime/authority/delivery/model change, release or local installation.


### 2026-10-18T10:24:24Z — TD156 intended prefix window, diagnosis only

Prior collector selects field4/short, so it cannot explain earlier field1/prefix.
Prepared one remote96-cell original predecessor sequence; observer now captures
only fresh [1,2]/row4 prefix FAIL. Runtime/actors/cadence unchanged. Four observer
controls and context-free review before input; verified and independent closure
after. No reproduction is not repair. Owner: firefox-input-stability-2026-10-05.md
entry at2026-10-18T10:24:24Z; evidence TD156 cache prefix-window-capture/.

### 2026-10-18T10:40:17Z — TD156 prefix history finished, no reproduced inverse refusal

The single96-cell original predecessor sequence closes90P/4F/2B, no NOT_TESTED;
120original cells were not selected. Normal/private/fullscreen and panel66/66P;
functional fields1/2 close24P/4F/2B. The intended field1/prefix passes both DS
(18.542802/18.447612ms) and both decoder/Backspace returns. This is NO REPRO,
not repair. The old intermittent FAIL and full original354P46F32B/432 remain.
No further native repeat or runtime edit. Collector controls5/5P, two read-only
review passes7->9/10; selected/saved RESULT bytes are one snapshot.

Thirty-one fetched files are hash-verified; archive69e42926463113da. Finally
closure10:38:49.017535Z and independent exact-seat closure10:39:09.762746Z are
clean. End trace512000bytes/2288JSON plus one retained fragmented line; no
native failure capture, asynchronous completeness UNKNOWN. Four FAIL are the
two Space prerequisites and two focus-return cases; two BLOCKED are old fixed
literal Tab prerequisites. Full timings, identities, hashes and next ownership
gates are in architecture owner10:40:17Z and cache prefix-window-capture/SUMMARY.json.
KDE75P333F24B/432 and source3224PASS stay separate; no route/model/authority,
local install, release or publication change. TD156 remains open.

### 2026-10-18T10:57:35Z — KDE plan inventory; no runtime experiment

Six SHA-verified native receipt inputs and432unique cell identities retain
KDE75P333F24B/432. A read-only inventory separates333FAIL into90rich-clear,
6seed/return prerequisites,186post-actor-Double-Shift target failures and51Space
target failures. These are first failed actor steps, not verified runtime causal
classes; target checks combine text/caret/selection/layout. No verdict changes.

Architecture owner10:57:35Z contains the per-app breakdown and exact receipt
scope. Cache`kde-plan-triage/TRIAGE.json`, SHA-256ee84c5365b20bf25, indexes every
failed primary row. TD157 is the KDE plan entrypoint, referencing TD159 bounded
prerequisites/causal evidence, TD157 foreground identity/lifecycle, TD158 exact
layout activation/readback/restoration, then TD156 residuals. GNOME-only restore
is independently required even after a provider exists. No second reducer,
delivery route, ranker fit or weakened safety/verifier is proposed.

No runtime source/binary/data, native input or authority change; no new source
tests, installation, publication or universal latency claim. Original GNOME
354P46F32B/432 and prior3224source PASS stay separate from KDE's older bytes.
Descriptions received two context-free review passes,9/10 then10/10. The single
P2 about an unnecessary global evidence-task dependency is resolved with
boundary-specific gates; no remaining substantial P1/P2 or blockers. Review
record: cache`kde-plan-triage/REVIEW.json`. Runtime and native acceptance remain
unproved. TD156 IN PROGRESS, KDE capabilities PLANNED.

### 2026-10-18T12:47:41Z — TD159 stage-observer controls; native attempt pending

Five-case KDE witness prepared in cache`kde-witness/`, reusing the existing shared
actor/seat. Remote guarded six helper/adapter controls PASS; twelve script syntax
and SHA checks PASS. Key bodies, deadlines, semantic targets and verdicts stay
fixed; stage marks are memory-buffered, raw traces retain fragment/completeness
limits, and exact selected cell identities gate completion. Second harness
review and one finite native attempt pending. No runtime edit, data fit, install,
route/authority change or new native acceptance. KDE75P333F24B and original GNOME
354P46F32B remain historical for their own bytes. Owner entry has full scope.

### 2026-10-18T12:53:10Z — TD159 foreground failure qualified; provider starts

Single five-case budget ABORTED after three GTK FAIL observations. Native Entry
seed is committed; physical Double Shift reaches exact-tail delegation then
fails the GNOME-only focused-window read. TD157 may proceed independently of
remaining seed/browser prerequisites. TextView prefix fails before gesture;
Entry Space restores text but retains RU mode. Firefox cleanup cannot create a
thread; Chrome not started, resource cause unproved. Independent closure CLOSED
with empty cgroup, VT1 and policy absent. No success latency sample. Full hashes,
scope and owning evidence: architecture entry2026-10-18T12:53:10Z and cache
`kde-witness/CAUSAL-WITNESS.json`. No runtime/source authority change or new grid;
KDE75P333F24B and original GNOME354P46F32B unchanged.

TD157 checkpoint2026-10-18T13:18:18Z: fresh authenticated KWin provider implemented
under its preflight/decision. Daemon initial307 selected304P3F; repaired private
bus fixture yields14/14 provider PASS in0.194s execution. One controlled removal
of sender authentication produces the expected real-bus refusal-test RED and is
restored by hash. Inventory refreshed; zero known failures remains strict, no new
candidate PASS inferred from historical observation. Owning architecture entry
above records exact receipts and pending full source/review/compositor gates.
No native acceptance, delivery-route, model, installation or release change.
### 2026-10-18T13:36:58Z — TD157 full affected source gate PASS

Full development receipt `~/.cache/lay/development/run-sy49nis0/RESULT.json`:
3238 selected, zero failures; format/self-test/all PASS. Remote commands504.800s,
transport514.426s; source-only durations. Archive3010f5f94496483bb0b06860684183cf80a6da43ddc166289ba1c305c30368f8.
Graph gate `tab-graph-k0gaykxb/RESULT.json` PASS after retaining private-file guard
ownership. The architecture owner records scope and native gaps. Next: independent
TD157 review, frozen build, one changed-candidate GTK witness. Historical grids
unchanged: KDE75/333/24; GNOME354/46/32. No installation or release.


### 2026-10-18T14:01:00Z — TD157 shared-provider contention repair

Full affected source PASS3239/3239, no failures; `run-g0ss9and/RESULT.json`,
archive433caec7f63aaf4f325939144bffe6024d16a3706d373fc30d1aa10b036db47d.
Focused15PASS and controlled Busy-as-loss RED qualify the new regression.
Details and limits: owning `firefox-input-stability-2026-10-05.md` TD157 entry.
Final review, private build and changed-candidate native witness pending.
KDE75/333/24 and GNOME354/46/32 are unchanged; no runtime promotion.

### TD157/158 — 2026-10-18T14:59:37Z: exact KDE handoff source closure

TD158 follows the qualified native GNOME-only layout-handoff refusal, not a
ranking failure. Existing exact replay now has captured-backend KDE activation,
fresh group/engine/actual-decoder readback and bounded same-focus restoration.
Full source gate PASS3248 (`run-3b5ymuu_/RESULT.json`, archive
`70db3455a142e5b189a4904a19f72cfd62da982ae90d180f22775158ad1b57eb`), final code review10/10, causal
missing-decoder-readback RED with source restored. The earlier full FAIL was a
stale zero-known-failure inventory binding; no semantic failure was waived.
No ranking/training/model change, text delivery route migration, installation
or publication. Native witness and complete matrices remain pending. See the
architecture owner entry `2026-10-18T14:59:37Z` for proof boundaries.

### TD158 — 2026-10-18T15:13:57Z: declaration repair source closure

After the private build's strict visibility-lint refusal, four declaration
visibilities were repaired without changing runtime statements. Strict lint
and generated graph PASS; fresh complete source gate PASS3248/3248,
`run-0z2k24yk/RESULT.json`, archive
`4675521392446586c8c1c5c41fd1b4c895515417fe4a387471b5e887bfafb0a6`.
No semantic/infrastructure failure was accepted. Private build B and native
witness remain pending; no ranker, model, training, text route or runtime
promotion changed. Historical complete native matrices remain unchanged.

### TD159 — 2026-10-18T20:41:33Z: distinguish harness failures before further input

Zero-input knid failed on an unsupported IBus PID method after schema setup;
knie replaced it with actual GIO transport credentials and supported name calls.
Source20/20 PASS; actual panel/registration passed, but setup engine activation
was cancelled before input. Hypothesis: competing initial engine selectors.
Do not rerun unchanged. Raw Firefox source-two76/76 controls passed across both
browser packages; actual3x7 observations remain PARTIAL/UNQUALIFIED because
clear_cache_single is absent. Text/tree topology survives; no LF trimming or
semantic verdict change is justified. Chrome raw native remains NOT_TESTED.

GNOME partial observation proves IC reuse across DOM fields, not persistent
field binding; four rich-return rows expose a caret0 append-premise failure.
No authority expansion is justified. Exact receipts, hashes and independent
closure facts are in the architecture owner entry at20:41:33Z. Complete grids
remain KDE175/233/24 and GNOME354/46/32 of432, NOT_TESTED0. The browser protocol
now records zero-key API/setup preflight and first-shared-failure triage before
full replay. Runtime, model, user install and publication unchanged this step.

### TD159 — 2026-10-18T20:54:02Z: actual-API-first isolation

Raw rich observer API preflight and76 source controls PASS. Firefox/Chrome each
capture21/21 complete stable trees without issues; CAPTURED/UNQUALIFIED only,
not behavioral PASS. Both finite sessions CLOSED/empty/VT1/no held keys/policy.
Receipts: kde-rich-raw-capture-api-next/{firefox,chrome}/EVIDENCE.json. Next is
a narrowly scoped physical-clear presentation predicate, never general LF or
U+FFFC normalization. Separately knif controlled RED1/1 expected failure PASS,
but normal source controls abort after26 tests on GI reference/type assertions;
37-test suite incomplete and native NOT_TESTED. Preserve SOURCE-ABORT.json;
distinguish fixture ownership from decode lifetime with a finite zero-key API
probe before proceeding. No runtime/model/training/route/install/publication
change. Original complete GNOME354/46/32 and KDE175/233/24 of432 retained.

### 2026-10-18T20:58:52Z — TD159 GI ownership control before native replay

Hypothesis: knif's source abort comes from floating synthetic-fixture ownership.
Actual zero-key host/private IBus controls: inspect2 PASS; naive sink-pair2 FAIL
at final owner collection, after successful decoding and container release.
G_DEBUG=fatal-warnings converted the double-unref warning to exit -5. Reject
sink-pair; next is a balanced-ownership API control, then the source suite.
Receipt: kde-native-ibus-integration-ownership-probe-next/RESULT.json and4
per-run JSONs; no bus/session/keys, no client or latency verdict. Original
GNOME354/46/32 and KDE175/233/24 of432 retained. Runtime authority unchanged.

### 2026-10-18T21:02:54Z — TD159 finite ownership control passes

Different parse-owned fixture control:2 actual host/private processes,4 object
cases PASS, empty stderr, normal exit and full GC. Stock GLib creates an equal
independent nonfloating value before embedding; no manual reference operations
or decoder change. Receipt: kde-native-ibus-integration-ownership-parse-next/
RESULT.json plus2 per-provider receipts. Source fixture only is eligible to
change;37 source controls and native remain pending. No bus/session/keys or IME
latency claim. Original complete matrices and runtime authority unchanged.

### 2026-10-18T21:09:09Z — TD159 two bounded source gates pass

knig:37 source controls PASS under fatal GI warnings,22 pins,normal exit,
0 failures/errors,0.258s. Four unchanged Chrome identities are admitted only
to a separate finite native diagnostic, still pending. Receipt:
kde-native-ibus-integration-engine-fixture-next/chrome/SOURCE-CONTROLS.json.
Rich-clear:12/12 pure controls PASS,0 skips;24 excerpts independently matched
the actual pinned raw trees. Receipt: kde-rich-clear-qualified-next/
REMOTE-SOURCE-ONE.json. Prepare the native clear-only bundle separately, with
original J setup and unchanged measured cases. Neither gate regrades original
GNOME354/46/32 or KDE175/233/24, changes runtime authority or measures IME speed.

### 2026-10-18T21:10:23Z — TD159 knig native separates setup from owner/replay failures

Matching private IBus/schema/stock panel setup succeeds; original4-cell native
diagnostic completes in21.118s,4 FAIL. Three cells reach Double Shift: two
roundtrips are physically detected but blocked by focused IME owner; one Space
cell rejects exact committed-tail capture. The fourth fails rich clear on
LF/caret0 before any gesture. Reject the setup-change-alone remedy; analyze
the captured first transitions rather than rerun unchanged. Receipt:
kde-native-ibus-integration-engine-fixture-next/chrome/RUN.json and92 pinned
artifacts in EVIDENCE.json/archive SHA
fd39dccae919f294b9e235ee30ca9298dd96b0a0e92897b048374d6bbb833648.
Independent CLOSED21:10:23Z: empty cgroup, pinned processes gone, no held keys,
VT1, own seat stopped, temporary policy absent. No successful latency sample,
runtime/source authority or route change. Original full matrices retained.

### 2026-10-18T21:19:36Z — TD159 rich-clear package fails source contract before native

Controlled RED: six expected structural-LF failures/browser. Actual-host zero-key
API: PASS. Firefox source22:21 PASS,1 FAIL; version-dependent ast.dump defaults
produce different hashes for identical abort() AST. Recreating the older format
matches the exact remote hash. The initial unit-literal hypothesis was wrong;
abort() has no unit literal. Retain source-one/RESULT.json in
kde-rich-qualified-native-next. Chrome
normal source controls and both native phases NOT RUN; no keys or clients.
Correct only portable empty/default AST serialization, with mutation negatives.
Original matrices, delivery routes and runtime authority remain unchanged.

### 2026-10-18T21:21:52Z — TD159 safe capture rejection diagnostic candidate

Retained trace separates two context_authority roundtrip rejections from one
exact-tail capture rejection whose original reason was redacted. The later
actor readout cannot identify the capture-time cause. Applied the minimal
rejection-only source candidate from kde-ime-tail-capture-diagnostic-next:
static reason/source kind/permission/presence flags from the existing reply;
no text, paths, extra RPC or wait. Shared validators, guards and routes unchanged.
Source/native checks and a new private binary are NOT RUN. Existing complete
native counts and installed runtime retained; see owning architecture entry.

### 2026-10-18T21:27:27Z — TD159 qualified-clear finite native subset

Source-two portable AST contract and actual-host API preflight:22 PASS/browser,
zero skips. Original fields7/8/10, roundtrip then short: Firefox5 PASS/1 FAIL,
Chrome0 PASS/6 FAIL. Clears qualify5/6 and6/6 respectively. Firefox first field10
has empty text/caret0 but missing required attributes; guard rejects before
gesture. Chrome reaches first Double Shift and leaves text unchanged. Keep
setup failures distinct from product behavior.60 artifacts/browser SHA-verified
in kde-rich-qualified-native-source-two; independent closures21:24:47Z/21:27:27Z
prove empty cgroups, pinned processes gone, no held keys, VT1, owned seats
stopped and absent policies. No original full-matrix regrade or route change.

### 2026-10-18T21:29:31Z — TD159 formatted capture diagnostic, architecture PASS

Fresh static review9/10, no blockers. Formatted ime_bridge SHA
8eae0978dde2e3a4e1c5d2e4ea6b79812cdd409252549524c21b10ed6b2f75c7;
graph/source-binding/canonical checks PASS. Only this Rust file differs among
751 frozen-C Rust/Cargo/build files. Focused15 Rust tests/private daemon build
NOT RUN; old full source proof is not transferred to changed bytes. No
additional RPC/wait, text retention, owner or delivery route change.

### 2026-10-18T21:37:14Z — TD159 capture diagnostic source15 PASS/private build

Actual13 delegated-tail tests PASS; the first runner incorrectly expected15
from that one module and stopped before build. Preserve its failed receipt.
Continuation runs only the two omitted existing RPC tests; source inventory
union15 PASS/zero FAIL/ignored. Private daemon release build PASS, SHA-256
8a020332f85dc063ee5b7ab193ff0ef5b2d2d3f939bb125536cb6dff5a35eae7.
Verified receipt/logs: kde-ime-tail-capture-diagnostic-build-next/executed-b/;
B-RESULT SHA809525db09693d00c275789be023c56dab941d06999e0eb8900fe73c4e61bd98.
Shared target7135436800/12884901888 bytes. Native NOT RUN; no installation,
publication, delivery-route or authority change. Full native matrices retained.

### 2026-10-18T21:47:13Z — TD159 four original Chrome cells, capture reason known

Actual-host source51 PASS/zero errors/skips and one expected schema RED.
Diagnostic-only daemon B, unchanged C IME/CLI/models and knig IBus/panel setup.
Native four-cell experiment22.761s wall time,4 FAIL: two roundtrip authority
refusals; two post-Space capture rejections explicitly source_unknown,
permission denied, engine present, field receipt absent. Last plain-input trace
has managed owned7 then external SSI6, accepted same-owner Shift callbacks,
then delegation. A later successful raw tail read does not certify the refused
exact handoff. Do not weaken its validation or infer complete producer delivery.

Local evidence: kde-native-ibus-integration-daemon-diagnostic-next/chrome/;
native RESULT SHA8dbbd2bd45f65a79743fdfac170102c504f031464b93e40fdf942b0a272dc977.
Independent CLOSED21:47:13Z;94 artifacts SHA/size verified, archive SHA
36da7b2cf90b6be5c6018e19d493bb96c48a92b8282e9ce15817cd104ab80d7a.
An export-only directory selection error was corrected without repeating
native input. GNOME354/46/32 and KDE175/233/24 of432 remain unchanged;
no installation/publication, runtime authority or delivery route change.

### 2026-10-18T22:04:40Z — kwdh Chrome/KDE wire diagnostic

Corrected package:51 actual-host source PASS, zero-key GI PASS, one expected
controlled RED/zero errors, static review9/10. Earlier kwdg source50/1 is
retained and never ran native input. Same fields7/1 × roundtrip/space_burst5:
4 native FAIL in22.900s orchestration wall time, no successful latency samples.
RESULT SHAe426e98f7ab06329767023be67257036a585e16a28a25ccd2f851848c8a18519.
Independent CLOSED22:04:40Z;95 export hashes/sizes verify; archive SHA
2f98e42b3bd520b81bca92eabf0f52cc6d110c85195149859ca2077e66c4df6a.

Chrome object33 wire proves stale SSI at outgoing boundary: gestures retain
commit/done19/18,28/27,52/51,60/59. Final post-Space SSI6 versus actual7;
no done60 during gesture. Renderer-internal pending contents not proved.
Sibling WIRE-ANALYSIS-source-one.json SHA
5efbc35dd4fd3c4ccff36634824d845a330b814f4dba50c5cc26437ace6386b5.
Primary upstream KDE a74c436 provides pending/current preedit-preserving acks,
absent5.25.0/present5.25.1. Backport build/native comparison NOT RUN. Detailed
receipt/source pins and proof boundary are in the owning architecture entry
at the same timestamp. No core/model/Lay route/authority/install change.
Full GNOME354/46/32 and KDE175/233/24 of432 unchanged.

### 2026-10-18T22:24:28Z — upstream KDE protocol RED/GREEN established

Private upstream a74c436 backport: actual loaded stock library reproduces
testEvents missing acknowledgement (2 PASS/1 FAIL); candidate29 PASS/0 FAIL/
0 SKIP. All2379 exports retained, installed library SHA unchanged. Exact
receipt SHA b37d44e9c353eb0e51ad834dca475bb1f0f53851c2d297a30d4089020e3c0a2b;
local kde-upstream-done-backport-source-one/REMOTE-PROTOCOL-RESULT-source-four.json.
Earlier socket-length failure and event-loop timeout remain recorded; final
test uses a short private socket and blocking signal waits. Test adapter
preserves active preedit and forbids pending-state resurrection. Production
CPP matches pinned5.25.1; no extra production flush or client input.

Next frozen private native source-two:51 host source PASS, zero-key GI PASS,
one expected schema RED; static review9/10/no blockers. Manifest
85013e811ecf3b4df7093d45b0b587dfb315d812489ecb6219bb592d546ba7e6.
Private dependency bind and exact KWin maps/root/host identity are required
before the same four original Chrome cells. Native NOT_TESTED; detailed
provenance, failed attempts and proof boundaries are in the owning entry.
Full GNOME354/46/32 and KDE175/233/24 of432 unchanged; no install, publish,
Lay delivery-route, model or runtime-authority change.

### 2026-10-18T22:30:12Z — kbpa four Chrome failures become native PASS

Same original Chrome fields7/1 × roundtrip/space_burst5:4 PASS/0 FAIL after
the private upstream KDE dependency fix, compared with kwdh4 FAIL.14 successful
Double Shift samples: p50 172.759ms, p95/max178.456ms. No changed Lay/IME/model
bytes, keys, cadence, targets, deadlines, runtime authority or delivery route.
Before input, exact KWin process/maps and /proc/PID/root identify the bound
candidate dependency; host library is stock. Retained wire commit/last-done
serials agree at both ends of every gesture (14/14), versus stale pairs before.

RESULT SHA ae0d977155b55db1e92012a53c074a45f9f73c5cf18ed825d6e197dc51bac08a.
Independent CLOSED22:30:12Z;96 files SHA/size verified; archive SHA
5b434264834dd9ffa8939165844bb3c8f0e9112f66020c34a64edac72d7a7667.
Cache kde-private-upstream-backport-native-source-two/chrome/EVIDENCE.json;
wire analysis SHA7c3166d580a9a1ec6d2979879cfe29d4e6e5c990d3e7a95c8d8ade77b1876efa.
Next restore original J full selector in the same qualified harness. Complete
GNOME354/46/32 and KDE175/233/24 of432 unchanged. No install or publication.

### 2026-10-18T22:42:55Z — frozen original KDE432 native expansion started

Same upstream dependency and Lay/data pins as kbpa, original J432 identities
and case bodies restored;6x51 source PASS,6 expected RED,6 zero-key GI PASS.
Outer orchestration11 offline controls PASS and review9/10. Review fixed
timeout cleanup/export and missing raw snapshots before native input. Archives
stream their bytes; every referenced2MiB-bounded snapshot is hash/size checked.
Exact phase/unit/cgroup/CLOSED-SHA independent closure is required before the
next app; only all432 identities can replace the full result.

Cache kde-upstream-full-matrix-source-one; PLAN SHA
65ad5f5f2dfa688bfaf824ace0723bf0dbe45efe2b765bfc56e63f07ff501300;
ORCHESTRATION-PINS SHA
a7d6a6cf90d5d010d31f580bffaa443c6e0718b629cbb94a4e2758539bfe3993.
kbpa missing16 raw snapshots recovered separately, no repeated native input;
supplement archive SHA
a50ee97d00b20d16affe6928af1923eeb4141d89352e2c76b77af5d34a21511b.
Details and proof limits are in the owning architecture entry at this timestamp.
Chrome/kbpb RUNNING; no new complete matrix. GNOME354/46/32 and KDE175/233/24
of432 unchanged, NOT_TESTED0; no install/publish/model/Lay route/authority change.

### 2026-10-18T22:55:31Z — KDE Chrome160 complete, full expansion interrupted

Original frozen Chrome160:130 PASS/30 FAIL/0 BLOCKED, all21 former PASS retained.
FAIL families prefix10/selection10/focus_return10. Successful measured Double
Shift180 samples p50 167.812ms/p95 178.287ms; Space50 p50 29.068ms/p95 31.564ms.
Private IBus prerequisites and upstream dependency backport are included in
the comparison; this is not isolated Lay-code or installed-runtime acceptance.
RESULT SHA454d9c46392466724e2461e88efe443abc78427be24902abe33a744f5049db44.

Firefox stopped after two finished FAIL rows: first rich clear unqualified,
then field10/short exact-tail replay refused between deletion and insertion.
KWin UUID differs; AT-SPI deactivation and IME Reset/FocusOut/new FocusIn are
recorded. Cause and actual panel involvement remain UNKNOWN. Not Responding
caption alone is not a hang proof. No third behavioral cell or later app phase
completed. Frozen success collector remains failed; separate101-file aborted
forensic export SHA
bb090f96a2e9b14bc0466016afb68a708e381cb2941f423c92b42072cd61cc85
independently confirms empty cgroup/VT1/no held keys without changing original
CLOSED's null field. See owning architecture22:55:31 entry and caches
kde-upstream-full-matrix-source-one, kde-upstream-aborted-firefox-forensic-source-one.
GNOME354/46/32 and KDE175/233/24 complete denominators remain unchanged. Next
is causal context/focus evidence; no unchanged retry or promotion. No user
installation/publication, model, Lay delivery-route or authority change.

2026-10-18T23:08:06Z: prepare a bounded Firefox field10 roundtrip/short causal
diagnostic in cache kde-firefox-panel-causal-source-two. Exact original case
AST/keys/targets/waits/binaries/guards retained. Passive KWin activation/window
type events and same-panel Wayland wire logging only; no runtime repair yet.
Source-one50 PASS/1 FAIL caught integer-vs-string selector before keys and is
preserved. Source-two remote guarded51 PASS, expected RED and actual GI zero-key
PASS; native NOT_RUN. Actual KWin activation can be proved by positive event,
not inferred from a popup caption or missing signals. Detailed pins/limits in
owning architecture23:08:06 entry. No full matrix/authority/install change.

2026-10-18T23:08:55Z: kbph completed two original Firefox iframe rows as FAIL,
then ABORTED on window deactivation;20 actor events, no held keys. Actual KWin
clientActivated plus panel Wayland keyboard.enter/leave now directly establish
temporary IBus panel focus, without clock-base conversion. Which widget or
request shows it remains unproven. Required exact-foreground rejection stays.
Two-cell RESULT SHA e348805cc1ee122d6caa2e02be980ea40347e0a03d38c3d0038c61b76591abbe;
independent CLOSED_ABORTED_EVIDENCE_ONLY and92-file hash-verified export are in
cache kde-firefox-panel-causal-source-two/evidence. Original null fields retained.
See owning architecture23:08:55 entry. No full matrix, route or install change.

2026-10-18T23:25:03Z: kbpm prepares the same two original Firefox iframe cells with
passive private-IBus panel-method logging only. Exact-sender GetId readiness,
2 MiB cap and monitor exit checks; remote source53 PASS, expected RED and GI
zero-key PASS. Separate zero-key private-bus observer probe passed and closed.
Widget/auxiliary cause still a hypothesis; no runtime patch or native result
yet. See owning architecture entry for pins and alternatives. No authority,
route, installed runtime or complete-matrix change.

2026-10-18T23:31:30Z: kbpm source-two native2 FAIL then ABORTED, independently closed,
95-file export953a69a0d86abfb7968d77ac7054f05f042f77f10dceb349fae1429db0a3890e.
Positive auxiliary show/clear calls correlate with a normal IBus toplevel
activation about47ms after clear. Pending clear and pending show each have
100ms upstream timers. Plan one isolated CandidatePanel null-clear lifecycle
fix; preserve nonempty hints, native keys/verdicts and Lay authority. Legitimate
hint nonactivation remains unproved. Detailed evidence/limits/alternatives in
the matching owning architecture entry; complete matrices unchanged.

2026-10-18T23:36:34Z: private upstream panel null-clear candidate built; only
panel binary changes (e6c42ff073fe8017cffa866b1bf9be765efa4afcea95474ddb326a72dd18b013).
Actual extracted GLib lifecycle controls: qualified stock RED/candidate GREEN,
ordinary nonempty hint preserved in both. Review9/10, no P1/P2. Same two
original iframe cells frozen as kbcl; source53 PASS, expected RED, actual GI
zero-key PASS. Native NOT_RUN. See matching architecture entry for pins and
scope; no Lay route/authority or installed runtime change.

2026-10-18T23:46:02Z: kbct minimal upstream null-clear native: original Firefox
iframe short PASS, roundtrip FAIL at strict clear metadata prerequisite.
Both retain Firefox foreground; first attributes mapping empty, second valid.
Do not regrade the first row or conflate zero-input kbcl/kbcn setup errors
with native failures. Source53 PASS/expected RED/GI zero-key PASS; independent
closure and97-file SHA-verified evidence in
`kde-panel-clear-qualified-source-two/evidence`, archive
8f4657903c50cf7ed582e9bb3b188db069d10f6f27ae46cc07194ae1ff28be5a.
Two DS samples median129.321/p95147.563ms, diagnostic only. No installed Lay,
route, authority or full-matrix change. Next: cold metadata readiness within
the existing clear deadline and unchanged strict shape predicate.

2026-10-18T23:55:33Z: strict rich-clear readiness source gate58 PASS, actual
GI zero-key PASS; pinned preceding callsite yields1 expected assertion failure
on the actual cold metadata control. One clear, unchanged predicate, original
1.8s deadline/max8 captures, retained samples; hard guard/read/identity errors
and late captures cannot pass. Decision2026-10-19-native-clear-readiness-deadline;
matching owner entry and `kde-panel-readiness-stock-source-one` pin receipts.
Native NOT_TESTED; compare both panels with the same observation contract
before causal claims. Original failed rows, Lay authority/routes and complete
matrices unchanged.

2026-10-18T23:58:22Z: readiness source-one review7/10 identifies two P2:
retry after explicit raw/root focus failure, lost received tree on postcheck
error. Source-one rejected, no native input. Corrected source-three saves
before postchecks/rethrows with error record and hard-fails focus loss.
Remote59 PASS, expected old-callsite RED, actual GI zero-key PASS. New source
pins in matching owner entry and `kde-panel-readiness-stock-source-three`.
Native NOT_TESTED; unchanged original cases, strict predicate and matrix totals.

2026-10-19T00:53:44Z: exact KWin nonfocus IBus-popup rule qualifies the shared
presentation boundary: kbcy original Firefox12/Chrome12 rich controls all PASS,
including short and both five-repeat plans. Seven mapped panels wantsInput=false,
none active;84 DS samples median150.225/p95173.559/max177.705ms. Verified324-file
export8f8c9a87d0b6c5989421f61c7e9c5ab2d0867a3bb9cbafa21b70cc1779c14dad and
independent closure. Details/pins/limits in matching owner entry and decision
2026-10-19-kde-ibus-panel-focus. Production installer integration has seven
focused tests and shell syntax PASS; full Firefox160 helper-generated-rule
qualification pending. No installed runtime/route/authority or total-matrix change.

2026-10-19T01:10:37.484536+00:00 — Panel-focus fix complete Firefox160:123PASS36FAIL1BLOCKED (historical80/73/7);59mapped panels nonfocus,0activation. DS178samples median164.587ms p95178.964ms. Verified1680-file export SHA4570cf01cb37212d477b708cc8a106ca1cb31a6f561ab3c5d0b51e8b4710053d, independent CLOSED. Earlier kbcz64-row prefix ABORTED due passive2MiB log cap, retained separately;14MiB proportional retry leaves native targets/cadence/guards intact. Installer migration defect fixed from actual numeric KWin fixture,9remote tests zero skips PASS. Chrome160 next; full432 totals historical, TD159 IN_PROGRESS. No user install, IME route or edit-authority change. Owner: firefox-input-stability-2026-10-05.md, full Firefox component entry.

### 2026-10-19T01:19:00.540675+00:00 — complete KDE browser components

Firefox123PASS/36FAIL/1BLOCKED and Chrome130PASS/30FAIL/0BLOCKED,
253/66/1 of320 original browser cells. Other112 KDE and GNOME cells are
not regraded. Chrome independent closure, receipt/export hashes and timing
are in the owning Firefox stability document. Next shared mechanism is the
missing KDE group completion for owned preedit; three actual-callback source
regressions are controlled RED before implementation. TD159 stays IN_PROGRESS;
no user installation, publication, authority relaxation or delivery-route change.


2026-10-19T01:47:30.372107+00:00 — TD159 remains IN_PROGRESS.
852 correctness +3 isolated performance tests PASS; final graph-bound private
IME10155e00 qualified on original20 prefix cells:Firefox10/0/0,Chrome8/2/0.
No additive matrix claim: latest complete old-IME browser proof remains253/66/1
of320. Two Chrome residuals are separately attributed (iframe layout mismatch;
Search pre-gesture AT-SPI/IME disagreement). Native export independently CLOSED.
Exact pins, timings, first failed transitions and next passive-observer complete
320 proof are in the owning firefox-input-stability document, heading
2026-10-19T01:47:30.372107+00:00. No user install, publication or route change.


2026-10-19T02:04:16.607557+00:00 — Complete original320 new-IME browser proof:
Firefox139PASS/21FAIL/0BLOCKED,Chrome136PASS/24FAIL/0BLOCKED;275/45/0
combined (+22PASS vs preceding complete253/66/1). Independent closure and
3290-file verified export SHA1dbac3eb00698e72bb162284c48daa88228bde767fa55f6edcf47b12ca5fa6e2.
First failed mechanisms and timings are in owning firefox-input-stability doc,
matching complete qualification heading. Passive bus and existing Wayland wire
support a late old-RU modifier echo in Chrome after confirmed US; upstream
publication hypothesis is not yet implemented. Forty authority refusals, one
Search pre-gesture observation discrepancy and Firefox URL Space are distinct.
Other112 KDE/GNOME not regraded. TD159 IN_PROGRESS; no user install, publication,
route or admission relaxation. Export-only50MiB single-browser bound failure
retained, proportional100MiB two-browser export completed without input rerun.

2026-10-19T03:54:44.109339+00:00 — Fresh-focus manual-only source proposal: controlled semantic RED retained; first implementation3PASS/3FAIL, no native promotion. UnknownStart and existing exact executor remain mandatory. Full consequence analysis, alternatives, source receipts and rollback boundary in owning Firefox stability document, heading Fresh-focus explicit manual source. Last complete original KDE432360/68/4; TD159 IN_PROGRESS.


2026-10-19T05:50:23Z — TD159 before runtime edit: exact f040 full432 regressed
to342/86/4 (browser291/29/0). Retain failed seed observation cases. Next shared
mechanism is reducer-revoked native acquisition whose fence makes successor
Busy. Existing adapter retirement boundary proposed; no new owner/timer/route.
ADR2026-10-19-revoked-native-acquisition-retirement and owning stability entry
05:50:23Z bind hypothesis, three controlled P2P tests and required negatives.

2026-10-19T06:31:38.067380+00:00 — TD159 exact9804 native112 completed86/22/4;
matching browser320291/29/0 yields full432377/51/4. GTK/Qt composition observer
qualification changes measurement; not35 runtime fixes. Retained cold-start
RED and16GREEN, three aborted preparations, final76source controls plus two
controlled REDs. Fully hash-verified kbea export51e7f945... and independent
closuree184d0a1...; source/byte/receipt/latency details in owning stability doc.
Next first failed transition: GTK preedit exists before focus-away, vanishes
on return before gesture; inspect PREEDIT_CLEAR vs typed-only commit mode.
Qt preserved-word manual refusal remains separate. No route, user install,
publication or authority relaxation; TD159 remains IN_PROGRESS.

### 2026-10-19 owned preedit blur — exact native112 milestone

Exact private IME510c920197ccf59a9c2701a67feadb4a0879321b5ae38cd2f26ac5906e9fc06a:
original11287PASS/21FAIL/4BLOCKED; only GTK TextView focus_return changes FAIL
-> PASS from old11286/22/4. Entry preserves the word but reselects it on focus
return; Qt preserves it but refuses manual authority. No status relaxation.
Verified export d5fb312ad19eb9f5aa4df5e154dc508c52444d58388c2e07c8a8b77cbe54213f;
independent close2026-10-19T06:57:38.766691+00:00. Owner contains per-app timing,
full proof limits and retained exporter preparation failure. Browser320 phase
kbec pending; no combined new-byte432 or installation/publication claim.
Next investigate Qt same InputContext Reset followed by fresh exact text and
context_authority refusal; never restore historical preedit or bypass verifier.


Owned-blur original browser320 CLOSED_DIAGNOSTIC_ONLY at
2026-10-19T07:06:04.516331+00:00 on the same exact private IME510c:
Firefox150PASS/10FAIL/0BLOCKED, Chrome141PASS/19FAIL/0BLOCKED;
total291PASS/29FAIL/0BLOCKED. Exact320 identities/actions remain unchanged.
Two status changes from previous9804: Firefox field4 moved_boundary FAIL->PASS,
Chrome field8 focus_return PASS->FAIL. The Firefox improvement was previously
a late-ack refusal; one run does not establish a permanent timing repair.
The Chrome regression is unresolved; do not accept or promote this candidate.
Receipt `owned-preedit-blur-browser-source-one/RUN.json`; exact comparison
`owned-preedit-blur-browser-source-one/COMPARISON.json`.

Chrome8 focus_return preserves committed `привет`, caret6, no selection.
Physical Double Shift is recognized; IME manual outcome status3 prepares the
conversion, but the daemon cancels after layout handoff with "exact IME tail
retention policy changed". No actual privacy-policy change is established:
VisibleTailV4 also returns false for passive/unknown-context replies, and
current bound_v4_reply compares retention before classifying readiness.
The case's bounded trace snapshot has PREFIX_CHANGED, so no event absence
claim may be made from its interval. Content hints64/purpose0 do not prove
private mode. Capture exact private RPC replies before changing any guard.

Verified browser export SHA256
f9530b99a518765ef23656da03a7487f56724adf19ac706e823248eabc5816b0:
29277590bytes,3292files,1280 raw snapshots/448392601bytes. Independent closure
SHA2565843e004176e52ddec162470afee99af63a045a50bb0dbc4f89a5fb4e0ae3aa1
verifies empty cgroup, pinned processes gone, no held keys, VT1, owned seat
stopped, temporary policy absent and host libraries unchanged.
Successful Double Shift Firefox n200 median30.172ms,p95176.092ms;
Chrome n185 median30.314ms,p95175.178ms. Focus-return successful only:
Firefox n10 median164.266ms,p95200.066ms; Chrome n8 median165.826ms,p95169.999ms.
Space Firefox n50 median28.864ms,p9532.977ms; Chrome n50 median29.273ms,p9532.054ms.
Failed operations remain FAIL, not latency samples.

Both new-byte components are now independently closed. Exact matching432:
378PASS/50FAIL/4BLOCKED. Derived proof with all six receipt hashes is
`owned-preedit-blur-matching-432-source-one.json` under the development cache.
The previous instruction to avoid combining old browser bytes is superseded
only by this exact-byte closure, not by cross-build aggregation.
TD159 remains IN_PROGRESS. No installed bytes, delivery routes or authority
contracts changed. No GNOME acceptance or release qualification.

Next diagnostic kbed: original20 browser focus_return identities only, same
510c bytes/actions/cadence/deadlines. Add only a bounded passive session-bus
monitor pinned to the exact private IME owner/PID; verify a zero-key probe
before input. Source controls60PASS plus two expected RED controls passed at
2026-10-19T07:15:35.596649+00:00. This subset cannot replace browser320 or
matching432 evidence and does not authorize any permission relaxation.


### TD159 — 2026-10-19 matching target observation revokes exact manual proof

kbed diagnostic completed on private510c, with no runtime changes: Firefox
focus10PASS0FAIL, Chrome focus8PASS2FAIL. This subset does not replace the
complete browser320291PASS29FAIL0BLOCKED or matching432378PASS50FAIL4BLOCKED.
Chrome7 fails after layout handoff; Chrome2 stops at seed-readback (`приве`,
caret6), a separate measurement/seed problem. Chrome8 passes in this subset.

Passive monitor pins the private IME unique bus owner and process and records
77V4calls/77replies. At unix1792394175.367585, RU27 returns exact `привет`,
epoch405, same InputContext16, retention=true. US28 FocusIn occurs at .411020;
its actual SetSurroundingText `привет`,6,6 occurs at .412112. At .444513 V4
returns passive:unknown-context with retention=false. The actual matching
observation precedes the failed query by32ms; no changed privacy metadata
or delayed missing observation explains this failure.

First lost authority: observe_external_surrounding_text always calls
advance_surrounding_observation_revision, which drops both the inherited
target certificate and reducer exact_manual_snapshot. If observation arrives
before installation, existing installer republishes its matching receipt;
after installation it is irretrievably dropped. The former test explicitly
required even identical later callbacks to revoke: this is the policy race.

Decision2026-10-19-exact-manual-observation-refresh: retain only a current
receipt across an actual fully matching prefix/tail/collapsed-end tuple, same
owner/epoch, original expiry. Changed/selected/interior/absent/revoked/consumed/
expired/sensitive proofs cannot revive. UnknownStart remains UnknownStart;
no new owner, delivery path, output mutation or verifier relaxation.
Ratings: existing-certificate refresh9/10; extra waiting2/10 (SSI already
arrived); ignore SSI or accept unknown reply1/10 (unsafe authority bypass).
Three new semantic tests added; runtime refresh not yet implemented/tested.

Diagnostic RUN sha2569037c956839aa515844bea5c63b836fae3a2c49042f5c89c9407f466e10cd9eb.
Export bf278500efe455c34c38a411f2e5cd4952518eb509d3a4bebb6c372b25d5ae1b,
1500826bytes294files80raw18325175bytes. Closure at07:17:12.498445UTC:
00f387e1a0faa768f6f0e1167469ca0546c1f76707d1131749afdd96801933ef,
empty cgroup/pinned processes gone/no held keys/VT1/owned seat stopped/
temporary policy absent/host IBus and KWin libraries unchanged.
All receipts under development cache/owned-blur-focus-rpc-source-one.
No installation/publication/GNOME acceptance. TD159 remains IN_PROGRESS.


Exact-manual observation refresh controlled RED at2026-10-19T07:37:28.945514+00:00:2PASS1FAIL,
expected failure on the first actual target observation after install;
changed/revoked/no-gesture negatives pass. Runtime change uses existing
reducer's current certificate getter and publisher, no new state or route.
Capture precedes invalidation; refresh requires known full prefix equality,
unchanged tail/epoch, collapsed end-of-field, current owner and live handoff.
Original expiry is reused and revalidated by the reducer. Prior unconditional
repeat-revocation test now proves changed-prefix revocation plus no revival.
Focused GREEN at2026-10-19T07:38:47.040662+00:00:3PASS0FAIL.
Receipts exact-manual-observation-red-source-one/RESULT.json and
exact-manual-observation-green-source-one/RESULT.json under development cache.
Native remains NOT_TESTED for these changed bytes; complete matrix unchanged.

Formatted focused GREEN3PASS0FAIL at2026-10-19T07:40:34.855394+00:00.
Getter invalidation has one production caller, the synchronous engine
observation revision advance; callback/output consumption runs under the
same engine mutation serialization. Concurrent reducer revocation/tail/
lineage changes are revalidated at the existing publisher. No second mutable
certificate store was added. Scoped source gates do not certify physical
Chrome readiness. Official hermetic gate is now running remotely.

First official hermetic gate at2026-10-19T07:42:51.245630UTC:
877PASS1FAIL/878 correctness,881 discovered, performance NOT_RUN. Existing
td159_fresh_focus_manual_source_cannot_revive_after_receipt_change_or_reset
catches overbroad source-engine refresh. Do not weaken this source protection.
Narrow to a receiver using existing sealed source handoff path, which transfer
retains while active_path and reducer owner move to the target. Source path
equal to current engine cannot refresh; current target still needs all
certificate/owner/epoch/full-observation/original-expiry checks. No new state.
The recorded failing whole-set gate is the RED evidence for this narrowing.

Receiver-only focused GREEN3PASS0FAIL at2026-10-19T07:44:42.322630UTC.
The sealed existing source path distinguishes the admitted receiver; original
source callback protection remains in the unchanged old test. Second official
hermetic/format gate now running. No native claim or installed changes.

Receiver-only official hermetic GREEN at2026-10-19T07:47:07.618129UTC:
878PASS0FAIL/878 correctness,881 discovered,343 isolated,535 bulk;
all3 performance tests PASS. Remote formatting check passed. The unchanged
source callback/reset protection is retained. Exact receipt is development
cache/exact-manual-observation-hermetic-source-two/RESULT.json. These source
results do not establish native acceptance or browser latency. Next is the
remote architecture graph gate and a pinned private build, followed by the
unchanged original browser320 and native112 protocols. Delivery routes,
installed binaries and desktop applications remain unchanged.

Remote architecture graph gate PASS at2026-10-19T07:48:48.667743UTC;
existing scripts/update-architecture-graph.sh completed successfully and all
six generated outputs were hash-verified on export. Receipt: development
cache/exact-manual-observation-architecture-source-one/RESULT.json. Runtime
change remains limited to receiver certificate refresh; no delivery change.
Pinned private release build is next; native acceptance remains NOT_TESTED.

Pinned private IME build completed at2026-10-19T07:52:50.314986+00:00:
SHA256 fbd4fd2ed5da81857d6c70e77f93a3daf6331b79aa92217399761db484704af4, bytes8466368.
Build receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/exact-manual-observation-final-build-source-one/RESULT.json;
receipt SHA256 8c6e34f8c96a33b6b5aab06055560c0a1e40ccc2bcd0f5f0296aed3d8de09588.
All878 source correctness and3 performance checks are bound to identical
Rust sources; generated architecture receipt-only delta has its own embedded
receipt test PASS. No installation. Browser320 kbee uses this exact binary;
native112 kbef must use the same bytes before a matching432 comparison.

Receiver-only exact-manual refresh original browser320 completed; independent
closure at2026-10-19T08:00:33.456117+00:00. Exact private IME
fbd4fd2ed5da81857d6c70e77f93a3daf6331b79aa92217399761db484704af4.
Firefox150PASS10FAIL0BLOCKED/160; Chrome142PASS18FAIL0BLOCKED/160;
browser total292PASS28FAIL0BLOCKED/320. Exactly one changed identity versus
510c: Chrome8 focus_return FAIL->PASS. Remaining319 statuses unchanged, all
320 identities and input/observer protocol scripts equal after phase-only
normalization. No native112 or GNOME acceptance from this browser component.
Confirmed successful DS latency: Firefox n200 median29.955ms p95176.665ms;
Chrome n185 median30.276ms p95172.633ms. Successful focus-return Firefox
n10 median162.632ms p95180.031ms, Chrome n9 median160.834ms p95180.299ms.
Space n50 each: Firefox median29.764ms p9533.471ms; Chrome median29.392ms
p9532.349ms. Clock remains evdev-write-return to confirmed target; failed
operations remain FAIL and are excluded from successful latency samples.
Full raw export SHA25655ffa73af5fca4682d6b464d23adabd650871646cc27d45d1b6a471b963cb5c5,
28586306bytes3292files1280raw448661347bytes. Closure SHA256
93fc2f374fc74bdebd4ba5c9ee6dec89eeb943565d227f600f4b07698a27ff1c; empty owned cgroup,
pinned processes gone, keys released, VT1 restored, seat stopped, temporary
policy absent, host IBus and KWin libraries unchanged. Evidence and complete
post-row comparison: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/exact-manual-observation-browser-source-one/COMPARISON.json.
Same-byte native112 kbef is prepared; no installation/publication.

Receiver-only refresh original native112 independently closed at 2026-10-19T08:08:52.185671+00:00.
GTK29PASS3FAIL0BLOCKED/32; Qt42PASS6FAIL0BLOCKED/48;
KWrite13PASS2FAIL1BLOCKED/16; Konsole3PASS10FAIL3BLOCKED/16.
All112 identities, statuses and phase-normalized input/observer protocol
scripts are unchanged versus510c. Same fbd4 IME bytes as browser320.
Combined432 at 2026-10-19T08:09:08.028376+00:00:379PASS49FAIL4BLOCKED,
previous378PASS50FAIL4BLOCKED; exactly Chrome8 focus_return FAIL->PASS.
Receipt: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/exact-manual-observation-matching-432-source-one.json
Native raw export SHA256 99b8ff39de4d1969856c56e0300128d7d3fa6f655a86078926ead2aca9cad9a9, 8813867bytes 1225files,
448 raw endpoint snapshots/126946779bytes; each member verified.
Native closure SHA256 c319524738a7ce9e8b7695437139c853ec3008803f7f6e349a9ffb6bbac168e0;
empty owned cgroup, pinned processes gone, keys released, VT1 restored,
owned seat stopped, temporary policy absent, host IBus/KWin bytes unchanged.
Export first deferred to an unrelated L3 heavy lease; no lease bypass or
process interruption. Before export, corrected a stale template IME hash and
required agreement with the separately pinned private override; no product
code, native inputs or verdict changed by this evidence-script correction.
Native successful DS latency: GTK n40 median28.241ms p95164.401ms;
Qt n60 median28.588ms p95138.485ms; KWrite n20 median30.078ms p95140.823ms.
Konsole has no successful DS latency sample. This is not an acceleration claim.
Scope remains private KDE diagnostic: upstream KWin qualification failures
and GNOME are not accepted, no installation/publication.
Next shared failure: all three Qt focus_return plans retain committed привет
with collapsed end caret after Double Shift. GTK Entry focus_return instead
stops before gesture because the seed is selected; those mechanisms remain
separate. Analyze the real Qt Reset/observation/gesture order before editing.


### TD159 owned-preedit Reset current-field admission — design at 2026-10-19T08:23:19.659920+00:00

Original native112 on the pinned fbd4fd2e IME confirms three Qt focus_return failures: RichTextEdit, PlainTextEdit and LineEdit retain actual `привет`, collapsed end caret and focus, but the recognized Double Shift is refused with context_authority. Actual Reset callbacks retire owned preedit; source inspection identifies a second broad revocation during its cleanup. This is distinct from GTK Entry selecting its seed before the gesture. Preserve existing cancellation: no old preedit or committed prefix may become a new field source. ADR `decisions/2026-10-19-owned-preedit-reset-manual-source.json` proposes only a new exact manual read after authenticated owned-preedit retirement, actual post-reset surrounding observation and explicit gesture. Two new semantic test functions are prepared; production code is unchanged and controlled RED is pending. Latest complete diagnostic stays379PASS/49FAIL/4BLOCKED; no source/native acceptance claimed for the proposal. Solo remote-only, no installation/publication or delivery-route change.

Owned-preedit Reset first RED attempt at 2026-10-19T08:24:35.046747+00:00: the positive test reached and failed the intended missing-fresh-admission assertion; the negative test also stopped on a detached callback transport reply (serial9203 before9204). Overall source-one is FAIL and is not accepted controlled RED. The fixture now drains each real detached key callback reply before Reset; no product code or expected behavior changed. Source-two is the next independent frozen run.

Owned-preedit Reset controlled RED at 2026-10-19T08:25:08.775874+00:00: source-two1PASS/1FAIL, exactly the required new-current-field manual-read assertion fails. Negative source safety test passes after fixture reply ordering correction. Minimal reducer/state/Reset-adapter implementation prepared at 2026-10-19T08:27:08.569439+00:00; no GREEN or physical acceptance claimed. Test source and output routes are unchanged after RED.

Owned-preedit Reset first implementation at 2026-10-19T08:28:20.797486+00:00: frozen green-source-two remains1PASS/1FAIL on the same intended positive assertion, all new negative checks pass. This is not GREEN and no build/native promotion occurred. Added bounded assertion diagnostics (old/current token, live status, reducer fresh flag, actual snapshot) to identify the first failed guard before further eligibility changes. The new path explicitly excludes existing owned Space/managed-commit/replay observations and pending manual/replay state; those keep their existing contracts.

Owned-preedit Reset fixture diagnosis at 2026-10-19T08:35:08.287755+00:00: green-source-three1PASS/1FAIL identifies hints2048 applied after typing, which correctly clears prior volatile preedit at the privacy boundary. Green-source-four1PASS/1FAIL stops before Reset because actual private input uses the committed route and emits CommitText; it cannot satisfy the owned-preedit-only prerequisite. These are recorded fixture failures, not runtime GREEN. Source-five keeps ordinary/repeated Reset positive cases, establishes private metadata before actual keys, asserts the real private commits/no-owned-preedit, and checks that this path cannot invent fresh owned-source admission. Privacy changes remain a separate negative guard; no privacy/delivery contract changed. Evidence: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-green-source-three/RESULT.json and /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-green-source-four/RESULT.json. Native remains NOT_TESTED for the proposal; latest complete432 stays379PASS49FAIL4BLOCKED.

Owned-preedit Reset focused GREEN at2026-10-19T08:36:29.866135+00:00: formatted frozen source-six2PASS0FAIL; source-five also2PASS0FAIL before formatting. Positive scenarios one/two actual Reset callbacks, new Unicode-prefixed text, no old prefix/preedit, no automatic authority. Negative scenarios include unobserved Reset, selection, interior caret, sensitive field, revoked owner, privacy change and actual private committed input without owned preedit. Source-six log SHA25642b508a94c74febd2471b77016e2ad401b0a9536659061e6b75b9e0bce98175d. Remote six-file format PASS at2026-10-19T08:35:26.316860+00:00. Official880correctness+3performance gate started; physical result NOT_TESTED. Receipts: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-green-source-six/RESULT.json and /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-format-source-one/RESULT.json.

Owned-preedit Reset complete source GREEN at 2026-10-19T08:39:14.269243+00:00:883 discovered,880 correctness/package executed PASS (345 isolated,535 bulk),3 performance PASS; no failures or selection change. Source-six frozen Rust and tooling closure unchanged; six-file remote rustfmt check PASS. Receipt: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-hermetic-source-one/RESULT.json; discovery SHA256138a02c2a8868db0dd09d0267d97d7b94b00397e4bc0bdc9d9beed6089967cde. Source authority delta is only eligibility for a new actual current-field manual observation after authenticated owned-preedit retirement; no old text authority, automatic authority or delivery-route change. Architecture refresh and immutable private build are next, native acceptance remains NOT_TESTED. Latest complete432 stays379PASS49FAIL4BLOCKED.


Owned-preedit Reset architecture/build qualification recorded at 2026-10-19T08:50:12.424214+00:00: remote architecture gate PASS at2026-10-19T08:40:40.266332+00:00, receipt development cache/owned-preedit-reset-manual-architecture-source-one/RESULT.json. Pinned private build at2026-10-19T08:44:37.890917+00:00: SHA2561c1641d4e61e3c7409f93c5dd0ba0525d6cc0e4f66a613ae267b37a8bce467ba,8469312bytes; receipt development cache/owned-preedit-reset-manual-final-build-source-one/RESULT.json,880 correctness/package and3 performance source tests bound to frozen Rust/tooling, embedded architecture receipt PASS.
Browser package source-one zero-key qualification failed59/60: prepare.py expected the ADR filename stem as its semantic id, whereas the pinned ADR id is TD159-owned-preedit-reset-current-manual-source. Binary, tests and source counts were correct. Preserve this failure; no keys were sent for source-one. Immutable source-two corrects only the expected semantic id; pinned binary/source/ADR checks remain. All60 controls PASS and both intentional negative controls fail as expected. All eight input/observer protocol scripts exactly equal previous browser320 after phase-only normalization. Original browser320 kbeg is now running on the new bytes; native112 kbeh follows. No physical result yet for this proposal; latest complete matching432 remains379PASS49FAIL4BLOCKED. No installation/publication or delivery-route change.


Owned-preedit Reset original browser320 independently closed at 2026-10-19T08:56:29.418911+00:00: pinned IME1c1641d4e61e3c7409f93c5dd0ba0525d6cc0e4f66a613ae267b37a8bce467ba, Firefox149PASS11FAIL0BLOCKED/160, Chrome142PASS18FAIL0BLOCKED/160; total291PASS29FAIL0BLOCKED/320. Exact320 identity set and eight phase-normalized input/observer scripts equal fbd4 baseline. Exactly one changed identity: Firefox2 moved_boundary PASS->FAIL, actual `должн ыбыть ` remains instead of `должны быть `. Remaining319 statuses unchanged. Candidate is found and authorized; captured trace reaches active_pair_waiting_committed_snapshot and then a Reset. This is a first-failed-transition lead, not yet proof that the new owned-source path caused the failure; bounded producer completeness remains UNKNOWN. Do not accept the proposal with this browser regression or hide it by repeating until PASS.
Full verified export SHA256a333c0c19c18394b17c0db618df05bf4af4e95325f03b88a27cc5e80fdaed40a,29140833bytes3292files1280raw448607617bytes; closure verifies empty cgroup, pinned processes gone, keys released, VT1 restored, owned seat stopped, temporary policy absent and unchanged host IBus/KWin bytes. Receipt: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-browser-source-two/COMPARISON.json. Successful DS: Firefox n200 median29.727ms p95174.631ms; Chrome n185 median30.217ms p95173.488ms, evdev-write-return to confirmed target; failed operations remain in counts and this is not an acceleration claim. Native112 kbeh now runs the same pinned bytes after76 protocol controls PASS and both controlled negatives. No matching432 claim yet; GNOME and upstream KDE qualification remain outside acceptance.


2026-10-19T09:06:46.955350+00:00 TD159 owned-preedit Reset proposal REJECTED at complete physical432:378PASS50FAIL4BLOCKED vs379/49/4, all three Qt focus_return unchanged FAIL, Firefox2 moved_boundary PASS->FAIL. Source880+3 and architecture PASS do not establish physical acceptance. Matching receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-manual-matching-432-source-one.json. Actual Qt order is surrounding->Reset->surrounding->Reset->gesture with snapshot absent; source tests covered final-Reset->surrounding instead. Next causal test must reproduce actual ordering before considering one existing pending-manual fresh read. No delivery-route change, install or publication.


TD159 same-gesture fresh-read experiment: controlled source RED2026-10-19T09:09:46.055655+00:00 2PASS1FAIL confirms Qt surrounding/Reset/surrounding/Reset/gesture has fresh admission but no snapshot. New read uses existing pending700ms continuation. First implementation2026-10-19T09:14:28.698446+00:00 3PASS1FAIL at privacy cancellation; second2026-10-19T09:17:09.813213+00:00 3PASS1FAIL at expiry cancellation. Repair spends existing fresh admission before cancelling pending read, adds nine cancellation gaps plus no-renewal polls. Receipts development cache/browser-final-fixes-20261018/owned-preedit-reset-read-{red-source-one,green-source-one,green-source-two}/RESULT.json. Owner docs/architecture/firefox-input-stability-2026-10-05.md; decision2026-10-19-fresh-manual-read-same-gesture.json. Native NOT_TESTED for this source; last complete432 remains378PASS50FAIL4BLOCKED, rejected. Runtime authority changed, delivery routes unchanged.


TD159 fresh-read focused GREEN at2026-10-19T09:20:46.454849+00:00:4PASS0FAIL, exact four identities; nine cancellation gaps including callback expiry and RPC expiry plus later-poll no-renewal. Controlled RED remains2PASS1FAIL. Exactly one fresh actual read, different post-Reset word accepted only via same-gesture existing exact-tail handoff; no callback-local Delete/Commit. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-read-green-source-three/RESULT.json. Full hermetic source, graph, private build and physical clients pending; no installation/publication or delivery-route change.


TD159 same-gesture fresh read full hermetic source gate at2026-10-19T09:23:15.969740+00:00:882PASS0FAIL correctness/package across885 discovered identities (535 bulk and347 process-isolated),3performancePASS. Official discovery and hermetic executor over frozen Rust/tooling closure; no ignored test substitution. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-read-hermetic-source-one/RESULT.json. All nine cancellation gaps and actual Qt callback/Reset ordering retained. Graph/private build/physical acceptance pending; this does not improve the latest complete432378PASS50FAIL4BLOCKED. Delivery routes unchanged; no installation/publication.


TD159 same-gesture fresh-read architecture gate at2026-10-19T09:24:30.507765+00:00:PASS; graph refreshed remotely with existing AST-only gate, all owning/callsite/delivery checks retained. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-read-architecture-source-one/RESULT.json. Prior full source882+3PASS; next immutable private IME build and matching physical clients. No new input/output owner, timeout, fallback, client bypass, installation or publication. Firefox2 pair-space trace independently re-read under exact report and endpoint SHA pins: selected correction awaits committed snapshot then Reset9511 rejects rereceipt for missing predecessor/post-reset token. Endpoints PREFIX_CHANGED; producer/interval completeness UNKNOWN. This positive event sequence is a lead, not proof that the current manual-read change caused or fixes the pair regression.


TD159 same-gesture fresh-read private build at2026-10-19T09:28:28.359252+00:00: IME SHA256a46dd831f94f29d244671f64096ebe1a0e04ae2663fca442f9137814fa547adc,8472256bytes; source882correctness/package+3performancePASS, graphPASS, embedded architecture receipt testPASS. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-read-final-build-source-one/RESULT.json. Frozen identical Rust/test tooling proof reused except refreshed generated architecture receipt JSON; all source hashes checked before/after. Scope: private diagnostic build only; native NOT_TESTED, latest complete432 unchanged378PASS50FAIL4BLOCKED. No installation, publication or delivery-route change. Next browser320 kbei then native112 kbej with original input scripts.

TD159 same-gesture fresh-read complete physical milestone at2026-10-19T09:40:35.346737+00:00: matching a46dd831 IME browser320+native112 gives380PASS48FAIL4BLOCKED/432 versus fbd4 baseline379PASS49FAIL4BLOCKED. Two recovered identities: Qt5 LineEdit/PlainTextEdit focus_return. Qt5 RichTextEdit focus_return remains FAIL. New Chrome2 moved_boundary FAIL: original12 characters plus corrected12 remain in the client; actual surrounding24 does not satisfy exact expected final12 and verifier stays pending_stale_observation. This is a distinct physical outcome from the earlier Firefox2 Reset/unchanged-text failure; do not recycle that hypothesis as a cause of duplication. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/owned-preedit-reset-read-matching-432-source-one.json. Original identities/protocol scripts/cadences/deadlines retained; independent closures and export hashes verified. Verdict PARTIAL_NATIVE_IMPROVEMENT_NOT_ACCEPTED, no installation/publication or delivery-route change. Next: exact RichTextEdit positive trace and Chrome deletion-versus-insertion causal boundary. Do not undo the two observed Qt recoveries merely to make browser counts look better; require a minimal reproducer before the next runtime change.


TD159 IBus Reset delivery-cache controlled RED at2026-10-19T09:47:26.776988+00:00:9PASS3FAIL; original eight upstream cases pass, failures exactly9/10/12 prove equal actual tuple suppressed after Reset, stale delivery cache survives repeated Reset, and invalidation is needed per engine. Actual macro-generated Reset body executes; no second reset implementation. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/ibus-reset-surrounding-red-source-one/RESULT.json. Qt RichTextEdit actual read queues then cancels after about711ms; proxy-cache source defect is proved, physical causality still a hypothesis. New explicit decision 2026-10-19-ibus-reset-surrounding-delivery-cache.json limits change to cache invalidation before existing Reset, with no cached replay or Lay source authority. Next final-control RED/lifetime then GREEN/private isolated dependency build, unchanged Lay a46dd831 bytes and original physical protocol. No installation/publication or delivery-route change.


TD159 IBus Reset cache RED/GREEN and private dependency build at2026-10-19T09:50:28.580211+00:00: baseline final controls9PASS3FAIL(cases9/10/12) and actual GObject lifetime FAIL as expected; candidate12PASS0FAIL and actual GObject lifetime PASS under fatal GLib warnings. Extracted actual Reset body retires only this proxy's delivery-cache object, forwards the existing Reset, and never publishes cached text. Source SHA baseline2958803ac0d121c82be85487578569b713cf5d4d05aa4b4c28019861b8ae9c57 -> candidatec6a87f20baecc9e20a8e204ec444f47c4ff0d1d8df69629394eda150dcbecde4. New private ibus-daemon SHA0b907f7c969c6621c667a613ef0c5ad0b4cb0ecc74a7e62caeef775afab98af7,662528bytes; only prefix/bin/ibus-daemon changed, panel remains46a335becaa4ed35fc217adebd2fd206ea5dda4af8abd1a06f60136dac7e3a23. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/ibus-reset-surrounding-build-request-source-one/BUILD.json. Source PASS is not physical acceptance: Qt RichTextEdit causality remains a hypothesis, latest complete432 remains380PASS48FAIL4BLOCKED. Next unchanged Lay a46dd831 and native112 identities/cadences/deadlines with only this new private IBus dependency, then matching browser320. No installation/publication, cached snapshot authority, delivery-route change or host IBus restart.


TD159 Reset-cache original native112 physically complete at2026-10-19T09:58:18.948843+00:00: unchanged a46dd831 IME plus private IBus0b907f7c gives90PASS18FAIL4BLOCKED/112 versus same-IME previous89/19/4. Only changed identity Qt5 RichTextEdit focus_return FAIL->PASS; actual committed native text changes привет->ghbdtn, final caret6/no selection/no preedit. All original112 identities and eight phase-normalized actor/observer protocol scripts match. Independent closure checks pinned processes/cgroup gone, no held keys, owned seat/policy removed, VT1 restored, host libraries unchanged; loaded private IBus build/hash explicitly bound. Export4de89305b8205baf95290c477e3108728af3d271df0127abb2004a900c7eba09,8500318bytes,1227files,448raw snapshots127403307bytes; archive and every member verified. Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/ibus-reset-surrounding-native-source-one/COMPARISON.json. Scope: one native112 pass, source-proved reset-cache defect and observed single-field recovery. Passing RichTextEdit IME endpoints remain unchanged with producer/interval completeness UNKNOWN; no inferred callback sequence or absence. Qt successful measured DS n60 p50=28.88ms/p95=137.89ms; focus-return n3 p50=141.06ms/p95=141.44ms, newly recovered RichTextEdit137.72ms; not all-case latency or acceleration proof. Browser320 with same dependency pending, so latest complete matched432 remains previous380/48/4 and must not be mixed with this native112. No installation/publication or delivery-route/source-authority change.


TD159 IBus Reset-cache full matching physical432 completed and independently
compared at2026-10-19T10:08:39.449724+00:00:382PASS46FAIL4BLOCKED/432 versus
same-Lay previous380/48/4. Firefox150PASS10FAIL/160; Chrome142PASS18FAIL/160;
browser292PASS28FAIL/320; native90PASS18FAIL4BLOCKED/112. Exactly two changed
identities, both FAIL->PASS: Qt5 RichTextEdit focus_return and Chrome field2
moved_boundary. Remaining430 statuses are unchanged. Chrome2 actual committed
text is now "должны быть " caret12/no selection, replacing the prior duplicate
"должн ыбыть должны быть " caret24. This observed recovery does not establish
the old client's precise DeleteSurroundingText processing sequence.

Only private IBus daemon0b907f7c969c6621c667a613ef0c5ad0b4cb0ecc74a7e62caeef775afab98af7
changed; Lay IME remains a46dd831f94f29d244671f64096ebe1a0e04ae2663fca442f9137814fa547adc.
The derived join verifies complete Lay/IBus/KWin/KWayland dependency bundles
match between browser320 and native112, and between their previous baselines.
All original432 identities and eight phase-normalized input/observer scripts
are unchanged. Independent closures verify no held keys, stopped owned seat,
empty cgroups, pinned processes gone, removed temporary policy and unchanged
host libraries. Browser export SHA256
37fceb052de575197fc2de14c11ff3c95fe3b7696b8ca8b0112611acb48e6a3a,
28340016bytes3294files1280raw snapshots448631347bytes. Archive and every member
are verified. Native export remains
4de89305b8205baf95290c477e3108728af3d271df0127abb2004a900c7eba09.

Successful native Double Shift samples: Firefox n200 p50=30.091ms/p95=176.217ms;
Chrome n185 p50=30.075ms/p95=174.198ms. Successful Space n50 per browser:
Firefox29.257/32.028ms and Chrome29.645/31.691ms p50/p95. Failed operations
remain FAIL and are excluded from successful latency samples; no acceleration
or all-case-latency claim. Qt successful DS n60 p50=28.877ms/p95=137.891ms.

Exact join receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/ibus-reset-surrounding-matching-432-source-one.json; SHA256 32c67640fd0d27a9d80cc9d5a4c410729f48cbebc839c83cf39d18bd0287807d.
Component comparisons are ibus-reset-surrounding-browser-source-one/COMPARISON.json
and ibus-reset-surrounding-native-source-one/COMPARISON.json under the same
development-cache root. Verdict PHYSICAL_IMPROVEMENT_NOT_ACCEPTED: remaining
FAIL/BLOCKED and private KWin qualification gaps, GNOME NOT_TESTED. Passing Qt
trace producer/interval completeness remains UNKNOWN; no inferred missing
events, callback causality or focus theft. No installation, publication,
host IBus restart, cached snapshot authority or IME delivery-route change.
Next investigate the largest shared remaining class: selected-text conversion
(26 explicit selection FAIL identities; GTK Entry focus-return additionally
ends with a selected range). Preserve first-failed-transition evidence before
editing and keep selection authority distinct from collapsed-word authority.


Reset-cache remote AST-only architecture gate PASS at2026-10-19T10:11:15.933426+00:00; original scripts/update-architecture-graph.sh (including graphify update) returned0. All six generated outputs and export archive were hash-verified before copying back; runtime sources unchanged except generated graph receipt. Exact receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/ibus-reset-surrounding-architecture-source-one/RESULT.json; SHA256 983d275226f6fe084ab4cb0c594eb02a5a32761a5ba97fb734003ffc39c8fbca. This source/document gate does not expand physical acceptance or certify a new build. Latest matching432 remains382PASS46FAIL4BLOCKED. Next selected-range diagnostics show positive IME RPC context_authority refusal with manual_toggle_allowed=false/manual_refresh_allowed=false in Qt, Firefox and Chrome; first source admission condition remains to be identified. No installation or delivery-route change.


TD159 Chrome Search four-cell passive text-reader diagnosis, independently
closed at2026-10-19T10:35:56.651714+00:00. Firefox2 roundtrip/short PASS;
Chrome2 roundtrip/short FAIL before Double Shift. Same a46dd831 Lay plus
0b907f7c private IBus and the complete kbel dependency bundle; no runtime or
input-route change. Remote60 canonical source controls and4 actual observer,
error/bounds and entrypoint-wiring tests PASS. Canonical320 actor/controller
and their guards are retained; adjacent four-cell diagnostic wraps state(),
returns the original object unchanged and adds bounded sequential reads only.

Chrome CharacterCount5/1 and caret6/2; count-bounded, count-plus-one and
end-minus-one all return "приве"/"д". Firefox equivalents are full6/2.
This falsifies the narrow hypothesis that merely extending the GetText read
boundary repairs the observation. Positive Chrome Wayland client log entries
contain complete preedit_string("привет",12,12) and ("да",4,4), so full
composition text reaches that endpoint. DOM/rendered equality and precise
Chrome accessibility/composition transition remain UNKNOWN. Next compare the
actual DOM value and current composition without changing Lay delivery.

The preceding kben partial320 attempt was stopped after observing that the
probe had been added to a helper not executed by the actual actor. That run
contains no useful probe samples and is not promoted or silently retried as a
matrix. Independent aborted closure verifies empty cgroup, no held keys,
owned seat/policy removed, VT1 and unchanged host libraries. Its export hash
is a5bdc9fc98c8a11cc08a170bf87fce894d4128e0e80f609464fb850db3cecab8.

Four-cell exact receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/search-text-reader-four-cells-source-one/DIAGNOSIS.json,
SHA256 d9da90461c1a36c0accf374fdbf119d06f4c11883943bcc1749385b622b97a8c.
Archive75f7cf84300a6f05ec0af8a179c6e0f7fe72103f71dc5feb9e18e8e72b5c0e62,
345455bytes138files16raw snapshots1940780bytes, every member verified.
Independent closure includes pinned processes gone, no held keys, stopped
owned seat, VT1 restored and host libraries unchanged. Scope4cells/428NOT_TESTED;
latest matching complete432 stays382PASS46FAIL4BLOCKED, browser292/28/0/320.
No Lay build, installation, publication, host IBus restart or authority change.


TD159 Search DOM/AX separation, closed2026-10-19T10:53:09.429600+00:00.
Owner: docs/architecture/firefox-input-stability-2026-10-05.md, same heading.
kbes adjacent four-cell Chrome diagnostic2PASS2FAIL/428NOT_TESTED. Search AX
truncates final character and reports caret beyond length; post-verdict DOM
contains full text and collapsed end caret. Ordinary input agrees and passes
both Double Shift directions/probes. Sequential45-55ms observations do not
prove an atomic AX/DOM mismatch or precise Chromium root cause. Search gesture
NOT REACHED. Do not add Lay output, extend read boundary, rename old FAIL or
promote DOM to runtime authority. Next qualify a separately versioned shared
read-only observer and its negative controls; original native keys unchanged.
Exact cache receipt search-dom-reader-four-cells-source-five/DIAGNOSIS.json,
SHA25628c561c4508c8735721026f64d9ac18c8fe85beaa0f86ac0f37c3c68373ad44a;
verified archive1a9a2f76e80ac8439a92570ee6a752de4cb830dd69c46a426dd9d08c25c4be41.
Independent closure complete. Full432 remains382PASS46FAIL4BLOCKED. No Lay
build, installation, host IBus restart, delivery-route or authority change.


TD159 fixed client-text observer qualification, closed2026-10-19T11:15:36.909223+00:00.
Owner: docs/architecture/firefox-input-stability-2026-10-05.md, same heading.
Test-only preselected read-only DOM observer: 92 source checks PASS, four fixed
Chrome ordinary/Search native cases PASS, eight Double Shift gestures with
next-letter/Backspace checks. 428 NOT_TESTED; no old FAIL reclassification.
Exact receipt client-text-observer-four-cells-source-two/DIAGNOSIS.json,
SHA256 7a041a5935478d5834dfcea0c9a91a339f960513443460ea4103c21d67aca17c; archive 019341e72d268289a28d306bd1abbaaabc50ab8d3e48dcec3442129467181ed2.
Initial source-wrapper miscount and kbet zero-key predecessor-status abort
preserved; corrected actual closure guard has negative controls. kbeu independently
closed, bytes unchanged. Full432 stays382PASS46FAIL4BLOCKED. DOM-observation
latency includes reader overhead and is not comparable to prior native timings.
Next separately versioned full affected scope; selection/terminal defects remain.
No runtime authority, delivery route, installation, restart or publication change.


TD159 full browser observer qualification, closed2026-10-19T11:29:26.292355+00:00.
Owner: docs/architecture/firefox-input-stability-2026-10-05.md:10191.
Same320 native identities: Firefox150/10/0, Chrome150/10/0; total300PASS20FAIL0BLOCKED.
Eight Search reader failures resolved by new preselected observation; other312
verdicts unchanged. All20 remaining failures have actual full selected ranges.
96 source controls PASS. Runtime bytes/routes/authority unchanged, no install.
Receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/native-client-observer-browser-source-one/DIAGNOSIS.json;
SHA2560f9c19b93047012124b353e8380d354b145c02388db6db44f652b021d9fcbe8f. Verified archive2c29957ba2749fccf3c7e857c076f7cef0089f2223be2f657049234183d90e80;
independent closure complete. Native112 not rerun; GNOME NOT_TESTED.
Successful-only latency split by reader; DOM overhead is not runtime latency.
Next KWrite post-gate adapter/pair-scope contract and selected-range authority;
existing raw snapshots prove candidate eligible but final decision absent,
not a missing Space or proven focus theft. No safety/verifier bypass.

TD159 KWrite pair-source causal red:2026-10-19T11:44:13.139026+00:00;1PASS/3FAIL through actual client-observation ingress. See docs/architecture/firefox-input-stability-2026-10-05.md and decision2026-10-19-owned-space-pair-actual-rereceipt.json. Existing pair proof carry selected; green/native pending; output routes and verifier retained. Exact receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/kwrite-pair-prefix-repro-source-three/RESULT.json.

TD159 KWrite full source and private build2026-10-19T11:55:15.439987+00:00: official IME886/886 and performance3/3 PASS; graph, embedded architecture receipt and format PASS; private IME ff544e707102459d6af7d43e26d3e57c6294b2e0134402d9877071bacebcf8dc; native NOT_TESTED. Owner docs/architecture/firefox-input-stability-2026-10-05.md; receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/kwrite-pair-prefix-final-build-source-one/RESULT.json. Delivery routes/install unchanged.

TD159 KWrite physical native112 closed2026-10-19T12:00:09.731702+00:00:
91PASS17FAIL4BLOCKED/112 on ff544e707102459d6af7d43e26d3e57c6294b2e0134402d9877071bacebcf8dc.
Only KWrite/moved_boundary changes FAIL->PASS;111 other verdicts unchanged.
KWrite14/1/1, actual target "должны быть ", Space30.692999ms one successful
observer-inclusive sample. All1227 archive members hash-verified; closure
ad64a52b68a394fb170ddbe3615a66d325b1f7724d26cc43a4e97d0085834147.
Exact receipt /home/ubu/.cache/lay/development/browser-final-fixes-20261018/kwrite-pair-prefix-native-comparison-source-one.json.
Owner docs/architecture/firefox-input-stability-2026-10-05.md, same milestone.
Same-candidate browser320 pending; historical300/20/0 is not new432 acceptance.
Source-one fixture mismatch failed before input; source-two same76 controls
PASS with correctly pinned frozen new-build metadata. No install/routes change.

TD159 changed-pair browser320 closed2026-10-19T12:13:38.046328+00:00:
Firefox149/11/0, Chrome150/10/0;299PASS21FAIL0BLOCKED/320. Only
Firefox/6/moved_boundary changes PASS->FAIL. Same-pinned native112 gives
matching432=390PASS38FAIL4BLOCKED. Candidate NOT_PROMOTED; KWrite one gain
offset by Firefox one loss. Receipt
/home/ubu/.cache/lay/development/browser-final-fixes-20261018/kwrite-pair-prefix-browser-comparison-source-one.json.
Owner docs/architecture/firefox-input-stability-2026-10-05.md, changed-pair
closed432 entry. Actual client D-Bus SetSurroundingText already contains
full12-scalar source with cursor11/anchor11; Lay preserves and refuses this
tuple. Old successful event recovered in next trace snapshot shows12/12.
Intermediate GTK observation ordering is a hypothesis; no cursor synthesis,
contradiction-retention bypass, new runtime route or installation authorized.

TD159 Gecko diagnostic closed2026-10-19T12:32:52.182390+00:00:
Firefox6 original16=15PASS1FAIL, moved_boundary PASS, diagnostic only.
Actual GTK module1.5.26-4/private libibus1.5.34 pinned separately.
Gecko log positively measures cursor12/text11 immediately after empty
composition end then noncomposing commit; existing selection retry supplies12/12.
Failed full12/cursor11 Gecko notification order remains unknown. No regrade,
authority/output-route/install change. Owner firefox-input-stability document,
bounded Gecko diagnostic entry; cache firefox-gtk-ordering-diagnostic-source-one/evidence.

TD159 next bounded hypothesis: finish existing visible active composition with
CommitText before retiring presentation; record five production-entrypoint
red/green controls including postcommit clear errors and unchanged atomic
effects. Baseline private ff544e70 matching432390/38/4 NOT_PROMOTED.
Decision2026-10-19-active-composition-commit-retirement-order.json records
alternatives and consequences. Native/source proof pending; no cursor
synthesis, pair-proof retention bypass, new owner/timer/query/route/install.


### TD159 commit-order controlled red/green; remaining repair scope

2026-10-19: active-composition output experiment detected original order in
4/5 controls (1PASS4FAIL), then passed5/5 after a local same-route output-order
change. Exact receipts `active-commit-order-{red,green}-source-one/RESULT.json`
under `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/`.
Commit failure retains original composition; postcommit clear failures retire
the sent buffer and retry presentation only. Native benefit remains NOT_TESTED.
User defers26 selected-text failures; keep them FAIL, repair remaining12
(Firefox1, GTKfocus1, Konsole10); BLOCKED4 separate. No installation/promotion.


### 2026-10-19 — accepted publication boundary for TD159

Recorded at 2026-10-19T13:27:26.885956+00:00. Both final native components are independently
closed with the same candidate:391PASS37FAIL4BLOCKED/432, no untested rows.
Firefox field6/moved_boundary recovers after commit-before-presentation
retirement; no other row changes. Original26 selected-text FAIL are retained
and deferred; GTK focus-return1, Konsole10 and four BLOCKED remain limitations.
The user accepted this result and requested publication as1.0.91, updating later
through the menu. Repair and verification stop at that acceptance boundary.
No additional code change, check, build, native input, installation or restart
is authorized by publication. Current delta is version/release/evidence metadata.
Private KDE dependencies remain a qualification limit; fresh GNOME NOT_TESTED.
Exact receipts, closure hashes and successful-operation latency are in
`tech_debt/evidence/td159-accepted-native-432-20261019.json` and the latest owning
input-stability document entry. Existing historical red/green receipts remain.


### 2026-10-19 — stock KDE cold bootstrap, actual first refusal

User reports no hint, Tab or Double Shift on stock KDE. Preserve accepted
private-dependency receipts without applying their PASS counts to stock KDE.
The first corrected wire fixture exposes descriptor misclassification; after
its repair, independent bus capture exposes bootstrap Unset without a later
same-name signal. New hypothesis: confirm actual profile once during the
existing acquisition, before its marker and within its deadline. Controlled
real-zbus RED reproduces the missing read; five new source checks pass, actual
client verdict pending. Details, incorrect worker-count receipt and next proof
are owned by the latest stock-KDE section of the input-stability document.
No local GNOME installation, global IBus restart, identity or route migration.

### 2026-10-19 — stock-client request diagnostic corrected

Same-name bootstrap passed 898 selected IME checks but actual owned Qt/GTK
suggestion and Tab remained FAIL. The external direct Engine.Enable A/B is
invalid as a Ready-path experiment: the foreign callback cancelled the
authenticated observer. Preserve that refusal; do not relax sender binding.
Next bounded experiment uses the existing current-owner post-Ready publisher
to request actual surrounding text once, never a timer or synthetic snapshot.
Record its RED/GREEN and client verdict in the owning input-stability document.
The separate Plasma Qt.labs.platform import error was repaired by installing
the missing Qt5 QML module; offscreen component creation passed. It is not
hint/Tab or native browser acceptance. Exact receipts and recovery scope are
in the owning document's stock-KDE follow-up entry.

### 2026-10-19 — stock Qt/GTK visible hint and Tab, diagnostic verdict corrected

`stock-ready-v6-screen-acceptance-20261019.json` under the same local evidence
root binds current candidate bytes and independently inspected screenshots.
One owned Qt field and one owned GTK field on private stock KDE `:71` show
`при` with a gray auxiliary popup `вет`; Tab yields exactly `привет ` and
the ordinary Space control passes. Tab-to-client samples: Qt 4.5 ms, GTK
2.5 ms, one each; no hint-latency or p95 claim.

The first shared diagnostic defect was observation: legacy suggestions use
the existing auxiliary publisher, so empty widget preedit is not absent
panel display. Preserve v4/v5/v6 raw receipts. Other corrected probe defects
were rejection of an owned GTK focus child and a Qt snapshot preceding the
asynchronous Tab commit. The earlier empty run was independently blocked
by a verified IBus popup keyboard grab. These corrections grant no context,
edit authority or production delivery route.

Source remains four focused plus 902 selected IME PASS on exact candidate
`ed48bcf70cda5b0c3059263562578957bf295457b2863c8b40189ddf09e54743`.
Full stock browser/physical Double Shift acceptance remains NOT_TESTED.
Cold-start self-SIGABRT on child 405181 remains OPEN; surviving normal child
407179 is not killed to manufacture another run. The owning input-stability
document records traces, screen hashes, measured scope and next work.


### 2026-10-20 local date — pending literal preedit, controlled Ready race

Measured native baseline: owned stock-KDE Kitty v4 consumed physical `при`
then committed `ритм ` after Tab. Candidate was
`ed48bcf70cda5b0c3059263562578957bf295457b2863c8b40189ddf09e54743`.
The first letter existed in visible legacy preedit before SourceFree Ready;
installation reset it. One 1.469275 ms Tab-to-child sample is for the wrong
result and is not accepted performance evidence.

The intermediate patch passed eight focused and 910 selected isolated IME
checks (`activation-preedit-green-source-three/RESULT.json`) but remained
unaccepted: independent review found a receive-order race. Two real adapter
rendezvous tests then failed on that patch with controlled ordering, without
sleeps (`activation-preedit-red-source-race-one/RESULT.json`). The correction
captures immutable Native acquisition identity in typed PendingLiteral ingress
and publishes it under the existing reducer->stamps lock order. Only that
exact non-authoritative stamp can survive owner replacement within the same
live connection; key and lifecycle epoch checks are unchanged. Literal
completion never calls settle(None) to revoke a successor. SourceFree scope
remains UnknownStart; no new edit/input authority or delivery executor exists.
See decision `decisions/2026-10-20-native-pending-literal-preedit.json`.

Ten focused controls PASS in the final candidate's FOCUSED.log; its official
isolated IME gate/build is RUNNING in
`activation-preedit-green-source-race-two`. Native verification of those bytes
is NOT_TESTED. Preserve both earlier fixture failures as fixture evidence.
Evidence root: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018`.
A separate old-Kitty launch prerequisite (`GLFW_IM_MODULE=ibus`) was added only
to the owned diagnostic child; the user's existing Kitty and text remain
untouched. The independent cold-start SIGABRT and full stock browser matrix
remain open/NOT_TESTED respectively.

Harness2 task `20261019T210733Z-1565f93b`, lay2/gpt-6.1-sol/xhigh, completed
with status/core_status ok, eight calls and no failures/fallbacks. All 12 frozen
input pins and output/report hashes are independently checked in
`harness2-lay2-kitty-review-20261020/acceptance.json`. Its diagnosis is bounded
static evidence; the input predates this patch, and no speed/token benefit or
experience-library growth is demonstrated.


### 2026-10-20 local date — warm ordinary FocusIn before context reply

The earlier ten-case source gate is complete: 10 focused and 912 selected
isolated IME checks passed, release SHA-256
`6687b7f4ff486f21a364f68cb87c0170994362557d855b63206400109f7542cb`.
However, owned Kitty v5 on those exact bytes still LOST the initial `п`
from physical `при`, showed `ри` with auxiliary `тм`, and Tab committed
`ритм `. Retain this native FAIL and wrong-result timing; it is not a green
client receipt. See `kitty-native-v5-screen-acceptance-20261020.json` and
`kitty-native-diagnostic-v5-20261020-trace-delta.json` under the evidence root.

The omitted transition is a warm FocusOut/FocusIn on the same engine path.
The reducer retains the sealed source owner while its tentative Transfer
awaits the target identity. Ordinary FocusIn uses CompatibilityProperty;
when the CurrentInputContext reply names a different context, the canonical
reducer converts that exact request/nonce to SourceFree and advances the
lifecycle once. The earlier receipt checked only ownerless Native SourceFree,
so the first target letter was stamped as an old-owner key and then cleared.

The pending-target receipt now precedes the retained-owner branch for legacy
possible-mutation callbacks. It binds the exact request, nonce, target, origin
and optional context hint. For a tentative Transfer it expects the single
canonical lifecycle increment, and preservation STILL requires a current
SourceFree grant for the identical Ready request. Other revocations remove
or replace that identity. Transfer grants, reset, sensitive/unsupported input,
focus replacement and unproved preedit do not qualify. Shift retains its
existing path. Output owners, delivery routes and edit authority are unchanged.

`activation-preedit-red-source-race-three/FOCUSED.log` contains ONE valid warm
CompatibilityProperty lost-letter RED plus ONE fixture error: the new Native
FocusInId fixture expected a Get although that route already has its context
and emits a Barrier. Do not describe both failures as lost-letter proof.
`activation-preedit-green-source-race-three/RESULT.json` passed 12/13 and
retained that same fixture error. The fixture now holds the actual Native
marker; ordinary FocusIn continues to hold its real property reply. The new
13-case gate and official isolated IME/build are complete in
`activation-preedit-green-source-race-four/RESULT.json`: 13 focused PASS,
915/915 selected IME PASS; 918 discovered, three performance exclusions.
Release SHA-256 is
`955fdd5070bb83a1eec30ccf6d875bfff2e5c4b7faa6abe7dd1cfad09e8bd134`.

Normal private IBus factory activation runs those bytes as child 746568 of
3700659. A backup of its predecessor was verified; no global IBus/Plasma
restart, local-desktop installation, delivery-route or authority change occurred.
Owned Kitty v6 now shows all of `при` and gray auxiliary `вет`; physical Tab
produces exactly one `привет ` commit. The trace places PendingLiteral ingress
before SourceFree Ready. Independent source/screen/client acceptance is in
`kitty-native-v6-screen-acceptance-20261020.json`, with the raw v6 diagnostic
and PNG retained. Observed Tab-to-commit time: 1.200848 ms, one sample only.

Owned Qt and GTK on the identical bytes show `при` and gray auxiliary `вет`;
Tab and the separate clean Space control produce actual `привет ` in both
fields. `stock-ready-preedit-v1-screen-acceptance-20261020.json` checks both
screenshots and actual field events. Qt Tab time is 4.9 ms, GTK 3.1 ms,
one sample each. No median, p95 or hint-latency claim follows. The raw reader
only checks preedit, so it retains BLOCKED for auxiliary hints; the independent
screen receipt supplies the missing observation without rewriting raw evidence.
Source/debug settings and prior focus were restored. User Kitty/text remain
unchanged; GLFW_IM_MODULE=ibus was set only for the owned Kitty child.
Full stock browser matrix and physical Double Shift are NOT_TESTED for these
bytes; the separate historical cold-start self-SIGABRT remains OPEN.

At the user's explicit request, an additional real Harness2 review completed:
`20261019T215217Z-9876d10b`, project lay2, gpt-6.1-sol/xhigh. Status and core
status are ok; all eight calls succeeded, with zero failed calls or fallback
stages. The eight frozen input pins (94,528 bytes) remained intact. Selected
c1 review is 7/10: no demonstrated blocker, with significant integration
evidence missing from its excerpts. Independent acceptance is recorded in
`harness2-lay2-warm-preedit-review-20261020/acceptance.json`, binding report,
review and owner checks. The owner checked the omitted outer publication guard,
reducer lock, Ready replace_owner and actual observer-driven rendezvous tests;
the source gate and physical-client receipts supply their own separate proof.
The snapshot predates the Native fixture correction and incorrectly calls both
old failures semantic RED; acceptance explicitly corrects that premise. Inputs
were not rewritten. Library entries remain zero; acceleration and token savings
are unproven. Full stock browser/physical manual-transfer coverage and mixed
CompatibilityProperty-to-Native enrichment after early literal input were not
exercised by this bounded repair. No additional runtime change follows from
an excerpt omission or review score.

Guarded source-graph refresh PASS at 2026-10-19T22:06:15Z:
`activation-preedit-architecture-source-one/RESULT.json`. All six installed
graph artifacts match the receipt; 730 non-generated source pins still match
the source gate. This later evidence-only note changes no executable source
and establishes no additional runtime or native acceptance.

### 2026-10-20 — short Konsole presentation iteration

User accepts Kitty and takes over manual client testing. Hypothesis: canonical terminal qualification currently excludes stock Konsole caps41, forcing owned preedit which Konsole inverts. Reuse terminal delivery with exact current field and canonical KWin app/class; no fabricated SSI, word boundary or edit ACK. Separately retain only the existing pending acquisition geometry across exact Ready installation. Baseline runtime 9e751d3c remains installed until short source checks pass. Two valid geometry REDs are in run-3b4t73j7; third failed fixture is corrected to adapter revoke_current_owner.

Short verdict: `konsole-fast-v2` executes the exact 24 manifest-discovered
correctness identities and passes 24/24 in 0.369884953 s (execution only).
First v1 is retained at 23/24: its new terminal fixture did not install the
pending activation before requiring a live receipt. v2 fixes only that fixture.
Candidate release build passes in 193.955756 s; engine SHA-256
`709c6d8845298642e9f87bd3cd05eff1820952a4c0d6ae93c9e8a2231493f196`.
All 1254 source pins are unchanged and match the owning checkout. Receipts:
`/home/e/projects/lay-development-runner/kde-install-control-20261020/konsole-fast-v2/`.
The owning presentation document records effects, guards and untested scope;
manual Konsole acceptance and changed-byte browser coverage remain NOT_TESTED.
No full matrix or universal PASS is claimed.

Follow-up within the same bounded iteration: Harness2 base1 review
`20261020T172003Z-f3051d4a` identifies the late SurroundingText override.
`konsole-fast-v3-red` proves it with 25/26 controls passing and exactly the
new native-mode assertion failing. Retain native mode on that transition only
while the existing `uses_native_terminal_input()` is still true. No existing
edit/snapshot exclusion changes. `konsole-fast-v4` passes all 26 discovered
controls in 0.496244297 s execution; late exact-contract fallback also passes.
Final build pins and generated graph metadata are recorded independently in
`konsole-final-build-v1/result.json`; startup-only installation, when done, is
`konsole-engine-deployment-v1/result.json`. The 24-test candidate was never
installed. Browser totals and physical-client verdicts do not change.

### 2026-10-21 19:43 UTC — replay-orphan-v26

First failed transition is an inert native-replay veto surviving revocation
of its word owner. Chrome Reset/FO/FI is expanded by stock IBus1.5.26 into two
engine focus cycles without X11 window focus loss. The first SSI-backed fixture
was noncausal; the corrected no-surrounding stock-client fixture is RED at the
first remaining Backspace. Retire only the identical path/engine-lease marker;
do not retain or restore the old word owner. Causal GREEN plus 13/13 isolated
guards pass. Foreign path/lease markers stay intact, and old tokens stay revoked.
Native replacement and rendering with changed bytes are still NOT_TESTED.
See owning preflight section `replay-orphan-v26` and its retained v24/v25/v26
receipts. No delivery route, verifier or runtime authority changed. No installed
candidate or client acceptance is implied at this checkpoint.

## 2026-10-21T20:05:39.601697+00:00 — v26 native partial; v29 causal pending-literal repair

Remote development engine709815/SHA2dd9972b23ec0f555cc9965f9bb18320e76fa4940fcd7b61c11cb888283cd349 was installed19:48UTC; daemon49153, IBus, tray, configuration and user windows preserved. V26 native Chrome omnibox: heldShift4/4, hintTab, seven ordinaryBackspaces, active-word roundtrip and active-five PASS. After-Space first replacement now PASS; inverse and Space-five FAIL. This is seven bounded rows, not the full browser matrix. Chrome prefix underline remains visualFAIL.

V27/v28 independently paired private-marker wire/observer traces: observer processing follows wire receipt within approximately0.1ms; delay precedes wire delivery. V27 has approximately100ms marker delay beyond the unchanged50ms acquisition deadline. V28 last acquisition finishes within its deadline, but its first g/h arrive with authenticated pending_literal stamps, are committed rather than kept in preedit, and are then lost from the local mirror at Ready. Native text is whole; the next manual request owns only its suffix. Delayed versus incomplete acquisition are separate remaining mechanisms.

V29 causal source RED holds the real marker after a real context reply, sets caps41 with no SSI and enabled IME. The first letter is wrongly committed (composition empty vs p). Minimal repair removes only the live-token condition from literal-preedit eligibility; the existing request/nonce/revocation/focus receipt still governs preservation at Ready. No boundary, client-text authority, delivery route or timeout is changed. Initial isolated affected gate17/17PASS; added explicit no-CommitText/no-delete assertions are being checked before build. New-byte v29 native NOT_TESTED. Harness2 task20261021T200308Z-22f7cc91 is running; no approval inferred.

V26 Harness2 task20261021T193939Z-13826323 completed8/8calls, no failure/fallback, bounded review9/10. Independently inspected marker identity cleanup and13source checks. Frozen review covered the positive fixture; later foreign-path/lease controls were independently tested outside that snapshot. Native v26 is partial, not full acceptance. Receipts: replay-orphan-build-v26/result.json, replay-orphan-deployment-v26/result.json, replay-orphan-native-v26/chrome/result.json and replay-orphan-native-v28/chrome-wire-trace/{result.json,engine-trace.jsonl,ibus-engine.log} under the remote kde-install-control-20261020 directory. Local causal logs pending-stock-literal-{red,green}-v29.log under shift-hint-20261021T1242Z. Full historical browser100PASS/76FAIL/144NOT_TESTED of320 remains unchanged. No release, push, local install or global restart.

## 2026-10-21T20:22:19.503452+00:00 — pending literal v29 native result

Remote development engine789121/SHA1477678ecceff657b788c18cad1158b7d4b183578e6da7dde3d3401ca9a04e6f installed at2026-10-21T20:12:20.184737Z. Daemon49153, stock IBus, tray, configuration and user windows preserved. Source gate17/17PASS, compiler artifact resolved from Cargo JSON; source closure1258files/SHA c921a2880b257dedc776f139016686d7b86f7202a551e991c77232db0d17593c. Remote receipts pending-stock-literal-build-v29b/result.json and pending-stock-literal-deployment-v29/result.json. No release/push/local install.

Native Chrome v29 seven-row probe:5PASS/2FAIL. Held Shift RU/US left/right4/4, hint/Tab, seven ordinary Backspaces, active-word Double Shift roundtrip and active-five PASS. After-Space roundtrip and after-Space-five FAIL. Active observed target timings12.275–12.669ms; a successful Space target251.699ms. This small probe establishes neither an overall latency percentile nor full browser acceptance. Receipt pending-stock-literal-native-v29/chrome/result.json.

V30 independent private-bus trace identifies the next first failure: acquisition131/nonce168 Get starts1792613610246622us, marker emitted0248318 and received0288342 (~40.024ms, inside the unchanged50ms deadline). All six replacement letters remain in local preedit after v29, then Space commits the whole word before Ready. Ready clears the committed local mirror; the inverse manual request sees tail0. No X11 focus change to an IBus window occurs. Receipt pending-stock-literal-native-v30/chrome-wire-trace/{result.json,engine-trace.jsonl,ibus-engine.log,x11-focus.log}. Debug configuration restored; engine bytes unchanged. A separate earlier acquisition exceeded50ms; increasing the deadline alone cannot repair this within-budget loss.

Harness2USED task20261021T200308Z-22f7cc91, gpt-6.1-sol/xhigh,8/8callsOK, no failure/fallback,9/10 bounded static review. Independently inspected report, selected artifact and current receipt fences; later no-CommitText/no-delete assertions separately passed17/17 outside frozen snapshot. Independent acceptance under local shift-hint-20261021T1242Z/pending-stock-literal-review-v29/independent-acceptance.json. Native remains partial FAIL despite static approval.

Next unresolved mechanism: preserve only new literal input consumed within the exact pending acquisition across a closing Space; do not resurrect revoked owner/client text, add a delivery route, fake a boundary, or increase timeout as a substitute. Production patch not yet selected. Chrome prefix underline visualFAIL and Firefox iframe overlap visualFAIL remain. Full historical browser100PASS/76FAIL/144NOT_TESTED of320 unchanged; no new GNOME or full matrix acceptance.


## 2026-10-21T20:42:40.139736+00:00 — pending literal Space v31

Context-admission source gate461/461PASS; remote engine878924 SHA716232d39e3b419982e0497c1e0702d670c691485ff3ac428e70815827fa2cda. Original native Chrome5PASS/2FAIL, still after-Space manual failures; no overall acceptance. Debug-enabled v32 single Space roundtrip PASS is timing-altered evidence only. Next: passive no-debug v33 wire failure, then affected native Firefox/ordinary Kitty/Konsole. Protected10 processes/config unchanged. Harness2 task20261021T203236Z-62aa6552 running. Owning record: docs/architecture/ime-inline-hint-preflight-2026-10-20.md CURRENT; receipts pending-literal-space-build-v31, pending-literal-space-deployment-v31, pending-literal-space-native-v31. No release/push/local install; retain prior fixes and active sessions.

## 2026-10-21T21:22:21.234437+00:00 — v35 current continuation

Remote enginePID1015535/SHA1ab291b; 468/468 source PASS. Native Chrome omnibox5PASS/2FAIL after Space; short Firefox21/28 and Chrome21/28 PASS. Kitty/Konsole hint/Tab and active/Space five-toggle PASS. Ordinary uppercase Shift PASS in all four; RU punctuation oracle unverified. Browser visual FAIL. No daemon/IBus restart. Next: full passive IBus wire around failed inverse; preserve exact owner/reducer/WordScope contracts. See owning preflight entry and v35 receipts. H2v34 completed degraded, selected6/10; eviction defect fixed in v35, final follow-up pending. Historical full matrix unchanged100PASS/76FAIL/144NOT_TESTED.


## 2026-10-21T22:22:46.914117+00:00 — v39 native delivery preserved; inverse and pixels still FAIL

Installed remote engine PID1208224 SHA f36012e4874026f390f814dac563de2802a3a1226c9651be1530f281a3c68bce. Guarded source gate450/450PASS. No daemon/IBus/tray restart;10 protected processes/config unchanged. Existing descriptor delivery ordinal + explicit delivery lease retain native replacement across real Reset/refocus; old word token remains revoked. Omnibox first after-Space target now complete,233.512ms; inverse stillFAIL. Short suites: omnibox5PASS/2FAIL; Firefox21/7; Chrome20/8. Owned ordinary Kitty/Konsole hint,Tab,5xactive,5xSpace and four Shift uppercase casesPASS; Russian punctuation oracle needs real no-IME control. Old user Kitty without GLFW_IM_MODULE preserved,not certified. ScreenshotsFAIL: Chrome typed prefix underline; Firefox iframe prefix missing visually. Full320 matrixNOT_RERUN. Harness2USED20261021T214419Z-cb269f86,8calls0failed/fallback; accepted frozen pre-v39 design only,not patch/native. Owning record: docs/architecture/ime-inline-hint-preflight-2026-10-20.md CURRENT; receipts remote pending-literal-space-{build,deployment,native}-v39; local native-replay-reset-design-v38/independent-acceptance.json. Next: true no-IME punctuation control, fresh exact manual source/settlement failure, and coherent typed-prefix presentation. No push/release/local install.

## 2026-10-21T22:46:10.614072+00:00 — plain-prefix scope and Shift oracle

User accepts Kitty only; Chrome typed-prefix underline and LibreOffice presentation remain open. v39 engine f36012e4 remains unchanged. v41 physical-keycode Shift tests6/6 in each of new Kitty/Konsole windows; old RU punctuation mismatch also occurs in detached no-IME Kitty control, so old RFB oracle is invalid for attributing it. v42 existing-profile run BLOCKED with zero input because old Chrome/Kitty processes are gone. Do not retry stale PIDs. LibreOffice1285267 is GTK3 VCL. Matching Chrome155 primary source shows NONE/default native composition underlines and missing surrounding retrieval; neither removing attrs alone nor reintroducing unaccepted hints into preedit is a safe fix. Native actual-source probe v43 is in progress; Harness2 design task20261021T224439Z-58fdfa4b running (not accepted yet). Decision2026-10-21-plain-prefix-observation-probe.json permits diagnosis only. Do not implement a new owner or fabricate SSI. Owning document: docs/architecture/ime-inline-hint-preflight-2026-10-20.md.

## 2026-10-21T23:04:20.091127+00:00 — LibreOffice actual-surrounding prefix candidate

v39 f36012e4 remains installed; native LO v49 Tab PASS but prefix underline FAIL, with10 actual surrounding callbacks and7 restorations. Chrome v43–v46 accessibility source qualification BLOCKED before text input; no provider adopted. Source regression stock-observed-v50-red confirms actual stock boundary unnecessarily starts owned preedit. Minimal candidate uses existing ordinary ManagedCommit for that observed stock branch, keeps explicit exact-refresh/opaque paths and all freshness/verifier guards. Source/native checks pending. Kitty acceptance retained. See owning preflight CURRENT and decision2026-10-21-stock-observed-ordinary-prefix.json.

## 2026-10-21T23:17:43.884723+00:00: observed stock prefix fixture alignment

Hypothesis: stock clients with actual SSI can use existing ManagedCommit without native prefix decoration. Installed v39 unchanged. Causal RED v50 retained; affected source 430 PASS/21 FAIL/451. First shared failure is old owned-word fixture setup, not output guards. Preserve stock owned-mode proof via word-before-first-SSI order, keep exact-refresh owned mutation controls, add ordinary mutation stale-receipt rejection. No verifier or freshness weakening. Chrome v51 actual AT-SPI source PASS is diagnostic only; zero IBus SSI, no provider or executor adopted. Owning decision: `2026-10-21-stock-observed-ordinary-prefix.json`; candidate native acceptance pending.

## 2026-10-21T23:29:11.969895+00:00 — stock observed ordinary prefix v55 source gate

Baseline: v39 installed, real LO v49 typed-prefix underline FAIL with ten actual
SSI callbacks; Chrome v51 actual AT-SPI source qualified but zero IBus SSI.
Hypothesis: reuse existing ManagedCommit for observed stock boundary, retaining
opaque and explicit exact-refresh ownership. First failed transition was
`should_start_legacy_word_preedit` taking observed stock boundary as owned.
Single conjunct candidate now causal 26/26 and complete affected 452/452 PASS
(remote stock-observed-v55-causal/green result.json); v50 old-policy RED kept.
New ordinary insertion test preserves real Reset/no-Reset provenance and proves
no stale receipt reuse or document edit. Owned tests establish actual delayed
SSI or exact-refresh mode, with all original effect/refusal assertions retained.
Runtime v39 unchanged. Guarded build and Harness2 frozen review
20261021T232546Z-71dfa570 running; no client acceptance promotion.

## 2026-10-21T23:40:13.096653+00:00 — native v55 rejects the boundary-before-key hypothesis

Installed v55 b2b109b1; LO functional5PASS/1FAIL (closed Double Shift) and prefix presentationFAIL in both positions. First Engine SSI follows the first key; empty InputContext SSI is not forwarded. v55 predicate cannot affect the already owned first word; absence after a boundary also restarts owned mode. New hypothesis uses the existing literal commit at a matching real preedit projection, then lifetime callback capability prevents mistaken re-entry. No receipt/authority fabricated; all old source/native failures retained. Exact preflight includes alternatives, consequences and new causal proof plan. See owning CURRENT entry and remote libreoffice-presentation-probe-v55/result.json.

## Checkpoint — 2026-10-21T23:58:21.804873+00:00: v56 affected source457/457 PASS; remote build/native pending

Remote stock-observed-v56-verified/result.json:457 PASS,0 FAIL; discovery12.991s, execution93.537s. Earlier stock-observed-v56-full/result.json remains456 PASS/1 FAIL: the Reset freshness fixture required persistent owned preedit while declaring stock-client mode. It now explicitly establishes exact-refresh capability before real initial input. All Reset, fresh-read, duplicate and edit-refusal assertions remain; separate actual stock callback and revoked-owner tests prove literal transfer. The next discovery failure was a missing explicit capability-constant import; it is fixed, with no guard weakened. Exact source closure is pinned by the passing receipt.

Harness2 task20261021T235242Z-f11aa21c is running; completed base1 stage8/10 finds no demonstrated blocker in the frozen bounded design. Independently checked plain commit, live WordScope/token matching, generation cancellation, snapshot clearing and freshness floors. Clarification: the helper requests no layout switch; ActiveCompositionCommit::plain retains the existing executor's profile/layout reconciliation when required. Do not claim it performs no possible layout operation. Review is source-only; no native acceptance presumed.

Installed v55 engine1460682/b2b109b1 unchanged. Next: guarded remote graph/build, source-pinned engine-only deployment, then actual LibreOffice first/second-word screenshots, hint/Tab, Shift, active/closed Double Shift and Space; short ordinary Kitty and Chrome controls. Preserve user apps, daemon/tray/global IBus/desktop, existing delivery/authority contracts and historical browser counts100PASS/76FAIL/144NOT_TESTED of320. Chrome ordinary-prefix issue remains open.

## 2026-10-22T00:16:59.030581+00:00 — v56 installed, actual native proof remains partial

Installed remote engine PID1592735 SHA256 `6d51bef57c15490dc300cbfa8f374d0fe20b02cf7a8ee31d37c3e65bcd4f3b08` at2026-10-22T00:06:21.817892UTC, engine-only. Remote `stock-observed-v56-postgraph/result.json` pins457/457 source PASS after the generated graph receipt changed; initial failed metadata reconstruction is retained, not excluded. `stock-observed-v56-build-r2/result.json` identifies the compiler artifact (81.48s); `stock-observed-v56-deployment/result.json` verifies eight protected processes, config and tray unchanged. No daemon/global IBus/desktop restart, publication or local installation.

Harness2 USED: projectlay2, gpt-6.1-sol/xhigh, task20261021T235242Z-f11aa21c, complete statusok,8 calls/0 failed/0 fallback, selectedc1 bounded8/10. All10 frozen input hashes verified unchanged; existing plain-commit, ownership, cancellation and freshness implementations independently inspected. Local receipt `shift-hint-20261021T1242Z/stock-observed-v56-review/independent-acceptance.json`. Source review is not client acceptance.

Initial v56 native outputs (six blank LO rows, failed controls, zero Engine.ProcessKeyEvent) are setup-blocked, not six proved product defects. A screenshot contained the Lay popup, but its later X11 state was IsUnMapped; a keyboard grab was not established. The qualified `libreoffice-presentation-probe-v57/result.json` adds a native click inside its owned editable paragraph and requires ordinary `a` before running cases. On the same v56 bytes:4 PASS (first hint/Tab, active Double Shift roundtrip, physical Shift+A, Space auto-flip),2 FAIL (second-word hint absent, after-Space Double Shift unchanged). Passive wire now shows352 ProcessKeyEvent,106 SetSurroundingText; all seven restoration checks true. First-word screenshot shows the literal prefix outside the IME underline; general visual acceptance remains partial, including brief initial preedit and editor spellchecking. The click also exposed Writer's header guide; do not confuse it with IME styling.

Qualified controls `stock-observed-v57-native-controls/summary.json`: ordinary desktop-launch Kitty hint/Tab and closed Double Shift roundtrip PASS, Chrome text-field Tab1/1 PASS; six restoration checks true. Chrome ordinary-prefix underline remains OPEN: functional Tab PASS does not certify styling. Two measured active LO toggles160.747/175.966ms, no p95 claim from two samples. No full browser matrix or GNOME rerun; historical100PASS/76FAIL/144NOT_TESTED of320 unchanged. Next: identify the first shared fresh-source/word-boundary loss behind LO's two remaining failures and finish Chrome prefix styling without adding ownership or weakening the verifier.


## 2026-10-22T09:34:30.248627+00:00 — v65 native readback hypothesis failed

- Source affected gate466/466 PASS; exact build SHA256 `092198d7d7705e572ba7b259b35d57888e24ed2caabecba2a870e8070b884528`. Harness2 `20261022T090301Z-6e694fc2`: ok,8calls,0failed,no fallback; independent source review9/10, native not certified. Canonical-format-only testfile equivalence is explicitly retained in the independent review packet.
- Installed only the remote engine PID3353802; daemon/tray/global IBus/desktop unchanged. Deployment receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/stock-replay-v65-deployment/result.json`. No publication/local installation.
- Actual owned Writer6rows:5PASS/1FAIL. Closed-word first toggle149.216ms PASS, inverse FAIL. Active toggles133.397/136.580ms. Short controls: Kitty hint/Tab PASS, Konsole hint/Tab PASS, Chrome Tab PASS, Firefox Space roundtrip FAIL. Visual acceptance remains separate; no full browser matrix rerun.
- Writer bus trace proves v65 branch ran: final Space CommitText at relative592.813ms, client delivery593.638ms, followed by actual SSI `ghbdtn` caret6 at595.127ms. No final matching `ghbdtn ` SSI or ACK. The proposal that this commit representation forces final fresh SSI is rejected natively. Source PASS cannot override this result.
- Native receipts `/home/e/projects/lay-development-runner/kde-install-control-20261020/libreoffice-no-capitalization-v65/result.json` and `stock-replay-v65-native-controls/summary.json` beside it. All recorded restoration checks true.
- Next: one read-only GTK surrounding trace in a newly owned Writer window to distinguish Writer getter data from IBus caching. No extra retries, timer, fabricated SSI, owner or client-specific permission. v65 remains installed pending that observation. Chrome typed-prefix underline remains visual FAIL; no Chrome production change adopted.
- Read-only upstream review at2026-10-22T09:17:25.177798+00:00:5open PRs #64,#65,#66,#67,#68; no merge/comment/closure.


## 2026-10-22T09:38:13.025113+00:00 — v65 rejected for native ordering; bounded rollback

One owned Writer GTK trace reproduced `ghbdt n` instead of `ghbdtn ` on the first closed-word toggle. The last native letter was still pending when v65 CommitText Space reached the client; final-key hybrid delivery is not ordered with earlier GTK native fallthrough. This is a native rejection of v65 despite466 source PASS and9/10 static review. Receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/libreoffice-no-capitalization-v66-gtk-trace/result.json`, actual GTK source log beside it;94 getter observations, no fake SSI. Probe was read-only and loaded only in its own Writer process; all7 restoration checks true. Rejected mechanism: do not retry final-key CommitText, extend timers or loosen ACK. Restore exact saved v64 engine SHA256 `9c789fe107c660a778dea1324f6f9a4ac100c63ad0e68ab99c7cb51ce7ee6fe0`, engine-only, preserve desktop/daemon/tray. Then same one-row read-only probe on v64 to locate original missing boundary. This is an explicit causal rejection, not an undocumented revert.


## 2026-10-22T10:06:07.869874+00:00 — Writer source clipping established; rejected replay removed

Exact v64 engine restored at 09:38:15.076429 UTC, PID3402648, SHA256 `9c789fe107c660a778dea1324f6f9a4ac100c63ad0e68ab99c7cb51ce7ee6fe0`. Nine protected processes and user config unchanged; engine-only rollback receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/stock-replay-v65-rollback-native-ordering/result.json`. The rejected22production lines are removed locally; test cleanup preserves the original native final-key order.

Read-only owned Writer v67 on v64: first closed-word toggle PASS145.359ms; inverse FAIL. All7 restoration checks true. Native document contains `ghbdtn ` at caret7, but98 actual `gtk_im_context_set_surrounding` calls return only `ghbdtn` at caret6 through the inverse gesture. Installed-matching LibreOffice7.3.7.2 source locates the cause: Writer `GetSurroundingText` uses sentence boundaries (edtwin.cxx6428–6459), cursor is separately calculated (6461–6499), VCL clamps it to string length (winproc.cxx2257–2300), GTK forwards it unchanged (gtkframe.cxx5699–5718). This is stronger than a timing-only hypothesis. Receipts `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/libreoffice-no-capitalization-v67-v64-gtk-trace/`; primary source copies `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/lo-7.3.7.2-sw_source_uibase_docvw_edtwin.cxx` and `lo-7.3.7.2-vcl_source_window_winproc.cxx`. No fabricated SSI/ACK, producer bypass or new authority.

Restore source gate v69:465PASS/1FAIL in newly added regression expectation for expired replay. Its final key may be consumed with no engine output; source policy unchanged. Native-order regression requires pass-through for current provenance and zero CommitText/DeleteSurroundingText/ForwardKeyEvent for every tested invalidation, no ACK and no invalid final provenance. Existing negative receipt tests retained. Full affected466proof pending after correction.

Harness2 task `20261022T094446Z-6a30e4b1`: base-failed, one240.115s timeout, no deliverable, not an accepted review. Narrower17043byte frozen packet rerun as `20261022T100101Z-fca5bf95`, lay2/gpt-6.1-sol/xhigh, per-run config600s, shared settings unchanged. Review is RUNNING, no result claimed. Next decision: whether a bounded actual full-field source can bind focused native field to current IBus owner without inventing acknowledgement. Chrome typed-prefix underline remains visual FAIL; Kitty accepted behavior preserved. Full browser matrix unchanged and not rerun. No push, release or local installation.


## 2026-10-22T10:51:05.807040+00:00 — restored source green; actual-word ordering candidate under review

Restored-source v73:466/466PASS, architecturePASS; receipt `shift-hint-20261021T1242Z/stock-replay-v73-source-result.json`. This closes the source regression expectation, not native Writer inverse FAIL. v70 Harness2 task20261022T100101Z-fca5bf95 accepted diagnosis-only, full-field adapter blocked. New hypothesis: the existing paired replay holds its final synthetic Space until actual whole-word SSI; no ACK/learning or second owner. GTK primary source requests surrounding after a native character commit; existing v67 getter first sees wholeword12.467ms after final engine Space. Native held-Space behavior and asynchronous reducer settlement unproved. v74 H2 task20261022T103628Z-e7cc3589 RUNNING. Exactv64/current4source hashes,9protected processes and config verified unchanged10:50:24UTC. Full findings and receipt paths: owning `docs/architecture/ime-inline-hint-preflight-2026-10-20.md`, same timestamp.


### 2026-10-22T11:34:49.287336+00:00 — held replay boundary v74–v78


- Harness2 USED task `20261022T103628Z-e7cc3589`, lay2 / gpt-6.1-sol / xhigh: ok, 8 calls, 0 failed, no fallback, score8/10. Independently matched frozen/current inputs. Verdict was conditional source-contract eligibility and REJECT_AS_NATIVE_FIX_ON_CURRENT_EVIDENCE; it did not review a completed implementation. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-causal-boundary-v74-review/acceptance.json`.
- v75 client instrumentation did not apply. v76 observed an owned-client-held Space and actual whole word; raw assertion rejected normal outer/inner GTK contexts. Independent audit accepted only that client prerequisite, not engine hold or an IME fix. Receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/libreoffice-no-capitalization-v76-client-space-hold/independent-audit.json`.
- v77 unadopted engine diagnostic consumed only the exact plan's final Space and requested surrounding once. Actual Writer document/getter returned `ghbdtn`, caret6; whole-word getter followed last native letter dispatch by2.118311ms. Engine observation retained current paired scope and lexical token. No Space/source settlement, inverse toggle, result ACK or learning was implemented. Scope: ENGINE_HELD_BOUNDARY_ACTUAL_WORD_PREREQUISITE_OBSERVED only. Receipts `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-held-boundary-v77/independent-audit.json` and `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-held-boundary-v77-native/result.json`.
- Diagnostic candidate SHA256 `a1ffb364a37a43fe883b335a2654ea5a99a2a534a796f973bee2c12efde18b9b`; all6 temporary source files restored after compile. At2026-10-22T11:21:35.794823+00:00 engine-only rollback restored installed v64 SHA256 `9c789fe107c660a778dea1324f6f9a4ac100c63ad0e68ab99c7cb51ce7ee6fe0`, PID3719097. All9 protected processes, config, activation/stable bytes, engine selection, layout and focus restored/unchanged. No local install, daemon/global IBus/tray/desktop restart or publication.
- v78 two real callback-path tests compile and are RED at final-Space consumption:0PASS/2FAIL expected. They require actual whole-word source before exactly one local Space, no duplicate output, no ACK/visible-result/learning, and cancellation before late matching SSI. Remote receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/writer-held-boundary-v78-red/result.json`. Last green source baseline remains v73 466/466.
- Next: explicit existing-reducer observed-boundary transition, current paired replay scope and lexical successor token; keep ordinary settle_bridge_output lineage guard unchanged. New whole-word source is not a result receipt. Implement and rerun narrow tests before bounded native acceptance and Harness2 code review.
- Accepted-runtime client verdict remains Writer5PASS/1FAIL (inverse after Space); Kitty controls PASS; Chrome Tab functional PASS, typed-prefix underline visual FAIL. Browser matrix unchanged/not rerun: Firefox92PASS/68FAIL/0BLOCKED/0NOT_TESTED of160; Chrome8PASS/8FAIL/0BLOCKED/144NOT_TESTED of160. Runtime authority unchanged by prerequisite evidence.


## 2026-10-22T12:18:05.261283+00:00 — Writer held boundary current checkpoint

v64 runtime unchanged PID3719097/SHA9c789fe107c660a778dea1324f6f9a4ac100c63ad0e68ab99c7cb51ce7ee6fe0. v85 token and v87 field-identity TDD fixes implemented; current source provenance restricts held Space to ObservedWordAndLocalSpace, exactly one trailing boundary. Existing full-snapshot native delivery restored; v88b20/22 with only two expected locally sourced test migrations. v91 migrated cancellation/identity test PASS. Affected470 gate v92 RUNNING. H2 review20261022T115225Z-f7d6b553 RUNNING on earlier v83 packet; final refinements require independent review. Next graph/source linkage, compiler-artifact build and short Writer7-row native test. Full evidence/limits in owning preflight document at the same timestamp. No new installed/client PASS, push or local installation.


### 2026-10-22T12:20:01.188559+00:00 — affected source gate green

Writer held-boundary v92:470/470 affected source checks PASS,82.963s; source receipt remote `/home/e/projects/lay-development-runner/kde-install-control-20261020/writer-held-boundary-v92-affected/result.json`. All16 full-snapshot native cases remain unchanged. Final actual-word callback now emits only one retained Space, no result ACK, including paired/provenance/token/field/cancellation controls. Native Writer remains NOT_TESTED for these bytes. Next generated graph/architecture refresh records all source-file hashes and may change only `src/generated/architecture_graph_receipt.json`; build must link this receipt explicitly to the passed proof, not claim identical source hashes.


### 2026-10-22T12:30:17.946391+00:00 — Writer v92: bounded native acceptance, review follow-up open

- Remote diagnostic engine `457c02b4f9707a85415138ac550574720d49a424dae9e6b0707727198946100b`, linked to source closure `75d6d4071f38be83503072d54059396ba6c76723c764aa7f17bfbefc16a4dab0`: affected source 470/470 PASS. Graph link changes only the generated architecture receipt.
- Actual owned remote KDE Writer, isolated no-capitalization profile: 7/7 PASS (first/second-word hint+Tab, active/closed Double Shift roundtrip, five consecutive closed flips, ordinary held Shift, Space autoflip). All nine conversions assert exact document text, caret at end, no selection and owned focus. Median 144.966 ms, maximum 257.007 ms, n=9, from second Shift release to observed target. This is not a full Writer visual/client-profile proof.
- Native receipt: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-held-boundary-v92-native/result.json`; detailed client: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/libreoffice-no-capitalization-v92-held-boundary/result.json`. Both client 7/7 and runner 9/9 restoration checks true. Previous v64 bytes restored at 2026-10-22T12:25:48.867505+00:00, engine PID3926674; daemon/tray/IBus/desktop/Kitty preserved. Runtime authority and installed release unchanged; no publication.
- Harness2 implementation review task `20261022T115225Z-f7d6b553` still running on frozen v83. Earlier token/field findings already addressed before v92. New review hypothesis: a complete-word SSI with a caret one character behind may survive generic inert-prefix tolerance while a Space is actionable. Next: reproduce this exact cancellation case in a source test before a minimal fix; do not weaken generic replay guards. Current v92 native proof remains scoped to its exact tested bytes.
- Browser table remains Firefox92/68/0/0 of160; Chrome8/8/0/144 of160. Chrome prefix underline still FAIL; no browser rerun or inferred PASS.


### 2026-10-22T12:42:06.405147+00:00 — actionable replay boundary: caret contradiction RED→GREEN

- Harness2 task `20261022T115225Z-f7d6b553` finished `ok`: eight gpt-6.1-sol/xhigh calls, zero failed calls/fallbacks, source files unchanged. Its frozen v83 review scores 6/10 REQUEST_CHANGES; current-token and pending field/privacy findings were already fixed in v85/v87. This is not a review score for current source. Final report: `/home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261022T115225Z-f7d6b553/report.json`.
- Independently reproduced the additional caret cancellation finding: the generic inert historical-prefix predicate accepts a one-character caret lag, which must not retain an actionable held Space. Actual RED `writer-held-boundary-v93b-caret-red/result.json` (0/1) fails at non-end caret. The earlier v93 invocation selected an incorrect test path and ran no tests; it is a harness-selection error, not product RED.
- Minimal current fix: while a final Space is held, selection or any non-end caret cancels before historical-prefix tolerance. Generic inert native-replay tolerance and delivery remain unchanged. Regression covers partial, complete and foreign snapshots under empty/Unicode prefixes; late exact SSI cannot revive output, source authority, ACK or learning.
- v94 held boundary 5/5 PASS; full affected set 471/471 PASS in 83.721 s. Source closure b10a7f05ece5788c0efa5f9d481d2c3f85519630ac80764b20be0574b0fb1075. Remote evidence: `/home/e/projects/lay-development-runner/kde-install-control-20261020/writer-held-boundary-v94-affected/result.json`. Current bytes are not release-built or native-tested yet. Previous v92 native 7/7 remains valid only for its exact SHA457c02b4f9707a85415138ac550574720d49a424dae9e6b0707727198946100b.
- Next: graph/source linkage → compiler-artifact build → same seven owned Writer rows → independent wire/restoration audit → bounded final Harness2 follow-up. Engine-only diagnostics remain temporary; installed v64 PID3926674, config, daemon/tray/IBus/desktop/Kitty unchanged. No release/local install/push. Chrome typed-prefix underline remains FAIL. Browser matrix unchanged: Firefox92/68/0/0 of160; Chrome8/8/0/144 of160.


### 2026-10-22T12:53:20.557606+00:00 — v94 native 6/7: whole-word refresh absent

Source471/471 and compiled artifact5061dc0c000f15a15c123a7b1c102df00b440f74f02f5e760c85d70d76a7e1b0 were independently linked. Native Writer6/7 PASS; the fourth flip of the five-consecutive row loses final Space. Last actual SSI is “приве” caret5, followed by held Space/RequireSurroundingText; the whole word “привет” arrives only with a later test key, after cancellation. There is no non-end caret in this failure, so do not blame or revert the caret guard without evidence. Primary libibus RequireSurroundingText sets needs_surrounding_text only; current hold has an observation-progress gap. Previous v92 seven-row PASS remains bounded and is not repeat reliability proof. Exact receipts: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-held-boundary-v94-native/result.json` and `liveness-audit.json`. All client7/7 and runner9/9 restorations true; v64 restored PID3998187. No installed release, local install, daemon/IBus/tray/desktop restart or browser statistics change. Next bounded Harness2 review evaluates queue-preserving final-Space delivery and independent source authority; do not add delays, fake receipts or unrelated routes.


### 2026-10-22T13:13:39.118326+00:00 — v95b causal RED; ordered final-Space candidate pending checks

The original v95 test attempt hit a test peer-draining error, not the product defect; preserve it as harness error. Corrected v95b RED reproduces missing dispatch with actual partial SSI, zero forwarded keys versus the authorized Space press/release pair. Receipt: /home/e/projects/lay-development-runner/kde-install-control-20261020/writer-forward-boundary-v95b-red/result.json.

Existing v94 native remains6PASS/1FAIL; v64 restoredPID3998187. Harness2 liveness task20261022T125330Z-dca62ad9 first completed base review: current liveness6/10, native return7/10, conditional forward experiment8/10. Full aggregation still running; this does not review the new implementation.

Candidate moves only that retained Space pair to existing EngineOutput forward at the original callback; paired release is consumed, preceding native keys unchanged, no CommitText/retry. RAII covers request and both output awaits. Dispatch itself supplies no source, result ACK or learning; source-only completion additionally retains the genuine whole-word and all existing token/field/pair/caret/epoch/privacy checks. Source and actual native ordering remain unaccepted pending deterministic checks and short own Writer run. Decision: docs/architecture/decisions/2026-10-22-ordered-replay-boundary-forwarding.json. No permanent runtime adoption, release or local install. Browser totals unchanged; Chrome prefix underline remainsFAIL.


### 2026-10-22T13:24:39.060087+00:00 — ordered final boundary: delivery lease separated from source proof

v96's six held-boundary cases failed before output because the dispatch callback was incorrectly checked with the settled-source predicate. v97 keeps the existing reducer `revalidate(token)` delivery check while the current callback is outstanding; the stronger `exact_replay_source_token(token, epoch)` check still gates source settlement after actual complete-word SSI. No source guard was weakened. v97 focused6/6PASS; affected470/472PASS with two old delivery assertions rejecting the newly explicit ordered-key experiment. v98 migrates those two tests to require exactly one Space press/release only in the live paired branch, no text commit/deletion, no forwarded output in invalidated or release branches, no output from duplicate actual snapshots, and unchanged source/ACK/privacy checks. The old CommitText-on-SSI expectation is replaced by a strict no-text-output assertion. v98 affected gate is running; neither source nor native acceptance is claimed yet. Native helper now maps the existing read-only GTK surrounding/key-filter observer only into the owned Writer child, with original typing/gesture cadence unchanged. Remote accepted engine remains v64/PID3998187; no daemon/tray/IBus/desktop restart or local install/publication.

Receipts remote under `/home/e/projects/lay-development-runner/kde-install-control-20261020/`: `writer-forward-boundary-v96-held-green/result.json` (FAIL0/6), `writer-forward-boundary-v97-held-green/result.json` (PASS6/6), `writer-forward-boundary-v97-affected/result.json` (470PASS2FAIL), and pending `writer-forward-boundary-v98-affected/result.json`. Test migration preimage: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-test-migration-preimages/`. Harness2 task20261022T125330Z-dca62ad9 remains in progress on the prior v94 design packet, not current implementation certification.


### 2026-10-22T13:27:42.728814+00:00 — ordered boundary candidate v98 source closure green

472/472 affected source checks PASS; discovery13.638s, isolated execution82.883s. Source before graph `b481bbc4a9669c22abd63c3cac5a64226103e2d6ca7681f2605c614d30b5fe81`. Remote graphify/architecture update PASS, only source change `src/generated/architecture_graph_receipt.json`; compiler input closure `e43c68cca5e7ffd6c572af621dd9cbb552b05f5ad8d822ae9d824db11dea95b6`. Six generated graph/binding files synced back with preimages at `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-graph-sync/`. Candidate build is running through remote guard; no native PASS or runtime adoption. Next exactly seven own Writer checks with unchanged key timing and read-only GTK order observer.


### 2026-10-22T13:37:33.728509+00:00 — v98 Writer source/native closure, final implementation review pending

Source472/472PASS, graph/architecturePASS, compiler input SHA e43c68cca5e7ffd6c572af621dd9cbb552b05f5ad8d822ae9d824db11dea95b6. Compiled engine SHA 56e7ac524b4228cfbc7a8f789655215ca8b79beee8935fa81004d90535ed44c4; build 70.596s, artifact resolved from compiler output. Own Writer7/7PASS: prefix/second-word hint+Tab, active and closed two flips, five closed flips, ordinary held Shift+A, Space auto-flip. Nine exact conversions with end-caret/no selection, median148.489ms/max219.919ms; this is a bounded client run, not a general speed or reliability claim.

Independent read-only GTK audit confirms all five closed conversions: actual whole-word/end-caret retrieval follows the last native letter and precedes delivery of the forwarded planned Space. Each client receives exactly one Space press/release pair. This is one observed schedule, not a universal FIFO or result-ACK proof. Dispatch still supplies no source, acknowledgement or learning; existing whole-word/token/field/pair/caret/epoch/privacy settlement guards remain mandatory.

Receipts: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-build/result.json; /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-native/result.json; /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-native/ordering-audit.json. All native restoration9/9 and client restoration7/7 checks true. v64 SHA9c789fe107c660a778dea1324f6f9a4ac100c63ad0e68ab99c7cb51ce7ee6fe0 restored PID4140889 at 2026-10-22T13:28:21.088403+00:00; candidate not adopted.

Harness2 task20261022T125330Z-dca62ad9 completed ok: eight calls, zero failed, no fallback, frozen inputs/source unchanged. Selected review scores the prior v94 liveness design6/10 and denies its publication. Its request-await/drop concern is covered by current deterministic tests; this design packet does not certify v98 bytes. Acceptance: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-boundary-liveness-v94-review/acceptance.json. Next bounded review covers final v98 implementation, followed by Chrome typed-prefix underline investigation.

Chrome typed-prefix underline remains visualFAIL; no Kitty regression claim from Writer-only evidence. Browser matrix unchanged/not rerun: Firefox92PASS/68FAIL/0BLOCKED/0NOT_TESTED of160; Chrome8PASS/8FAIL/0BLOCKED/144NOT_TESTED of160. No release, push, local installation or daemon/IBus/tray/desktop restart.

### 2026-10-22T14:22:03.524764+00:00 — v98 final review and native Chrome identity/query diagnostic

Writer final review task20261022T134131Z-5580fa6d ok8/8, score8/10, zero blocking findings. Independent frozen7/source-origin9 hash checks and source472/native7/order5 evidence linkage PASS; exact baseline/candidate/config remote hashes rechecked at14:20:17UTC. Receipt: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/writer-forward-boundary-v98-final-review/acceptance.json`. Bounded evidence accepted, candidate not adopted/published. Unmeasured successor-cleanup/failure-release schedules retained as limits; no speculative runtime fix.

Chrome v99 and v100b diagnostics PASS: real native nodes distinguish equal text/caret under one IBus context; accessibility-bus peer credentials match X11 PID71108. Focused+editable Collection identifies the intended native node6/6, median1.126709ms/max1.936602ms for the query, not conversion latency. v100 FAIL was an invalid diagnostic MATCH_EMPTY filter, corrected to MATCH_ALL in unused match dimensions. Own windows closed, all seven restoration predicates and nine protected process identities preserved. Exact receipts under the same evidence root: `chrome-two-field-binding-v99-probe/result.json` and `chrome-focused-collection-v100b-probe/result.json`.

Corrected interpretation: IBus capabilities41 includes SurroundingText32. Actual log has ten requests but zero SetSurroundingText callbacks. Existing cached Chromium GTK implementation omits retrieve/delete signal handlers; exact installed version/backend and usable deletion must be established before production changes. Accessible preedit projection is not a committed-source/result ACK. No code or runtime authority change in this diagnostic; Chrome visual underline FAIL and browser matrix unchanged.


### 2026-10-22T15:03:16.931162+00:00 — Chrome v102b: native ABA fact, no runtime fix

Hypothesis: matching IBus path/text/caret does not prove uninterrupted native-field ownership. One own Chrome with a single RU activation produced A→B→A, equal returned snapshot and distinct intermediate native node. Eight/eight focused Collection observations matched the intended node; actual Focus/Reset callbacks were also received by IBus. v102 FAIL was the test assuming Tab return preserved selection; v102b uses native End and records both states. All restoration seven/seven true, protected nine processes preserved. Existing authenticated Reset revokes canonical source tokens; inspect existing ingress/fence instead of adding a second owner or generation. Exact installed Chromium source also excludes usable GTK delete/retrieve and ATK EditableText; NONE/zero-length Pango styles cannot remove the prefix underline.

Receipt: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-native-aba-v102b-probe/identity-audit.json. Chrome visual defect remains FAIL; no runtime provider, executor, new engine name or matrix promotion. Writer v98 accepted only as bounded source/native candidate, not installed. Pending Harness2 task20261022T143718Z-b6db8805. Details and primary-source hashes belong to the IME inline-hint preflight document.


### Chrome native range/commit primitive v103b — 2026-10-22T15:26:31Z

One owned Chrome field: exact native selection [0,4] + actual existing engine/InputContext CommitText("1") produced `1 `, caret 1/no selection; other field unchanged. Selection dispatch 0.163 ms, observed commit 37.996 ms, n=1. Seven restoration guards and nine protected processes preserved. This is a native primitive only; Chrome presentation remains FAIL, browser matrix unchanged. v103 diagnostic physical-glyph assumption failure is retained.

Authority/alternatives/consequences and the next in-callback native-query discriminator are recorded once in [the owning preflight](../architecture/ime-inline-hint-preflight-2026-10-20.md). Receipt: `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-native-selection-v103b-probe/acceptance.json`. No production code or installed bytes changed.


## 2026-10-22T15:40:30.803525+00:00 — Chrome callback diagnostic

v104 one in-callback native read PASS (743us,n=1); exact v64 restored PID297899,9+7 restoration checks true. Chrome underline remains FAIL. v105 exact-selection diagnostic preflight recorded in `docs/architecture/ime-inline-hint-preflight-2026-10-20.md`; receipt `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-native-callback-v104-probe/acceptance.json`. No production fix/adoption or matrix change.


## 2026-10-22T15:47:10.284494+00:00 — Chrome native selection refuses without ACK

v105 diagnostic FAIL `selection_not_observed`1165us; no literal commit; v64 restored PID327512,9+7 restoration checks true. New causal v107 event-driven discriminator preflight in owning IME document. No production implementation/adoption or matrix change.


## 2026-10-22T15:54:33.284419+00:00 — Chrome native event-selection primitive

v107 bounded primitive PASS2443us,n1: actual event confirms exact selection before standard CommitText; result1+Space, second field unchanged. v64 restored PID345082,9+7 checks true. See owning IME document and `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-native-selection-event-v107-probe/acceptance.json`. Chrome visual FAIL unchanged. Harness2 task20261022T154252Z-2489f752 tool-ok8/8 but deliverable blocked/unread, rejected; one corrected read-only second pass pending. No source authority/runtime adoption/matrix change.


## 2026-10-22T17:09:34+00:00 — KDE-only module boundary v109

User scope: separate KDE folder, GNOME frozen, then Chrome only; reuse existing mechanisms and do not repeat rejected experiments. Final remote compile and exact29/29 existing module tests PASS14.254s; canonical remote graph/architecture PASS51.226s with verified resource limits. Existing files retain logic/module identities, and the common KWin read body is relocated exactly into the KDE adapter; four local GNOME/five protected common files unchanged. Harness2 USED task20261022T170428Z-3a440f56,8/8 successful calls/no fallback, frozen static review9/10/no actionable defects. The final small helper extraction is independently checked outside that frozen review. Acceptance and limitations in acceptance.json; current runtimePID345082/hash/config/protected processes unchanged. Owning analysis and evidence: [IME preflight](../architecture/ime-inline-hint-preflight-2026-10-20.md), evidence root `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/kde-module-boundary-v109/`.

Retain v108 native-range478-test abort (stack overflow in pending_transfer_focus_in_then_focus_in_id_enriches_one_prearm_request after32 tests); no full-path PASS/native adoption. Chrome rendering still FAIL; no runtime/client/release change, full browser100PASS/76FAIL/0BLOCKED/144NOT_TESTED of320 unchanged.


## 2026-10-22T23:01:57Z — Chrome native observation wire discriminator

Fresh owned Chrome, actual RFB input, installed1.0.94.1: prefix remains composing; native reads expire at20ms. Passive wire capture proves KWin sends signed int32 PID while Ingress expects uint32; the private peer fixture lacks PID. Repair the measured wire boundary and fixture, without changing budgets, authority, GNOME or delivery routes. Native underline/gap remain FAIL pending repair and live verification. Details and exact receipts belong to the owning IME preflight document, section Chrome-only live root cause: signed KWin PID.

### 2026-10-22T23:21:39.426237+00:00 — Chrome-only signed-PID fix and KWin orphan hypothesis

v115 source493PASS/2retainedknownFAIL, architecturePASS; runtime1.0.94.2installed from exact artifact. Physical Chrome underline remainsFAIL. Passive v116 replies identify ID reuse/UnknownObject, and inventory finds three abandoned Lay scripts with no live bus owners and non-contiguous IDs. Before cleanup, recorded a bounded exact-name-only experiment in the owning preflight document. No GNOME, daemon, other-client route or timeout change. Harness2 task20261022T225149Z-98974412 completed8/8/no fallback; prior frozen candidate readiness3/10, not acceptance of the new patch.

### 2026-10-22T23:26:04.071437+00:00 — Chrome-only v118 native session failure diagnostic

After exact abandoned-script cleanup, desktop observation reaches native AT-SPI; one `native_ambiguous_field` followed by `native_session_bus` is measured, not a display fix. Hypothesis: inspect the underlying zbus bootstrap error rather than broadening the timeout or granting text authority. Add only opt-in connection-error evidence before a bounded Chrome probe. Owner: `docs/architecture/ime-inline-hint-preflight-2026-10-20.md`. Runtime authority unchanged.

### 2026-10-22T23:34:34.712287+00:00 — Chrome-only v119 post-managed-release document freshness

Measured v118: prefix plain, hint absent; actual document read exists only before the following key, while the early managed-release path only flushes a stale display frame. Repair only the KDE Chrome native adapter and its existing release dispatch: fresh native read after authenticated consumed release, then existing suffix display refresh. No synthetic SSI, ACK, new owner or edit route. Physical v118 receipt remains FAIL for missing hint. Owner: `docs/architecture/ime-inline-hint-preflight-2026-10-20.md`.


### 2026-10-22T23:45:18.798014+00:00 — Chrome-only actual cursor-triggered observation (v120)

Measured v119: focused source 47 PASS / 0 FAIL, graph PASS; source receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-release-observation-v119-source/result.json`. Installed engine SHA `21119e09ed5571c31db9d039e2a3343e6a2b3c1507f1ed31ac6fd4f3cf79354e`. Physical owned Chrome result `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-release-observation-v119-stderr-native-r2/result.json`: prefix plain, composing=false, hint empty; FAIL. Config/daemon unchanged. First probe lost its engine PID before receipt; stderr unavailable, no crash cause established. Same bytes under scoped stderr capture stayed alive; not a stability acceptance.

Exact physical bus ordering: Chrome queued letter press/release before previous CommitText was applied; accessibility GetText still returned `п` after managed append to `пр`. The v119 early-release hook also missed normally admitted releases. Rejected release-triggered-only design rather than adding a second unreliable wake.

Minimal v120 change: existing CursorGeometry callback wakes the same bounded native document adapter, which authenticates actual KWin Chrome PID, focused field and current admission. Cursor geometry is a wake only and never document/commit evidence. Skip if actual native snapshot is already current. Common observed-suffix prediction runs only after a new current actual read. Removed v119 release hook. GNOME callbacks and delivery/reducer/verifier/executor contracts unchanged. Source/installed/physical results pending. No full matrix claimed.

### 2026-10-22T23:55:37.879348+00:00 — Chrome v120 measured result and bounded runtime diagnosis (v121)

Source: v120 focused 47 PASS / 0 FAIL, canonical graph PASS; receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-cursor-observation-v120-source/result.json`. Runtime SHA `ca03d094ebea436c29bb6755c8e88d4b35f851f06ca627ef4179e1d48ba6331e`, display 1.0.94.2. First owned Chrome physical result: ordinary committed prefix from the first character (`пров`, composing=false), but no hint; overall FAIL. Actual native reads alternate success and `native_bus_connect`. Receipt: `chrome-only-cursor-observation-v120-native/result.json` under the same remote root.

A bounded second owned Chrome probe with syscall-only strace captured actual `clone3 = -1 EAGAIN` when a new connection thread was requested, followed by IME SIGABRT. Receipt `chrome-only-cursor-v120-connect-diagnostic/result.json`; syscall files `chrome-only-cursor-v120-connect-syscalls.*`. No document payload was traced. Parent KDE development service has TasksMax=512; measured 503 tasks after the probe, pids.events max=1310. This proves resource denial for this probe, not the cause of every earlier presentation failure. Auto-activated replacement PID1773204 uses the same bytes.

Next bounded diagnostic reuses these exact IME bytes in a separate CPU100%/MemoryMax768MiB/TasksMax32 service with stderr capture. KDE/IBus/daemon/other windows and their limits remain unchanged. No new source mechanism, delivery path, proof authority, or GNOME behavior adopted. Chrome visual hint, Tab, and geometry remain NOT ACCEPTED pending the isolated physical result. Full browser table unchanged.

### 2026-10-23T00:01:08.139064+00:00 — Chrome-only completed-readout observation (v122)

Measured v121: same v120 bytes in bounded `lay-chrome-ime-observation-v121-r2.service`, PID1785151, protected 19 processes/config unchanged. First unit launch missed the dedicated XDG cache/IBus address and exited before activation; exact-environment correction and selecting the existing Lay engine restored it without restarting global IBus. Source was not changed for this diagnostic. Receipt `chrome-only-v121-isolated-runtime-r2/result.json`. Physical receipt `chrome-only-v121-isolated-native-r2/result.json`: 7 successful actual reads in 8.506–15.236ms; no native_bus_connect and no IME exit, but hint still absent (FAIL). Chrome DOM is `пров`, composing=false. Passive AT-SPI calls prove final pre-Space reads still have only 3 characters; 4-character document is read only at later Space. Resource denial is isolated; cursor callbacks alone do not settle Chrome's accessibility cache.

Candidate v122 reuses the existing readout-completion callback, with existing generation, freshness and input-frame authority checks before any refresh, then retains the original full candidate identity check afterward. KDE-only helper requires an existing native binding and checks actual observed-suffix readout readiness instead of treating a current binding as sufficient text proof. Refresh still authenticates the actual Chrome window/peer/field and reads its real document; no timer, second queue, new ACK or delivery path. A changed actual read schedules current material and old results retain their normal discard path. GNOME branches and other client adapters are unchanged. Results pending; no display acceptance or new full matrix.

### 2026-10-23T00:14:38.487059+00:00 — Chrome actual text notifications (v123 development trial)

- v122: remote source 50/50 PASS, canonical graph PASS; installed SHA `648ccfae61384c494334719967d4ce650b8651175b4c743449a16b4604450281`, PID 1818636. Physical fresh Chrome prefix `пров` is ordinary non-composing document text, but InlineHintSnapshot is empty: client **FAIL**. Receipt: `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-readout-observation-v122-native/result.json`. One later native read reached its 20 ms deadline. No client PASS inferred from source checks.
- First failed transition remains the actual post-insertion document observation: key, cursor, and calculation callbacks can precede Chrome's accessible-text update. The v122 worker wake is removed; the common precognition worker regains its prior behavior.
- v123 hypothesis: retain the authenticated native connection and register this adapter's own bounded TextChanged subscription, using the existing native exact-selection subscription pattern. The event payload is discarded. A callback only wakes a fresh canonical desktop / peer / single focused field / current admission / actual document read. No polling, retry timer, new authority owner, synthetic SSI, commit ACK or edit bypass is introduced.
- The subscription is a transport resource in NativeDocumentBinding, canceled when its last owning binding drops. Field identity, focus serial, lease and layout must match; per-key tail changes require a new actual read, never carry an edit grant. Reuse of the already authenticated connection still revalidates bus GUID, peer PID, single focused field, editable/nonprivate state, selection, scalar counts and text. The 20 ms I/O budget is unchanged.
- GNOME and non-Chrome runtime eligibility are unchanged. New regression tests distinguish a permitted read wake after a key from stale focus/lease/layout/field and GNOME refusal. Source, runtime, client and visual geometry gates remain separately pending. No full browser matrix or release claim.
- Harness2 task `20261023T000604Z-52f12b34` (gpt-6.1-sol/xhigh) failed at its single base-call 240 s timeout, with no output and no review score; this is not a review acceptance. A smaller follow-up review will inspect the native callback lifecycle.

- 2026-10-23T00:16:20.876137+00:00: v123 first compile correctly rejected the recursive observer/adaptor future without an explicit Send contract; no runtime installation. The registration boundary is now explicitly boxed + Send, retaining bounded native read/drop contracts. Source rerun uses a separate v123-r2 receipt.


### 2026-10-23T00:34:50.687953+00:00 — v123 failed notification, v124 compatible registration

Source v123-r2: 51/51 focused tests and architecture graph PASS; candidate and
installed SHA-256 `17afed0d29d034456300812fbb16370990031c2e163957196703ef9ab52eae55`,
engine PID 1872068. Three owned normal Chrome field-1 probes retain ordinary
typed `пров` but no suffix: native FAIL, not acceptance. Read latency from the
first probe was 7.387–17.389 ms for six successful reads; hint latency absent.
Receipts: `/home/e/projects/lay-development-runner/kde-install-control-20261020/`
`chrome-only-readout-observation-v123-r2-source/result.json`,
`chrome-only-readout-observation-v123-deployment/result.json`, and
`chrome-only-{bound-text,text-signal,signal-lifecycle}-v123-native/result.json`.

The first failed transition is registration, not Chrome's text payload: the
installed AT-SPI registry 2.44 rejects the three-argument `sass` RegisterEvent
request while returning an empty reply. Remote journal confirms three
`got RegisterEvent with invalid signature 'sass'` warnings. Official tag
AT_SPI2_CORE_2_44_0 registry.c accepts only `s` or `sas`. Passive all-signal
monitor showed no EventListenerRegistered or TextChanged for that request.
The v124 trial uses the backward-compatible two-argument `sas` ABI only for
the native text observer. Its exact sender/path match and canonical field,
focus, lease, layout, fresh-read and edit checks remain unchanged. Existing
selection delivery is outside this trial and is not modified. GNOME code is
unchanged. Source, installed and physical v124 gates pending. Full matrix
remains 100 PASS / 76 FAIL / 144 NOT_TESTED of 320.

2026-10-23T00:37:54.035328+00:00: first v124 source run: 51 PASS / 1 FAIL, no install.
The new protocol test compared zvariant structural display `(sas)` to D-Bus
wire display `sas`. Use the documented `to_string_no_parens()` for the
wire assertion; registration code and compatibility contract are unchanged.
Receipt `chrome-only-registry-abi-v124-source/result.json`; r2 pending.


### 2026-10-23T00:51:08.780821+00:00 — Chrome registry ABI root cause and v124 physical result

- Installed AT-SPI registry 2.44 rejects RegisterEvent signature `sass` but returns an empty reply; its journal confirms `got RegisterEvent with invalid signature 'sass'`. Exact upstream 2.44 registry.c supports `sas`/`s`. v124 uses the compatible two-argument `sas` body; exact sender/path signal filtering is unchanged.
- Source: remote `chrome-only-registry-abi-v124-r2-source/result.json`, 52/52 exact checks and canonical architecture graph PASS; source closure ba42ab9c35668fda468058148dbba4d1938971961187eef57b919ae99f860ac9. Earlier first-attempt test failed because zvariant Display wraps top-level types; actual wire signature assertion uses to_string_no_parens. Failed receipt retained.
- Installed engine SHA-256 86a3f9a058610c6f4f7ba01ef7224e4174e1b566bc8d63f0fae62e62a1b41b47; PID 1935224, unit lay-chrome-ime-candidate-v124.service, version 1.0.94.2. Both activation paths and running bytes verified; daemon/tray/config/protected apps unchanged. Deployment receipt: remote chrome-only-registry-abi-v124-deployment/result.json.
- Native ordinary input: actual DOM `пров`, composing=false, selection [4,4], separate hint `ерка`; screenshot has no underline, selection or gap. Tab produced `проверка `; actual native TextChanged signals were observed on the bound Chrome field. Receipt chrome-only-registry-abi-v124-native/result.json. The old 7.86ms metric starts after a key gap and is not end-to-end latency.
- Native contenteditable: actual hint appears in 51.73ms upper-bound observed time from final keydown; Tab produced `проверка` plus U+00A0 (Chrome rich-text trailing-space representation). The diagnostic's literal U+0020 wait falsely times out at 1218.86ms; that number is not product latency. Correct diagnostic accepts exactly one U+0020 or U+00A0 and retains raw DOM. Receipt chrome-only-registry-abi-v124-rich-native/result.json.
- Harness2 USED: lay2 task 20261023T001629Z-628ade67, gpt-6.1-sol/xhigh, status ok, eight calls. Frozen v123 review identifies retained completed observer, missing uniqueness on connection reuse, and no post-read field focus validation. v125 will address all three locally in the KDE native-document adapter, within the existing 20ms deadline. No GNOME/delivery/admission/reducer/verifier/ACK contract changes.
- Independent effect-boundary inspection: observe_document_snapshot installs actual native text; observe_visible_postcondition only verifies an existing pending operation against matching field/token/epoch and actual expected text. commit_observed_literal_preedit retains all existing exact-owned-preedit/admission/privacy/scope/actual-tail gates before the existing composition commit. The notification itself supplies no proof, ACK, SSI capability, edit permission or document payload.
- Scope: two short Chrome fields only. Remaining Chrome fields/modes and focus-switch lifecycle remain NOT_TESTED for these bytes; full matrix unchanged (Firefox 92/68/0/0 of160; Chrome8/8/0/144 of160). No release, updater or global desktop claim.
- Evidence root: /home/e/projects/lay-development-runner/kde-install-control-20261020/. Local screenshot: /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-only-registry-abi-v124-native/prefix.png.


### 2026-10-23T01:00:28.683556+00:00 — v125 source/installed and 14-cell native failure classification

- Source 54/54 PASS including real completed-task liveness and cancellation regressions; architecture graph PASS. Engine 42d4220e63dcc01aacf47c975a6e9f51f05e6b11a694f8216941c84ab8ae3982 installed as PID1981828, lay-chrome-ime-candidate-v125.service, 1.0.94.2. Protected20 processes/config/tray unchanged. Receipts chrome-only-observer-review-v125-source/result.json and chrome-only-observer-review-v125-deployment/result.json.
- Physical 14-case Chrome check: 4 PASS /10 FAIL, retained at chrome-only-ten-field-v125-native-summary/result.json. Normal text/URL/textarea and private rich passed. Search/tel/rich/plain/iframe-rich can retain composing=true; email/iframe-input/fullscreen rich can lack suffix. These are failures, not acceptance. All per-case restoration checks pass.
- Successful-case upper-bound observed hint median52.18ms/p95 52.38ms (n4), Tab median29.44ms/p95 34.17ms (n4). Failed-case 1.2s deadline waits are not product latency measurements. The small successful subset cannot characterize all fields.
- First shared mechanism: discovery/read deadlines are intermittently exceeded; later calls can observe GetText/count from the previous composition update while CaretOffset already includes the next character (search trace: text `п`, count1, caret2; later `пр`, count2, caret3). checked_snapshot correctly rejects these inconsistent observations.
- v126 hypothesis/minimal implementation: batch independent metadata, caret/selection/count recheck, and final focus/privacy metadata queries on the existing native connection. All checks still required, actual text still read only after initial privacy/focus checks, same20ms deadline/no polling/retry/cache/capability/ACK changes. Connection-reuse uniqueness and post-read field revalidation from Harness review remain. Run same54 source checks and same14 physical cases.
- Canonical/source verification is remote and guarded. No GNOME or other client changes; full320 browser matrix remains100PASS/76FAIL/144NOT_TESTED.


### 2026-10-23T01:08:31Z — v126 build-only correction, no client verdict

The first v126 release compile rejected futures_lite references: this existing
crate was dev-only, so the 54 passing test builds did not prove the production
binary could compile. Retain the failed receipt at
chrome-only-batched-native-v126-source/result.json. Move the same version-2
dependency into normal dependencies (no new package/version/lock change).
The independent RPC batching remains confined to the KDE native Chrome reader;
all original privacy/focus/uniqueness/scalar/deadline guards remain. The guarded
remote repeat uses chrome-only-batched-native-v126-r2-source/result.json.
No install/client claim is made while that build runs.


### 2026-10-23T01:16:47Z — v126 physical evidence, v127 observation-gap regression

- v126-r2: remote 54/54 source and architecture PASS; installed SHA b8b0a6e0701b3ca27d23b709e3258406350607024b5486114b74da021fba62c6, PID2045328. Remote compiler source closure06dbd45ff6d500f8291698ecac6a4696cba59d8c2edad5210a8ebafab6a43e53. Source and deployment receipts chrome-only-batched-native-v126-r2-source/result.json and chrome-only-batched-native-v126-deployment/result.json.
- Same14 native Chrome scenarios:7PASS/7FAIL. Successful subset hint median51.99ms/p9553.66ms (n7), Tab median34.07ms/p9534.88ms (n7). Timeouts in failed cases are not latency samples. Receipt chrome-only-ten-field-v126-native-summary/result.json. No full browser matrix improvement inferred.
- After a transient deadline/incoherent document read, the adapter currently destroys its own notification subscription and revokes the word as though an input key were missing. That conflates absent text evidence with an input gap; later actual text cannot wake the removed observer.
- Reproduced the contract failure before the fix: exact remote regression fails0PASS/1FAIL at the continuation assertion; chrome-only-observation-gap-v127-tdd/result.json is EXPECTED_REGRESSION, not product acceptance.
- v127 preserves only the same admitted field transport on deadline/document-change/incoherence. observe_document_snapshot(None) advances revision and invalidates document-derived edit evidence. Normal literal input retains the existing canonical key path; no old snapshot is used for edits. Identity/privacy/admission/selection loss still fully revokes. Add selection-specific error so a real selection cannot be mistaken for an incoherent read. A subsequent full actual read must restore evidence, not the notification payload.
- Local/remote source manifests show formatting-only differences outside KDE. Keep local GNOME bytes untouched; exact remote compiler inputs and differing files are archived under chrome-v126-remote-source in the local development evidence root. Tested source is the pinned remote workspace, not a false claim of local byte identity.
- v127 source/install/client pending. GNOME and other clients remain unchanged; full320 matrix100PASS/76FAIL/144NOT_TESTED.


### 2026-10-23T01:28:10.931350+00:00 — v127 physical result and v128 install-refusal diagnosis

- v127 source: 56/56 selected checks and architecture graph PASS; source closure 0aa5cf529c3b68d65d938d59e589d3562ee43e29ebc681ea452197326a2521d5. Installed PID2089461, SHA9207858f7ea7898ba12aab6390a6b52f252e08393100e68cdb6d6837e9b3a74d; both entrypoints verified, protected20 apps/config/tray unchanged. Receipts chrome-only-observation-gap-v127-source/result.json and chrome-only-observation-gap-v127-deployment/result.json.
- Native bounded14-case result: 10 PASS /4 FAIL, chrome-only-ten-field-v127-native-summary/result.json. Search and iframe-rich retained composing=true; ordinary rich lacked suffix. Email accepted the word but lacked trailing whitespace in DOM; distinguish HTML email value sanitization from a product failure before correcting that assertion. All restoration checks passed. Full320 matrix unchanged.
- Successful subset only: hint median52.373ms/p95 77.449ms, Tab median25.107ms/p95 35.250ms, n10. Failed waits excluded from product latency. No release or all-client acceptance.
- First remaining unresolved transition: a successful actual read can be followed by a refused install/key, with no existing reason trace. v128 adds metadata-only refusal tracing inside KDE native_document::install_native_document, preserving all guards and behavior. It is a diagnostic build, not a claimed fix. Native source/installed/physical gates pending. No GNOME or other-client source changes.


### 2026-10-23T01:44:31.610531+00:00 — v128 diagnostic result and v129 literal-transfer gate trace

- v128 is metadata-only over v127. Remote56/56 checks and graph PASS, compiler closure09e58a38f940b78d7a50964c8fa992d9718a668ea65ab96115008cd65f625440; installed PID2131179 SHA31ef785e93b701f0da796a1e27e5eeb119475da568c24872c1499fc7844221ad. Receipts chrome-only-install-trace-v128-{source,deployment}/result.json. Protected20 apps/config/tray/daemon/IBus unchanged.
- Native14-case result9PASS/5FAIL; chrome-only-ten-field-v128-native-summary/result.json. No improvement inferred from a diagnostic build. Successful n9 hint median52.600ms/p9583.315ms; Tab median24.630ms/p9534.731ms. Failed waits excluded. Full320 matrix remains100PASS/76FAIL/144NOT_TESTED.
- Email install refusal is now measured: desktop identity changed, while accessibility bus/owner/application/field still match. Canonical KWin local connection lifetime changes after failed observations; this is not proof of physical focus theft. Keep all identity refusal guards.
- Email oracle corrected narrowly: HTML email sanitizes ASCII whitespace (WHATWG input email-state). A missing DOM separator may count only with a fresh post-Tab native input event carrying exactly the delivered suffix+separator. Old receipts remain unchanged.
- Same-window focus-cycle v128 physically reproduces prefix composition despite multiple successful actual snapshots with matching scalar counts. Receipt chrome-only-focus-cycle-v128-native/result.json, transition_pass=false, restoration all true. Therefore deadline alone is insufficient as a root. v129 logs existing literal-transfer gates and focused candidate cardinality only; no authority, timeout, GNOME or other-client behavior change. Build/install/native pending.
- Harness2 task20261023T013040Z-a5285e30 produced a frozen7/10 review; final report pending. Findings distinguish actual read from installation, subscription liveness and late known-start scheduling. Review is static evidence only, not a physical result.


### 2026-10-23T01:55:09.898476+00:00 — Chrome v129 diagnosis and v130 transport-mode repair

Scope remains remote KDE Chrome only; GNOME is a read-only reference. v129 source/architecture passed 56/56 and installed SHA-256 `95da37ffa56747588f4c6266e33b85b36eedf16b40714a087fe423127ce0dd39` (PID 2196193). The same-window text/rich/iframe-rich/textarea/text-return probe passed the first field only; four subsequent fields retained the typed prefix in composition. Every failing literal-transfer observation had current admission/scope/native binding, exact owned tail, visible clean preedit and end caret, but `managed=false`.

First failed transition: `install_context_activation` preserves literal preedit acquired before Ready, then clears `word_input_mode`. The existing literal-commit helper correctly refuses that unset mode. v130 settles only an unset mode in the KDE native Chrome adapter after fresh actual data matches the complete owned literal tail, using the existing input-mode selector. An existing terminal mode is never migrated. The common commit helper, admission/reducer/verifier/executor and GNOME source remain unchanged. A regression first failed with `None` instead of `ManagedCommit` (expected red receipt); the completed test also requires exactly one literal CommitText, no deletion, unchanged token and no document-edit proof after commit. Negative cases cover missing/stale/mismatching/selected/unowned input, established terminal mode and GNOME.

Evidence: `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-focus-cycle-v129-native/result.json`; red TDD `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-preserved-mode-v130-tdd/result.json`. v130 source/build/install/physical acceptance are pending. Native selection, ACK and capability flags are unchanged. Full browser matrix remains Firefox 92 PASS/68 FAIL, Chrome 8 PASS/8 FAIL/144 NOT_TESTED of 320 overall.


### 2026-10-23T02:17:53.797168+00:00 — v130 result and v131 late-known display recovery

- v130 remote source/architecture: 58/58 PASS; source closure a1f6ff8d840ef67f16fb6619b2c3c31c12fc3ccc344527ecd7b434fc39b4e42e. Installed PID2229434, SHA5481a1be18c8a2cbd9e4c34d77c412b6c877a6c82f4d4db5466076877670ebd9. Protected20 apps/config/tray/daemon/IBus unchanged. Receipts chrome-only-preserved-mode-v130-source/result.json and chrome-only-preserved-mode-v130-deployment/result.json.
- Physical same-window five-field cycle: first run all five prefixes left composition, but rich/iframe-rich/text-return lacked hints. Second diagnostic cycle still retained composition in iframe-rich and textarea. Neither cycle passed. First-cycle successful hint/Tab checks cover text and textarea only; no final visual acceptance is claimed. Both probes restored state. Receipts chrome-only-focus-cycle-v130-native/result.json and chrome-only-focus-cycle-v130-complete-trace-native/result.json.
- Probe trace extraction was incomplete: set subtraction discarded repeated lines; byte-offset replacement also failed when the existing 500KiB log compacted. New helper uses an ordered initial-tail anchor, preserves duplicate events, and marks a missing/nonunique anchor incomplete. Product logger unchanged; DOM/screenshot evidence remains separate.
- Next first failed display transition is source-supported: a late known-word actual snapshot can yield a valid canonical input frame with no composition and pending=false after literal transfer cancelled the previous task. Common refresh_observed_suffix_precognition does not seed that state. v131 confines the repair to KDE native Chrome: require current admission/native actual unselected word matching the owned tail, obtain the unchanged canonical frame, and call the existing visible-input scheduler. The binding coalesces the exact last requested display frame only; token/owner changes do not reuse it. No synthetic pending/SSI/ACK/capability or edit grant. Existing unknown-start branch and all common/GNOME code are unchanged.
- The first v131 source attempt failed59/60: the new fixture left the default text backend uinput, so no hint worker was enabled. Correct the fixture to actual IME configuration, do not alter product eligibility. The corrected narrow red run disables only the new scheduler bridge and fails at0 instead of1 scheduled worker, as required: chrome-only-late-known-v131-r2-tdd/result.json. The guarded v131-r2 build and physical acceptance are pending.
- Harness2 USED: lay2 task20261023T013040Z-a5285e30, gpt-6.1-sol/xhigh, statusok,8 calls,0 failed calls/fallbacks. Report /home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261023T013040Z-a5285e30/report.json. Frozen adapter review7/10 distinguishes read/install, subscription liveness and the conditional late-known scheduling gap. It does not review v130/v131, run tests, or certify live Chrome; independently verify those changes.
- Scope: remote KDE Chrome only. No release/push or other-client acceptance. Full320 matrix unchanged: Firefox92PASS/68FAIL; Chrome8PASS/8FAIL/144NOT_TESTED.

### 2026-10-23T02:38:46Z — v131/v132 installed evidence; Chrome remains unaccepted

- v131 corrected source and architecture checks passed60/60. Installed SHA880b5af4 (full digest in chrome-only-late-known-v131-r2-deployment/result.json). The focus-cycle still failed. Later canonical KnownStart frames were mainly after Space, so the late-known scheduling repair alone does not explain or fix missing active-word hints. No physical acceptance is claimed.
- v132 removes the KDE native display callback's requirement for a pre-existing native binding. An actual cursor callback can now establish the first binding through the unchanged authenticated, bounded native read. Previously a missed initial read left no binding, no subscribed wake and a callback that refused to try. No timer, extra authority, timeout, GNOME or other-client change.
- v132 remote source/architecture60/60 PASS, source closure2e476f051760bd52fe085f7a7c511378f0b1a8e8ad04e20ef46bd453ce5613e8. Installed2026-10-23T02:32:18.349178+00:00, PID2343180, unitlay-chrome-ime-candidate-v132.service, version1.0.94.2, SHA4d2963d2141f944a27506e602d45972d47d08935dc2995ae90f4c31937db00d3. Protected20 processes, configuration, tray, daemon and global IBus unchanged. Receipts chrome-only-cursor-bootstrap-v132-source/result.json and chrome-only-cursor-bootstrap-v132-deployment/result.json.
- Physical same-window text/rich/iframe-rich/textarea/text-return cycle: all5 actual prefixes composing=false; hint plus exact Tab acceptance3/5 (text, rich, textarea). iframe-rich and text-return had no hint. Successful observed hint upper bounds279.086/44.518/50.861ms and Tab34.489/34.516/25.372ms. Failed1.2s waits are not product latency. Receipt chrome-only-focus-cycle-v132-native/result.json; ordered trace extraction and restoration complete.
- Visual evidence is still FAIL: prefix DOM is `пров` and hint is `ерка`, but the overlay can begin one character early and cover the final typed letter. Local inspected screenshots chrome-v131-prefix-0.png and chrome-v132-prefix-0.png under /home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/. Underline removal alone is insufficient. Do not count DOM or source success as visual acceptance.
- Next bounded investigation: confirm whether actual current native text fails the UnknownStart display-only readout predicate; inspect stale caret geometry separately. Preserve UnknownStart lineage/count/token and all whole-word edit gates. No runtime authority migration or full-matrix claim. Full320 evidence unchanged: Firefox92PASS/68FAIL; Chrome8PASS/8FAIL/144NOT_TESTED.


### 2026-10-23T02:53:12Z — v133 bounded readout and post-commit geometry trial

The v132 one-field settle probe confirms the hint rectangle remains after the third character for at least350ms while actual DOM has four ordinary characters. It is not only an immediate-screenshot race. Receipt chrome-only-geometry-settle-v132-native/result.json. Existing native terminal hint presentation already asks the client for fresh geometry with an empty HidePreedit lifecycle; reuse that exact output for an independently current native managed Chrome word. No computed character-width adjustment or suffix composition.

The retained acquisition prefix exceeds this UnknownStart lineage's observed-key count. New regression uses an actual CommitText for the next character plus a fresh actual native snapshot, and fails the previous readout gate despite exact managed text. The KDE predicate now requires BOTH the current admitted native word and existing exact post-CommitText managed proof. The common retained-count guard consults this display/append witness; all other snapshot/boundary/privacy/token checks and exact whole-word count checks remain. No lineage count/completeness or edit authority changes. Common presentation helper is renamed consistently; GNOME files and behavior remain unchanged. Decision updated in docs/architecture/decisions/2026-10-23-kde-chrome-native-text-notification.json.

Red evidence: initial diagnostic selected0 tests and was explicitly rejected as UNEXPECTED_RESULT (no PASS). Corrected discovered module route executes exactly both new positive regressions; both fail at their intended readout/geometry assertions, installed bytes unchanged: chrome-only-readout-v133-r2-tdd/result.json. v133 selected71 source tests and canonical graph PASS,11.55s test execution. Negative cases require fresh actual text/revision, no selection, unchanged focus/lease/layout/privacy and KDE. Release build, installation and physical acceptance pending. Full320 matrix unchanged100PASS/76FAIL/144NOT_TESTED.


### 2026-10-23T03:13:13.837553+00:00 — v133 physical rejection; bounded native character geometry v134

v133 selected71 source/architecture checks passed, but installed PID2412141 SHA f722cba67cec9d32e7aca0db2549f76c87b790dc411e0b101a3244b3d11e7657 fails the physical five-field Chrome cycle: all ready=false, four rect=None and a stale fifth suffix. Receipt chrome-only-focus-cycle-v133-native/result.json. The common terminal HidePreedit lifecycle does not cause Chrome to report post-commit geometry; reject this Chrome trial and restore the terminal-only helper. Keep the independently guarded UnknownStart readout repair. No client acceptance is claimed.

A read-only focused-field diagnostic returns actual text/caret but initial zero-sized character bounds. After the first character-extents query, measurements at60ms,200ms,500ms give final character [67,285,11,21], endpoint78; empty-range and at-caret queries remain zero. Receipts chrome-only-native-caret-v133-{native,settle-native,offset-native}/result.json. Component [28,278,545,35], focused editable field is VISIBLE and SHOWING. This supports querying actual last-character geometry, not a guessed width or a zero-range API. Chromium primary reference: https://raw.githubusercontent.com/chromium/chromium/main/ui/accessibility/platform/ax_platform_node_auralinux.cc (GetCharacterExtents enables inline text boxes). These diagnostics alone do not establish product latency or acceptance.

v134 trial adds one optional character-bounds query to the existing bounded KDE Chrome actual snapshot, retains geometry with that exact snapshot/field/token/lease/layout/tail, and discards it when a result reuses transport. Native geometry suppresses the stale IBus rectangle; missing/zero/invalid bounds hide the projection. It does not change actual document validity, edit admission, reducer/verifier/executor, capability/ACK/SSI, text delivery, GNOME or other-client policy. Existing ordinary native notifications provide updates; no added timer/retry/service. Source/build/install/physical gates pending. Full320 evidence unchanged100PASS/76FAIL/144NOT_TESTED.


### 2026-10-23T03:37:03.613127+00:00 — v134-r2 installed Chrome evidence and v135 review corrections

v134 initial compilation failed comparing the NativeSnapshot wrapper to a text snapshot; no installation occurred. v134-r2 repaired the comparison and selected72/72 source tests plus canonical architecture PASS. Receipt chrome-only-native-geometry-v134-r2-source/result.json; source closure82eba0235bfcedc74870b436bc0671f6396531a1c10fdab741b9d7b8a992f649. Installed only the owned development IME PID2503399, SHA94970cce6c2cea64bb1cbb6824d04a35c5320bdecc50db4d00e8e5adec02d542, display1.0.94.2. Activation/duplicate bytes match;20 protected processes, config, tray, daemon and global IBus unchanged. Receipt chrome-only-native-geometry-v134-r2-deployment/result.json.

Physical KDE Chrome only: the five-field focus/return cycle passes5/5, with actual prefix out of composition, fresh suffix/coordinates, exact Tab result and a single separator. Ten normal-window field types pass10/10; incognito text/rich/iframe-rich pass3/3. Hint observations: five-cycle50.909–79.064ms, ten-types45.450–107.771ms, incognito52.001–54.364ms; Tab24.172–45.281ms across these runs. These include probe/transport observation overhead, not isolated renderer latency. Screenshots prefix-0 and prefix-2 from the five-cycle were independently viewed: plain un-underlined prefix, joined visible completion. Receipts chrome-only-focus-cycle-v134-r2-native/result.json, chrome-only-ten-types-v134-r2-native/result.json, chrome-only-private-v134-r2-native/result.json. Ordered trace anchors are complete; config/engine/daemon restoration passes.

Fullscreen passes2/3 and FAILS iframe-rich: actual DOMпров/composing=false but stale suffixосто with rect=None. Three20ms read deadlines precede a later install_refused/field_identity_changed; application,bus,owner,field all match but canonical desktop lifetime differs. This is an observed timeout/lifetime rejection, not evidence of physical focus theft. Receipt chrome-only-fullscreen-v134-r2-native/result.json. Do not ignore desktop lifetime or weaken admission/identity to hide it. v134 is not final Chrome acceptance. Full320 matrix remains100PASS/76FAIL/144NOT_TESTED.

Harness2 task20261023T032145Z-c4544391 is still running (gpt-6.1-sol/xhigh). Its frozen base review gives6/10 with three independently verified source findings: the outer selection preflight still requests geometry, real cursor callbacks can skip missing geometry once readout is current, and geometry can finish after the last field/privacy checks. This preliminary review is not the task's final report and does not cover v135.

v135 corrections are confined to KDE native_document: propagate the geometry flag through the entire selection preflight (false); complete geometry and revalidate actual text/caret/selection before the final focused-field/privacy checks; allow an existing real cursor callback to read missing native bounds despite current readout. Same20ms bound, no timer/retry/extra observer, synthetic callbacks or authority widening. New private p2p AT-SPI test peers hold geometry while changing field/privacy/text/caret/selection, prove zero geometry calls for edit snapshots, and exercise bounded required-text/geometry failures. Existing managed fixture covers missing/ready/stale geometry callback eligibility. Source/build/installation/physical gates for v135 are pending.


### 2026-10-23T03:48:57.656314+00:00 — v135-r2 source, installation and fullscreen failure; v136 bounded observation trial

v135-r2:75/75 focused source tests and canonical architecture PASS; closure54b2385212ae01a829d8802d19ceb95b7fc4eaf2a0ac0094b12e10eb2ef5a19b. Privacy is checked before every text read, including post-geometry revalidation; held-geometry privacy race test asserts zero private text reads. Installed only the owned development engine PID2578781, SHA72d8856d177dba70ea0974e6881db49b3022150d3b40abc3fabd9205ff3d3037, display1.0.94.2.20 protected processes/config/tray/daemon/global IBus unchanged. Receipts chrome-only-geometry-order-v135-r2-source/result.json and chrome-only-geometry-order-v135-r2-deployment/result.json.

Physical fullscreen Chrome: text/rich pass with fresh suffix/native bounds/plain DOM prefix and exact Tab; iframe-rich FAILS with native_deadline then canonical desktop identity lifetime rejection. Complete trace and restoration; receipt chrome-only-fullscreen-v135-r2-native/result.json. Independently viewed prefix-0 screenshot: typed prefix ordinary and joined suffix, no underline. The full320 matrix remains100PASS/76FAIL/144NOT_TESTED. v135-r2 is not final Chrome acceptance.

Passive native bus timing identifies GetNSelections13.118ms and GetState/GetRole~7.2ms responses inside the same20ms total bound as two canonical KWin observations. v136 trial separates actual-document observation40ms from unchanged edit/subscription20ms. No identity bypass, retries, new wakeup, admission timeout or authority change. Decision2026-10-23-kde-chrome-observation-budget.json records the latency tradeoff and physical gate. Source/build/client verification pending. GNOME and all other clients untouched.


### 2026-10-23T04:26:27.550003+00:00 — v136 measured admission expiry; v137 Chrome-only timing trial

v136 source75/75 and canonical architecture PASS. Installed development PID2609412, SHA564b5c072b9b72f51fa4e20b16aa29bfda9a2ba6d6b5b300365b990230214dc9, source closurec8726c6e445dc20cdeb8b62c10e2db4f214ea7893595ffed179c939854e0775b. Protected20 processes/config/tray/daemon/global IBus unchanged. Receipts chrome-only-observation-budget-v136-source/result.json and chrome-only-observation-budget-v136-deployment/result.json under /home/e/projects/lay-development-runner/kde-install-control-20261020.

Physical Chrome: first fullscreen3/3, normal10/10, private3/3 and focus-cycle5/5 PASS; cold fullscreen repeat2/3 with iframe-rich FAIL. Total23/24, not complete acceptance. Its actual prefix remains composing/underlined; fresh inline frame is empty. The exact marker delay is61.488ms against50ms, not a geometry or identity rejection. Failure retained in chrome-only-fullscreen-cold-repeat-v136-native/result.json and prefix-2.png. Additional passive-wire fullscreen run3/3 PASS, chrome-only-marker-wire-v136-native/result.json; wire arrival and observer ingress agree within100us for the observed markers, but the expired marker was not recaptured, so internal IBus cause remains unknown. Never replace the prior failed receipt with this pass. Full320 matrix remains100PASS/76FAIL/144NOT_TESTED.

Harness2 USED task20261023T032145Z-c4544391 finished ok/ok,8 calls/no failures/no fallback, source unchanged, frozen-v134 review6/10. Report at /home/ubu/.local/state/harness2-codex/projects/lay2/tasks/20261023T032145Z-c4544391/report.json. Independent source verification confirms the three requested fixes in v135/r2: no geometry through selection preflight; real callbacks may refresh missing geometry; final field/privacy/text/caret/selection validation follows geometry, with private-text race tests. That frozen review does not certify v136/v137 and experience-library entries stayed empty.

v137 pending: reuse the same adapter acquisition with an explicit finite deadline selected only after a fresh canonical KDE observation identifies the actual Chrome executable. Chrome100ms; defaults/native-ID/GNOME remain50ms. The classification uses existing20ms native I/O bound; no retry/wake/queue/cache or new edit authority. Other KDE compatibility clients retain their deadline but may incur the additional bounded focus observation; their physical latency is outside this Chrome-only scope. Decision2026-10-23-kde-chrome-activation-budget.json records this tradeoff and supersedes only the earlier no-admission-budget-change statement. Source, installed-runtime and physical proof for v137 remain PENDING.


### Chrome activation request ordering trial — 2026-10-23T04:37:12.137353+00:00

v137 source: 157/157 selected checks and canonical architecture PASS; installed compiler artifact SHA-256 `52b5377dc6468e8a0cee968905b8835f9181593ce5f0b26daf1e88fa3e603e1c`, PID 2724331, version 1.0.94.2. Receipt: `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-activation-budget-v137-source/result.json` and `chrome-only-activation-budget-v137-deployment/result.json`. Config, tray and protected process identities preserved; only owned development IME replaced.

Physical fullscreen Chrome: 2 PASS / 1 FAIL, receipt `chrome-only-fullscreen-v137-native/result.json`. Text and rich field passed hint/Tab; iframe produced `ров` instead of `пров`. No activation expiry. Actual trace: first letter serial106 ingress Passive before FocusIn102 completed its timing classification; request10 was created afterward. Ready had no exact pending-literal receipt for that earlier letter, so installation discarded it. This is a new request-ordering regression, not a successful client acceptance. Historical browser matrix unchanged.

v138 trial moves the bounded KDE timing classification into the existing acquisition worker AFTER synchronous begin_request. The same request/reducer/Get/nonce/marker/expiry and literal receipt checks retain authority; no receipt is fabricated or relaxed. A delayed-selector regression must prove the first letter belongs to that acquisition and survives Ready. GNOME keeps the original no-probe path. Physical scope remains Chrome only; other clients untested. Source/build/installation/native verdicts for v138 remain PENDING. Decision: `docs/architecture/decisions/2026-10-23-kde-chrome-activation-budget.json`.


### Chrome queued compatibility focus trial — 2026-10-23T04:59:04.498150+00:00

v138-r2 source 158/158 PASS and installed SHA422e08ba7e8be8dfbfea9e7e4458ba123e4723dd252cb6efd89342a31c5d8ea8 are not client acceptance. Fullscreen 3/3 PASS, normal 9/10 PASS: iframe-input retains the full literal `пров` in composition but shows no suffix. Native trace requests36–39 are revoked during queued FocusIn/FocusOut processing, without expiry or accepted marker. First failed transition: a delayed obsolete FocusIn creates a request after a newer FocusOut ingress; final FocusIn revokes the duplicate pending request. Private/focus-return/cold-repeat were stopped and remain NOT_TESTED for v138-r2.

The real p2p regression reproduces the old defect (EXPECTED_RED, 2026-10-23T04:59:04.498150+00:00; exact receipt `/home/e/projects/lay-development-runner/kde-install-control-20261020/chrome-only-queued-focus-v139-red/result.json`). Trial: retain one reducer/stamp authority, publish focus metadata while holding its existing reducer lock, refuse superseded KDE platform-timing compatibility callbacks atomically before request mutation; keep the GNOME/default/native-ID API semantics and all marker/expiry rules. No new cache/queue/owner. Source, installed and physical verdicts for this trial remain PENDING. Historical failures are retained.

Harness2 task `20261023T042842Z-9b5aeab8` is USED, completed status ok, 8 calls / 0 failed / no fallback. Frozen v137 review HOLD6/10 found request-before-classification ordering and scope-cost concerns; it does not certify v138/v139 or client behavior.


### Chrome full lifecycle refusal trial — 2026-10-23T05:26:32Z

v139-r2 source160/160 and architecture PASS; installed development PID2860528, SHA926f63989037f718e6cbeb7842fe871ac3fe6f75ad41ddce64c40c4b2754b73d, source closurec37caef853d6021a7a2b95353d794aeca77fd9a61f0117e223892869a9417808. Chrome-only native24/24 PASS (normal10, private3, fullscreen3, focus-cycle5, cold fullscreen3), complete trace/restoration. Hint median51.23ms/p95 106.62ms; Tab34.73/44.84ms, including observation overhead. Initial iframe-input screenshot masks the last typed letter; follow-up screenshots at150ms/600ms show the full ordinary prefix and adjacent suffix. Preserve the anomalous frame; its cause is NOT established. Receipts: chrome-only-activation-budget-v139-r2-source/result.json, chrome-only-activation-budget-v139-r2-deployment/result.json, chrome-only-{normal,private,fullscreen,focus-cycle,fullscreen-cold-repeat}-v139-r2-native/result.json, chrome-only-v139-r2-iframe-pixels-native/result.json. The full browser matrix remains100PASS/76FAIL/144NOT_TESTED of320. No full-matrix or other-client acceptance.

Harness2 USED20261023T050346Z-c702884a failed its240s base call without a verdict. Task-local600s limit is used by still-running USED20261023T051104Z-f89a405c; its frozen base review HOLD6/10 flags stale full-callback cleanup. Independently verified actual caller: SupersededFocus still reaches finish_focus_in; missing metadata calls fail_context_activation against the currently installed owner. New real p2p full-lifecycle regressions FAIL3/3 on unchanged v139 engine source at2026-10-23T05:26:12.218939Z (chrome-only-queued-lifecycle-v140-red/result.json), proving successor-work cancellation.

v140 trial propagates a distinct ignored observation through the existing KDE compatibility FocusIn callback. Missing/evicted metadata and superseded ingress cannot revoke the current owner or run finish_focus_in cleanup. Existing bool/native-ID/default API and reducer/Get/marker/expiry authority remain; no new cache, observer, owner or delivery route. Three regression tests cover retained/revoked/evicted metadata with successor Pending, Ready and Installed, checking request/fence/ready/token and local work/snapshot preservation. Source/build/install/native gates remain PENDING. This trial changes shared lifecycle glue only for the KDE compatibility refusal; it does not prove other-client runtime behavior.

Errata preserved separately: prior prose red timestamp04:59:04 was the recording time; the actual v139 red receipt is04:57:17.535568Z. v138 deployment reused a review-field count157; its actual source count is158. First v139 compilation failed before installation; v139-r2 corrected the existing5-argument API wrapper and compiled160 tests. Historical receipts are not rewritten.


### Chrome v140-r2 focused development verification — 2026-10-23T05:40:52.712505+00:00

Chrome-only KDE development artifact1.0.94.2, PID2957531, SHA`b8249005a395273c44a35ba1b3c194e6060d8d37489d7f93eefae36c2c1ccd3a` installed. Source163/163 and canonical architecture PASS; native Chrome24/24 PASS across ten field types/private/fullscreen/focus-return/cold repeat. Ten first-ready screenshots show ordinary prefix and adjacent unadorned suffix. Hint median52.40ms/p95 82.99ms; Tab34.58/35.52ms. Full matrix remains100PASS/76FAIL/144NOT_TESTED of320; no other-client or release acceptance.

Full evidence and retained cached-test erratum: [owning display document](../architecture/ime-inline-hint-preflight-2026-10-20.md), section “Chrome v140-r2 focused development verification”; aggregate `/home/ubu/.cache/lay/development/browser-final-fixes-20261018/shift-hint-20261021T1242Z/chrome-only-v140-r2-acceptance.json`. Harness2 USED`20261023T051104Z-f89a405c` finished8/8 calls/no fallback, frozen-v139 HOLD6/10. Both caller-cleanup concerns were independently reproduced and repaired in v140; no repeat review score claimed. GNOME-specific files unchanged, no global restart or push. Leave installed candidate for the user's Chrome check; do not revive other-client work without instruction.

### 2026-10-24 — field continuity full native verdict

Reviewed2100 installed;frozenfull220=172P/9F/39B,manual0FAIL.18oldF->P,
2oldP->F,1oldP->B retained. Nine current functional failures require causal
Space lease/verifier diagnosis;do not weaken safety or reapply disproved
transient-gate hypotheses. Frozenr19 two-word rich diagnostic1PASS.
Receipts:chrome-941-review-20261024/field-continuity-{summary,two-word-client}.json.
Upper real omnibox remains separateFAIL;two common hooks still unapproved.
No overall acceptance,no source green claim(old15FAIL+TD121error retained).

### 2026-10-24 — do not repeat rejected key-time Space producer placement

Exact RED run-pgO3io fails old slot after production native install;GREEN
run-fvKmhu52native passes. Yet frozenfull8a66=169P/10F/41B vs2100=172/9/39,
pair6F->8F,ENRU3F->2F;reject per aggregate AND class contract. Restored
compiled2100/PID3349193 and only two own Rust files;all801match old tested
source. New source/test preserved in packet/rejected-keytime-source.
Do not reapply it or increase waits based solely on its unit GREEN.
Current full proof172/9/39;post-rollback two-word1PASS separate.
Upper own suffix exists but rect:null at both positions;two common release
hooks remain unapproved. No duplicated scope question,agents or Harness.

## 2026-10-29 KDE Firefox bounded pace experiment

Owner: kde-firefox-rapid-latency-map-2026-10-29.md. Full fast candidate5df1 source
d8bc2e42: source334+KDE28/GNOME28PASS, prefix n5 faster180->126ms median, but
retained22=19P2F1B after Tab; native gate rejects, full220 not launched. Row traces
rotated, no complete ownership cause claim. Restored4403 daemon419352, IME/IBus/
tray/userFirefox/config protected. Do not reapply closed fast pacing as if accepted.
Next ADR2026-10-29-kde-firefox-open-word-replay-pacing keeps exact original closed
pace, adds lazy open-word eligibility only. RED19/18,SHORT19/19; full source/native
verification pending. No authority/RPC/route change; GNOME runtime untouched.

### Raw separator correction for pacing eligibility

Second candidate3295/source7b43 rejected by22=18P3F1B. ASCII-only open-word check
was wrong: canonical raw replay lease acknowledges NBSP, so rich closed words
remained fast. Restored4403/482183. Source/raw-wordADR before edit; raw fixture
regression RED19/18(NBSP wrongly queries fast client), GREEN19/19 exact equality
of original token and leased suffix. No IME permission/route change. New full
source/native pending; both failed candidate receipts preserved.


### KDE Firefox queued managed append — 2026-10-29

Owner kde-firefox-queued-owned-append-map-2026-10-29.md; first actual native
failure two CommitText appends then earlier lagging caret SSI, before any DS.
OriginalRED15/16, pre-install external-contextRED17/18; finalshort18/18 and
fullIME1140/1140,graph/registryPASS,sourced8a90c49. Only observation.rs + KDE
Firefox pure preedit_echo predicate plus tests/generated metadata. Runtime not
yet changed. See owner for exact receipts and rejected provisional variant.

## 2026-12-14 — KDE native acquisition interleaved with a bridge read

Base fe5d4af2, Mini X11. In the p04 cold Konsole case, request 3 accepted
the field before bridge 5 took the only slot. Marker 7 got refused_busy and
the first word lost admission. This is the opposite ordering to the Oct 21
bridge wait. Reuse the same event and deadline for KDE native activation.
Never replace the slot, acquire a new request or change the output route.
The controlled order failed before the wait and passed afterwards including
revocation, expiry and cancellation. The two p05 cold starts passed 6/6 lines
and a separate rapid test passed five transitions. This does not quantify
the probability of collision. No physical replay change or desktop install.
Evidence in /home/ubu/.cache/lay/development/release-163-20261214/field-c1-164/REPORT.md.

### 2026-12-18 · TD-171 · GNOME preflight

Map @c97d3665 src/bin/lay_ibus_engine/window_interaction/authority.rs → gnome_empty_layout::Probe::capture → confirm
src/bin/lay_ibus_engine/gnome/empty_layout.rs → src/bin/lay_ibus_engine/kde/native_document/bus.rs → src/bin/lay_ibus_engine/gnome/empty_layout/accessibility.rs
DS01 empty GNOME field 0/24 → 24/24. Missing proof is not an empty field. Check focus loss and stale owner too. Evidence in td171-20261218/VERIFIED.sha256.

[Decision](../architecture/decisions/2026-12-18-gnome-empty-field-layout.json).
Clean checkout lay-session-recovery-172-20261215 at 4eb0937b. No product
source changed since 9ee01cd0. On Mini the installed 1.0.173 (daemon
8334ece7, engine 999fdbf6) and release fixtures (8b599ac1, 3a9ff5d2)
are distinct. Only the latter were run, with private HOME, session bus,
display, daemon input, actual clients and both stock Lay sources.
The current running installations and desktop settings stay untouched.
The worker copy passed active-word 14/14. See the private log directory
/home/ubu/.cache/lay/development/td171-20261218/logs/.
Base0 reproduced six DS01 failures. Base1 isolated both directions with
and without typing Z and erasing it, 24/24 failed at decoding. Browser
fields are reused after cleanup. Native editors are relaunched per trial.
The bridge can reject for unrelated freshness reasons, so retain every
negative outcome. The common path is daemon manual_trigger_runtime/ime.rs,
window_interaction/authority.rs, then layout_sync.rs. Only the middle
admission may grant a verified blank layout switch. No word acquisition,
selection replacement, changed adapter fences or delivery changes.

On the first candidate seven target tests passed (unitb.log). The
unoptimized IME b1a9de8c disappeared in the disposable session or left
the stock xkb engine active before the first gesture (group a). None of
those setup rows measures a failed or successful switch. Compare the same
source in the canonical optimized research-tools profile (group b), with
the initial four original controls as the first per-client cases. Collect
private engine stderr and a clean baseline for the debug startup before
attributing it to TD-171. The release JSON is an aggregate of private
desktop drivers. The offline lay-diagnose report rejected it as unsupported
(initial.log). Its RFB-only schema cannot label these Mutter input trials.
Use individual RESULT, T171, inputs and focus records here.

B (optimized 16919a88, same daemon and release actors extended in place).
GTK 4 4/4, Firefox 8/8, Qt 6 0/4 with native_ambiguous_application,
Chrome 4/8 including zero first Collection matches and three rich fields
with one surrounding character after Backspace. Keep one-character text
protected. Before changing the proof distinguish duplicate registration
of the very same object from distinct peers, inspect the cold Collection,
DOM and IBus value for a sole break in a private field. Group obs uses
the same input with an extra read-only observer. Exclude its timings.

Private matching observer obs (same B) confirmed two distinct bus peers
for one Qt PID in two processes, one childless root and one single-field
root. agent-desktop 1.4.1 confirmed the latter. The first Chrome
Collection query returned no matches, the subsequent V3 read passed.
After clearing rich the DOM held only BR, caret zero, and AT-SPI reported
one LF. Measure initial Collection readiness separately from the verified
entry attributes and possible real text. Debug baseline 3f8ab47a and
candidate b1a9de8c both exceeded the L2 startup warmup budget (5000 ms).
No budget adjustment in this fix.

Chrome cold, 19:22 Mini. The first two measurements found zero controls at
3.95 and 7.91 ms, exactly one at 15.27 ms. The active IBus connection sent
four single LF values and 16 empty ones. The one-character case had tag
div, xml-roles textbox, LF at offset zero, unchanged caret zero and no
selection in a DOM with only BR. No one-character grant from IBus alone.
Before integrating, capture whether a unique peer emits a wakeup while
the lazy tree becomes ready. No sleep/poll strategy for product code.

Activity C had GetAttributes and GetMatches 1.2 ms apart and no wakeup
from unregistered event monitoring. Test an AT-SPI subscription in this
private controller before the first gesture. Compare its initial outcome
and signal identities while preserving client launch and the timing of the
two Shift presses. Do not equate any accessibility event with authority.

Events C, three registered event classes only in the private bus.
GetMatches at +173.8 ms had no candidate. Same owner delivered its
initial tree notifications ~7 ms later including one TextCaretMoved.
Test the single caret event with a scoped listener at first use, no
permanent registration, count and bind sender/path. The signal never
counts as proof of the text, editability, focus or privacy.

Group caretc isolated the caret signal on the same unique sender about
8 ms after an empty lookup. Candidate C uses a short-lived connection,
one wakeup for an empty Collection and a fresh focus query within the
existing 80 ms limit. No repeated polling and no new listener on the
shared connection. Only a verified field can authorize the old V3 layout
operation. The original KDE idle predicate moved intact, with private
desktop checks retained in each adapter.

The optimized test IME f6416402 with the same daemon passed the original
four-direction scenarios on all six fields, 24/24 compared with 0/24
on base1. Logs refresh-d171c{g,q,f,c}-tray.log retain 24 confirmations
and independent decoded Z results. Test keys originate in the isolated
driver. These checks do not qualify a user's installed binaries. The
five-second dev startup failure is tracked separately as TD-203.

New transition, C. GNOME mixed controls passed 29/30, with 9/10 in
Chrome. In ctrl2c the trace crossed the 500 KiB log compaction boundary.
Preserve the previous tail as a marker for the next private capture.
The shorter movec and the complete ctrl3c both failed after accepting with
Tab and flipping the previous word in textarea, then tabbing to empty rich.
The daemon observed the gesture on the new focus, zero tail and preedit.
V3 had a live bridge but no blank read, then refused context_authority.
No surrounding callback arrived on the new focus before the gesture.
The previous field had many actual callbacks. state.rs clears the snapshot
on a focus reset. The engine-lifetime callback flag can remain set.
Prove this distinction with a real observation and focus reset, then
allow a supported client without a current snapshot to request the same
independent check. Keep the missing state distinct from confirmed blank
and reject unsupported contradictory combinations. No change to reset,
callback handling, shared gesture ownership, desktop or terminal behavior.
Defer the broader source gate on C until the extra case passes.

The old guard failed the new focus-reset assertion in unitred.log
(7 passed, 1 failed). The same first transition also failed on
search → text in Chrome. In moref and morec, 63/72 passed, 1 failed,
8 stopped in setup because email lacks DOM selectionStart. Read the
caret from the existing PID-bound native observer for those fields.
D preserves the four distinct local views across the lock release.
Supported with no snapshot after an earlier callback permits only an
independent read. The new user-visible gate is still the same field,
the same gesture and a current independently verified blank control.

D, optimized d45a5988. The same eight focused tests now pass. movedc
(two cases) and ctldc (ten cases) passed, including both transitions from
the previous textarea with an accepted and inverted completion. In the
latter, a private trace records the empty-field confirmation before the
first new decoder result. The later observation of nine characters never
authorizes a word action on the new focus. The existing email observer
from the release actor verifies the field by application PID, native focus,
DOM/native equality, selection and AT-SPI caret. In separate email groups
maildf and maildc both directions with and without erase passed, 8/8.
The earlier missing DOM caret remains a blocked setup on C. Plasma controls
with C passed 31/32. The only failure is the existing TD-172 active
rapid-eight mismatch in Chrome. All eight intermediate words matched and
the next letter probe passed, but the IBus mode did not. See also the
release-173-20261217-final/native-release.json zc173 entry.

D, target verification. /home/ubu/.cache/lay/development/td171-20261218/
contains gnome-d-final.json with the log digests, steps and decoder checks,
dcontrols.json for neighboring cases and proof/d/built.sha256 for artifacts.
The private GNOME Wayland worker ran the unmodified daemon with engine
d45a5988598df907ab4bcb8e5d1cbac060eb639f19744eb26c79f668154608fb.
All 96 trials confirmed one independent empty control before V3, switched
source, global engine and InputMode, then produced the expected Z probe.
A browser contributes 40 trials on ten different fields, plus four for
the text → search → text return. Both browser totals were 44/44.
GTK 4 and Qt 6 contributed four trials each. These include two initial
directions with and without a single-letter insertion and deletion.
The initial browser control can be a previously cleared field.

The six original controls, five cases each, passed 30/30 on D. All six
ownership checks from agent-desktop list-windows supplemented direct
focus and client observations. Held Shift typed AB. A real space at
position zero stayed intact and kept its layout. Release to first matching
observed text, ordered median/p95/max in ms, includes driver overhead.
Active word: 18/18 samples 36.05/38.35/38.88. Tab: 12/12 samples
12.79/13.89/14.04. After Tab: 18/18 samples 98.54/113.49/113.49.
DS01 uses a fixed wait, so its elapsed time is not a switch latency.

The first focused run before editing and the post-change run passed 14
active-word cases each. Seven tests for single physical gesture ownership
passed. Manifest discovery retained all old rows and added three. The
architecture refresh and lint contract passed. No local desktop,
installation, input delivery, trigger, learning or publication change.

TD-204, adjacent source tooling. scripts/dev-check.py check executed
3,720 tests in 36 targets, including the three new regressions. All
14 errors belonged to the seven kde_focus::tests::actual_ipc_* KWin
D-Bus tests in both binaries. The first could not create the private
KWin peer at focus_observer/tests.rs:370. D-Bus reported AppArmor
read-only. See /home/ubu/.cache/lay/development/run-n09b93iw/run.log
and the earlier unchanged-source observation under XRDP-01. Use the
existing private-release-check.sh mount namespace and session-local.conf
on Mini for the affected development gate. Do not edit the KWin tests,
allowlist their failures, change the host bus or disable host protections.

Independent review of D, 8/10. A positively contradicted native focus
could be reduced to the same false result as an ordinary nonempty field,
allowing V3 to continue toward a word read before IBus caught up. Also
the final field check preceded a second root lookup. Close both holes
inside the declared GNOME blank probe and the existing V3 branch.
Abort this gesture on explicit native invalidation even with a still-live
bridge. Keep the ordinary unavailable/nonblank case on its original route.
Move the metadata check after the repeated root lookup. Assert the native
loss and privacy outcomes in the existing tests. No new selector, delivery,
permission or KDE logic. Review of code, not an observed text mutation.

E follows the review. The previous window and registration are checked
again. Focused, editable, nonprivate state and blank metadata are read on
the selected native object after registry I/O. Invalidated returns
NotHandled before normal V3 word admission. The tests now also remove
the FOCUSED bit from the original field and change its role to private.
The final read-only review scored 9/10. The early return was inspected
in source. Unit tests alone cannot prove timing of IBus notifications.

On Mini, the same private D-Bus fixture as the previous release ran
scripts/check-lay-changed.sh with 3,720 freshly executed, zero reused,
zero semantic and infrastructure failures. It does not resolve TD-204
for the default dev-check invocation. No recent_actions.jsonl was
present. Transition replay did not run. Architecture, lints, eight
target tests, 14 active-word tests and seven physical owner tests
passed. Proof files are changed.log, graphe.log, linte.log, unite.log,
activee.log and ownere.log under the same proof directory. Only the IME
in artifact set e changed from the release fixture binaries.

Supplemental observer correction. mxnf and mxnc on D each marked the
20 ordinary active-word rows and one rapid-eight active control failed,
while the same rows after Space passed. They required an engine swap
before the first letter, so those active diagnostics stopped short of
the decoder or used an inappropriate mode comparison. Per layout_sync.rs
sync_layout_for_owned_preedit, GNOME keeps the selected engine while
a word is composing. Only the native InputMode changes. Keep raw runs.
For active preedit prove ownership from the actual preedit sequence,
both source and engine unchanged, the exact new mode and physical Z
then Backspace. For the empty and committed cases keep the full source,
engine, InputMode and decoder check. No change to product layout logic.

E, 7a6345fb54d862fe561be94b295a5f3758610e271824229afcf77d4586f44cfb,
includes both review fixes. gnome-e-final.json contains 96/96, including
four cases per field in ten fields per browser, four return cases per
browser and eight standalone widget cases. Each row recorded one blank
confirmation, the correct mode triple and decoded Z. econtrols.json
contains 30/30 on the original six fields. Same observer endpoints on
this build, active word 18/18 samples 36.14/37.74/37.74 ms, Tab 12/12
12.71/14.13/14.13 ms, after Tab 18/18 102.36/125.05/125.05 ms.
The worker compared copied binary hashes to the old release fixture and
asserted the launched process paths. The artifact manifest changed only
for lay-ibus-engine. Neither the system indicator nor a physical keyboard
was examined. There was no live installation.


Final GNOME controls on E. The private directory above contains
native-e-final.json and standard-summary.json. In each browser and each
of normal, private and fullscreen windows, test ten fields both before
Space and after a single literal Space. One row checks both directions
with physical keycode Z and Backspace, another five rapid complete
gestures with all intermediate targets and a final decoder probe.

| GNOME Wayland | Both directions | Five gestures | Extra eight-gesture controls |
|---|---:|---:|---:|
| Firefox | 60/60 | 60/60 | 2/2 |
| Chrome | 60/60 | 60/60 | 2/2 |

The separate eight-gesture controls cover ordinary input during typing
and textarea after Space. On this worker, release to observed text for
round trips was 85.66/104.25/148.61 ms median/p95/max (240 samples).
Five-gesture batches measured 75.87/88.70/99.54 ms (600 samples) and
eight-gesture controls 42.45/88.57/90.80 ms (32 samples). Rapid samples
use browser event timestamps mapped to the driver clock. Round trips
use the first matching field observation. None measures empty DS01.

Preserve observer failures alongside the final counts. The first Chrome
private launch (expc) failed to identify the switch in its rewritten
process title. expc2c matched the active PID and exact argument and
captured chrome-private.png with the Incognito badge. In 20 before-Space
rows the decoder worked but the test wrongly expected a composing word.
Private Chrome in this fixture set text_assistance=false. The word
was already committed. excdiagc recorded the delegation. On expc3c
require a confirmed committed-tail delegation per gesture, no visible
preedit or empty action, suppressed assistance, matching source, engine,
mode, text, caret and decoded Z. Fourteen rows passed. Six round trips
included stale activation records from traversing other fields. Separate
the one-second log flush in src/debug_log.rs from the gesture using
1.16 seconds before and after the trial. All six passed on expc4c with
unchanged assertions and key cadence. Confirm-summary retains superseded
rows, exact replacement identities and hashes. The 20 after-Space rows
come from expc2c. No runtime change followed E.

Additional focus-loss test, transfer-e.json. Initial Tab transfer was
too late to prove the race. Pointer placement in racex and racey was
unconfirmed. In racez both clicks reached the second field but the
trace was read before it flushed. In raceflushf and raceflushc the
private driver calibrated the pointer inside the second field while
the first still had focus. On the AT-SPI GetMatches call, hold only
the isolated test IME by verified pidfd for one scheduling interval
(35.81 and 35.10 ms), click the second field and resume. Inspect the
trace after the flush. Both browsers returned native_field_state.
Both fields stayed empty. The second had focus and caret zero. Source,
engine and mode stayed English. No old-scope request for surrounding
text before focus loss and no commit or deletion appeared on the wire.
New focus may request a fresh snapshot. This is a controlled interleaving,
not a natural-frequency estimate. No user service was paused.

On the same E artifact set, plasma-e.json records 4/4 DS01 in private
Plasma X11 with XRDP input. All controls together were 31/32 including
DS01. Firefox 9/9, Chrome 8/9, KWrite 7/7 and Kate 7/7. The known
TD-172 Chrome mismatch during eight gestures on an active word remains.
The text sequence and next letter were correct but the engine name
disagreed. Keep this failure separate and open. No KDE acceptance claim.

Eight focused Rust tests on E took 0.21 seconds of test execution.
The combined correctness and package stage took 495.584 seconds, with
no reuse. See proof/unite.log and proof/changed.log. VERIFIED.sha256
binds the private evidence. The generated engine and source hashes
describe the tested files. The handoff and results were updated later.

### 2026-12-18 · TD-172 · Plasma DS08

Map @bc9233e9 tests/manual/browser_ime_kde_layout.py → _gesture_routes → verify_kde_layouts → scripts/tests/test_browser_ime_kde_layout.py
Reject engine-name-only checks. Composition retains the engine. A committed word requires the target engine. Require group and both mode witnesses.
Plasma DS08, DS15, DS16. 16/16 focused rows, 108 gestures. Test change only. See td172-20261218/summary.json.

[Observation decision](../architecture/decisions/2026-12-18-kde-double-shift-observer.json)
on clean c97d3665 in lay-session-recovery-172-20261215. This task changes
only test tooling and its records. No runtime, delivery, ownership, focus,
GNOME, package, service or installation change. The existing
[KDE decision](../architecture/decisions/2026-10-19-kde-owned-preedit-layout-group.json)
and td159_kde_owned_preedit_updates_group_without_switching_engine
explicitly require the current engine to retain open preedit.

Saved evidence root /home/ubu/.cache/lay/development/. Release
release-173-20261217-final/clients/logs/refresh-{zc173,mv173c,mv173f}-tray.log
contains the three original failing DS08 trials. All eight V3 plans in
each identify ime_active_composition. The rapid trial's text, next
letter and group match. mode-proof.json has both Engine and Panel
InputMode updates for mv173c and mv173f. Do not extend these to zc173.
The later td171-20261218/logs/refresh-d171plaec-tray.log only includes
seven such plans before trace collection. The old offline RFB report
command rejected both mv173c-proof.json and plasma-e.json as unsupported
formats. See td172-20261218/*.analysis. Keep the XRDP evidence separate.

The first inconsistency is the private rel173mode.py:656 engine assertion.
The driver assumes an already committed token on every transition.
In preedit.rs the IME publishes the new word and InputMode, then
layout_sync.rs completes only the KDE group. The chosen IBus engine
must stay live. The opposite error would be equally serious after a
committed edit. An active word label alone does not establish ownership.
Before-Space Firefox had both behaviours in the old receipts. Require a
route witness independent of the name and record the full trace between
setup and cleanup, including successes, with a flush outside the gestures.
Do not weaken the clock, text, focus, decoder or mode checks.

On Mini the installed daemon 8334ece7 and engine 999fdbf6 remain untouched.
Reuse the unmodified c97d3665 candidate binaries from td171-20261218/proof/e,
daemon 8b599ac1 and IME 7a6345fb. The private Plasma X11 fixture uses
recovery165-sandbox.sh afcbffde, isolated home, PID, display, input,
network and bus, XRDP keyboard and both Lay sources. Start from the
release rel173mode.py 924e9923 and plae launchers 0c740bf5 and cf7bdbae.
Retain input hashes, PID/start ticks, raw failures, checks and timings in
td172-20261218. Active-word passed 14/14 in the isolated worker.

Scope and rollback cover the nine authored paths in the decision. Remove the test
observer and its use together if an unsupported path passes. This adds
no new runtime state, cache, learning, IPC or per-keystroke cost. Test
both composition and committed transitions, explicit ownership loss,
stale mode, reordered groups and a missing witness. Reproduce in text,
compare textarea after one Space, separately verify physical Z after
each pair and the two live-hint positions. No input edit, so no unrelated
desktop, terminal or full release matrix.

diagnostic diagc and diagf on c97d3665, same actors and preconditions
with trace retention extended to successful rows. Each reports 4/5.
Both failing rapid rows contain eight complete ime_active_composition
plans, eight visible preedit updates and eight successful V3 replies.
The selected engine remains lay-ime-ru. Chrome after Space shows
ime_committed_tail. Firefox also takes observed_suffix_ime_committed_tail
before Space in some runs. In that case V3 status 3 delegates the exact
tail and its boolean is a placeholder, not the target language.
The finished rows for Firefox's letter probes and the Space burst
lack two earlier route events after the 500 KiB log trim. Preserve these
as incomplete route evidence. For the next run merge trace segments at
unique existing anchors, reject gaps, and verify modes on both bus
endpoints for each step. No additional key, delay inside bursts or log
policy change. The earlier Chrome and Firefox frames also show the
separate TD-160 presentation issue.

Verification with the observer on the two original clients (verifyf and
verifyc) passed six functional rows each. The physical Z probe series
for Firefox used a committed word where the first, uninterrupted series
used preedit. To distinguish these, start a separate trial with letter
probes in a newly opened field, then try the rapid burst in the reused
field. Preserve timing of all gestures. No product input code changed.

Read-only review 9/10. The private actor still compared two intermediate
groups to absolute indexes. Use the actual observed layout map before
calling the helper too. The tested mapping was us,ru. Cover ru,us in
source tests. Add a check for the other exact-tail delegation documented
in shift.rs, which must also change the selected engine. Never guess a
route for an unsupported or partial receipt. Use only the corresponding
explicit key stage paired with V3, per src/manual_toggle.rs. No change
to the existing runtime or the expectations on any previous receipt.

Before the mandatory graph refresh, include only its standard generated
outputs in addition to the nine declared paths. The change to the graph
is diagnostic metadata only. The updated decision lists these files.

Result. The private directory /home/ubu/.cache/lay/development/td172-20261218/
contains summary.json, the original inputs and tray logs under logs/,
the observers and the verification code. Test sessions used xrdpKeyboard
in isolated Plasma X11 and pinned the c97d3665 binaries on both sides
of the trial. Window inventory from agent-desktop supplements the active
window PID, DOM and AT-SPI checks. No external input, release or desktop
installation. Preserve the 207/216 release record. The three historical
failures had a contradictory test condition. In particular zc173 still
lacks the independent mode recording available on the fresh runs.

| Fresh run | Firefox | Chrome | Keyboard actions |
|---|---:|---:|---|
| verifyf, verifyc | 6/6 | 6/6 | Active and Space, each with a rapid burst and a paired decoder series. First and second word with an unaccepted completion. |
| firstf, firstc | 2/2 | 2/2 | Decoder series first in a new field, then a burst after cleanup. |
| Total | 8/8 | 8/8 | 108 gesture outcomes and 62 Z probes with deletion |

Each six-row group contributes 38 gestures. Each two-row group adds 16.
Each physical-letter series uses eight gestures. It is separate from the
uninterrupted burst. In Firefox the first series had live composition,
the reused field took exact-tail delegation, and reversing the order
swapped which series used each route. Chrome kept open preedit for both
active series. All 54 composition gestures retained the expected engine.
The 38 exact-tail delegations and 16 local committed edits selected the
target engine. All groups, Engine and Panel InputMode updates and decoder
checks agreed. On both clients only the typed part of the word changed
during DS15 and DS16. The confirmed suggestion was not accepted.

The recorder joined bounded trace segments at unique twelve-line
overlaps outside the input loop. The original actor assertion still
failed for the two diagnostic preedit bursts. The fresh verifier
required complete traces, independently timed observations, the expected
engine for each actual route and both InputMode publishers. Replayed all
six-row logs on the final helper after extending exact-tail coverage.
See verify/actor.py, first/actor.py, replay-verify.log and summary.py.
The reusable actor for future checks is standard/actor.py in that same
private directory. The old release fixture is unchanged. The ru,us
order was tested in the observer only. No desktop keymap was changed.

Time from release to observed text, median/p95/max ms. The rapid runs
use clock-mapped browser events, the others use the first matching
field read. These are different observation methods.

| Trial | Samples | Median | p95 | Maximum |
|---|---:|---:|---:|---:|
| Eight rapid gestures | 48 | 26.48 | 85.73 | 89.97 |
| With decoder probe | 48 | 46.30 | 94.95 | 100.96 |
| Hint, first word | 6 | 65.19 | 94.33 | 94.33 |
| Hint, second word | 6 | 63.64 | 98.46 | 98.46 |

Presentation remains a separate failure under TD-160. In private
verifyc-text-DS15-pair.png and c-textarea-DS16-pair.png Chrome underlines
the typed prefix. In f-text-DS15-pair.png and verifyf-textarea-DS16-pair.png
Firefox renders a smaller completion. Chrome also renders it smaller.
No visual PASS. Recheck both positions and focus loss in that task.

Final worker checks in the private receipt directory. active-before.log
14/14, python-check.log 43/43 including seven new tests, graph.log
architecture PASS. The known TD-204 restriction required the existing
private bus fixture for scripts/check-lay-changed.sh. The correctness
and package stage selected 3720, executed 3720, reused zero, passed
in 546.529 seconds. No matching evidence for reuse. No recent_actions.jsonl
so no transition replay. See changed.log. Generated graph and metadata
hashes are in graph.sha. No new release or installation.

### 2026-12-19 · TD-205–211 · Maintenance measurements

Baseline bc9233e9. Tooling only. [Decision](../architecture/decisions/2026-12-19-maintenance-loop.json).
The private evidence directory is /home/ubu/.cache/lay/development/td205-211-20261219/.
No production input, updater, installation, service or release action.

| Task | Measurement on Mini |
|---|---|
| TD-205 | Git review of bc9233e9 kept all 15 paths. Detailed view 9 files, 507 lines. Generated summary 6 files, 15,916 lines. Additions plus deletions. |
| TD-206 | The historical mv173f and mv173c logs retained 2 PASS, 1 FAIL each. Engine-expectation hint only with eight paired receipts. Incomplete traces gave UNKNOWN. The isolated D-Bus failure identifies TD-204. |
| TD-207 | Lookups of TD-171 and TD-172 returned the register, source chain, references and Git changes. The test edits a shared dependency and a path past the abbreviated excerpt. |
| TD-208 | Snapshot comparison detects a second edit of the same dirty path, file mode drift, branch changes and later commits. The compact record was 1,077 bytes in the preflight checkout. |
| TD-209 | TD-171 and TD-172 lookups were 2,451 and 2,529 bytes respectively. The two journals together were 972,556 bytes. The index includes old entries. Bytes measure output volume only. |
| TD-210 | Different work and target paths yield different evidence keys. Both previous Mini records were present under separate path keys e965ce61 and 4bfcd834. On one isolated checkout, 3,720 fresh in 544.920 s, then 156 fresh plus 3,564 reused in 71.759 s. With a handoff note the same counts took 71.900 s. |
| TD-211 | Clean private clone, two independent sessions in each browser using the same profile bytes. See final.json for per-session hashes, all 28 release-to-next-start intervals and DOM timing. |

TD-210 controls on the worker used actual Cargo discovery and varied a
fingerprint in memory. These are selection results. They did not execute
the selected tests. tests/test_test_lanes.py and src/lib.rs each invalidated
all 11 unit targets. The shared KDE observer invalidated the daemon and IME,
1,729 fresh including integrations and 1,991 reusable. notes.log records
the actual repeat with a note. No cache transfer across workers or roots.

TD-211 used xrdpKeyboard in private Plasma X11. Each session checked text,
caret 6, focus, group, engine, both mode publishers and held keys. Each
completed two series of eight gestures, one with eight Z probes and one
uninterrupted with a final Z. Firefox 4/4 and Chrome 4/4, 64 gestures and
36 probes total. Actual series gaps 156.050–156.179 ms including the 36 ms
release gap. Release to browser DOM update (16 samples per client), median,
p95, maximum in ms were 79.65, 85.80, 85.80 in Firefox and 5.51, 5.93, 5.93
in Chrome. No video or end-to-end hardware timing claim. This focused run
covers active text only. It does not update the 207/216 release result.

### 2026-12-19 · TD-173 · DS04 preflight

Base fd4b53d4, unchanged product from c97d3665. On P58 the first observed
return succeeded, the second gesture had no effect in Firefox after an
equal-length transposition. Compare the field and the IBus postcondition
against the shorter word in the same kind of fresh profile. Do not retry
a write or authorize one based on expected text. Initial scope is the
private actor and its launch script. No product edits before reproduction.
Private receipts in ~/.cache/lay/development/td173-20261219/.

TD-173 reproduction, private XRDP Firefox on the current Mini binaries.
Both f002 and f102 returned the original seven-character field including
the space. The second RPC returned zero without a fresh surrounding-text
event after the first. f012 got the event and c002 also completed both.
See red/ and red.inspect. Reuse the exact KDE document reader only for
this staged, still current, unobserved, same-length spelling return. Keep
the original refusal for missing or changed text, owner, focus or layout.

Source control unit-red.log rejected the correct textarea after the
first undo. unit-1.log passed the same control and negative variants
using the current verifier. Verify the whole changed dependency set and
then independently replay the real clients. No result from stock
callbacks is replaced. No new mutation mechanism.

Candidate A. 3,721/3,721 source checks, changed.log, candidate fd6407c7.
Four private cases passed, a.json. Both failed Firefox pairs confirmed
via a fresh read. Firefox omission used the client event. Chrome retained
its own path. Review 6/10. Reject the missing object identity guarantee.
Preserve bus, peer, application and field identity in the same KDE receipt.
Retire a conflicting result even if the same text reappears. Require
the native scenario to retain each actual value and its evidence source.

Candidate B preflight. The review reproducer in unit-review-red.log
failed on revival after a mismatched field. The new isolated regression
in unit-review-final.log checks 21 variants, including an adjacent object
in the same process, peer or bus change, selection, stale caret, private
purpose, expiry and a late IBus callback. Only a scoped read can confirm
this inverse. Keep the pending mutation fenced on failure. Native proof
must include actual intermediate field states and where each came from.

### 2026-12-19 · TD-173 · Candidate B verified

Mini engine ca15e01991e76e2821c085d3b73c61f8920c7bbf06e1bc21c2957e5b465f621f.
Active word 14/14, changed 3,721 fresh. Review 9/10 after repair.
Private evidence ~/.cache/lay/development/td173-20261219/ includes
check-b.log, b.summary, b/built.sha256, final.json and controls.json.
Four targeted cases followed by the other twelve, no duplicate votes.
The Firefox equal-length repeats used AT-SPI twice, the omission
repeats used IBus. Both preserved the observed separator and Russian
decoder. Chrome's eight retained native observations. No unhandled RPC
or missing result in this 16-case sample. The four active-word control
series used no spelling read. TD-174 covers a different transition.

### 2026-12-19 · TD-174 · DS05 preflight

Clean base 91a46c67514332ddee4a4f9655e15d897a1c3698, private Plasma X11
XRDP Firefox. User requested the next integration repairs in TD order.
P58 s58a0 stopped at shift2 in textarea after an exact US return.
Test whether the spelling-only observation also covers a layout return
with no surrounding-text callback. Compare the same historic actor with
fragments disabled and enabled. Prior report on Mini tools-1219/td174/p58.json
preserves the unknown trace warning. Pin configuration, actor and binaries.
Mini tools-1219/td173/b, ca15e019, active-word 14/14. Installed engines
999fdbf6 on Mini and 15a48601 locally are outside the experiment.
Initial boundary is this log, register, handoff and owning runtime document,
private reproduction only. Preserve all runtime, activation, acceptance,
configuration and write paths. Revert experimental launch by discarding
its isolated session. Declare a separate exact source seam before a fix.

On ca15e019 WITNESS 2 in refresh-td174red-tray.log reproduces the P58
failure. Space, Reset, empty callback, new RU owner with unknown start,
exact result, successful first inverse, new US owner with unknown start,
no SetSurroundingText, second RPC refused. In the rich field no initial
Reset occurs and the owner stays KnownStart. With fragments on 6/6 in
refresh-td174-base-f-on-tray.log. Chrome off fails earlier (TD-214).
Lay-diagnose preserves the original verdict but reports UNKNOWN_TRACE_ROWS
for this earlier actor. The numbered WITNESS payloads and native/DOM state
were examined independently. ADR 2026-12-19-firefox-layout-return specifies
the KDE boundary before editing source. Reuse the exact transfer once
and reject stale or missing confirmation. No grant of KnownStart.

TD-174 red.log fails at lost repeat after authenticated handoff.
First compile found private access to owns_shared_context_state.
Shared preflight extension before editing tail_memory.rs: only make that
same predicate visible to sibling modules. No semantic change or alternate
test for shared ownership. Audit that diff independently.

TD-174 A at 91a46c67. active-word 14/14, architecture, a-changed.log
3721 fresh PASS. Debug a331a9aa never reached input in two private sessions,
L2 missed the 5 s startup window (TD-203, see refresh-td174-{a,a2}-f-off).
Source review 6/10. Before B declare the existing projection-only check
at window_interaction/observation.rs and the same age constant in tail_memory.
Keep the 700 ms bind window relative to this particular dispatch and the
original 30 s undo lifetime. Pin Firefox before dispatch, refuse another
accessible before text reads in kde/native_document/bus.rs and retain
the proven identity after native confirmation. Positive controls must
cover a pause and continued repeats. No edits to Shift, writers, verifiers,
canonical guards, GNOME, application launchers or installed processes.

A optimized 18a2df18 in refresh-td174-ao-f-off-tray.log passed 5/6.
Here the Reset and ineligible repeat occurred in iframe-rich, not textarea.
With a pause before each gesture, the browser's own text and AT-SPI agree
on one U+00A0 in all three rich clients and one U+0020 in textarea. All
four third gestures followed known-start daemon delegation (TD-215).
pause-red.log rejects after 1 second. pause-green.log proves the delayed
transfer and the third gesture through the reset-specific branch only.
Reuse acknowledge_owned_space_tail(actual, None) for a single verified
final NBSP. Never treat another whitespace, prefix or selection as equal.

B checked on Mini. b-active.log 14/14, b-canon.log, b-graph.log and
b-scope.log passed. b-changed.log check-alobokua passed 3721 fresh
with no reuse. Source review 9/10 after four findings on A. The native
engine from b-native.log is 4a6371521368587972c2607336b96eec6a1b12a9e2edeaf07f05e6b6836b8d44.
Six clean rows in td174-b-f-off included no reset-specific return. Keep
the separate predeclared four fields at 220, 90 and 320 ms plus a pause
before the second gesture in textarea and iframe, preserving every
result. Do not equate an ordinary known-start success with the reset branch.

TD-174 B accepted for the isolated Firefox two-gesture scope. Validated
12/12 additional pairs on four fields, 5 confirmed reset-specific reads,
2/2 former DS04 failures, ordinary Firefox controls 12/12. Chrome 2/6
unchanged (TD-214). TD-215, TD-203 and other desktops remain separate.
Receipts in /home/ubu/.cache/lay/development/td174-20261219/validated.json
and td174-b-c-off.verified.json. No installed change or general approval.

## 2026-12-19 · TD-175 · base 5e662211

TD-175. With a real XIM context the client reports a lower-left point 162,238 and a zero size. The single WezTerm pane reports cells of 10 by 22. The old view drops this point, so the existing tray has no rect for the available suffix. Independent missing XIM contexts remain separate.
User requested KDE integration TD-175. Preserve the point strictly for presentation in hint_view, only on the active KDE token. Reuse the existing KDE WezTerm identity, X11 focus and single pane CLI observation to supply the cell and project a one-cell prefix. Do not query pane contents, change client configuration, prefix delivery, eligibility, other desktops, ordinary rects, key handling, observation authority, edit plans, verifier or executor.
Check invalid grids, focus loss and stale tokens. Validate in private Plasma XRDP by screenshot after one and four letters in both word positions, Tab, double inverse, focus transfer and a neighboring terminal. Record missing contexts independently of visible output.
Preflight [2026-12-19-wezterm-xim-suffix.json](../architecture/decisions/2026-12-19-wezterm-xim-suffix.json). Evidence /home/ubu/.cache/lay/development/td175-20261219.

TD-175 follow-up on the same baseline. Inspection of e2-direct and e2-menu (bca9a9f2) shows the correct suffix in 14 of 14 frames, yet XIM omits FocusOut when an unrelated dialog opens. The frame remains visible over the old window. The timing parser failed after FINISHED, so timings come only from fast-compare, 7 final hints at 15.8 to 29.9 ms. Earlier geometry ignored the actual pane cursor and could draw after delayed movement. Independent review 7/10, two P2 findings. Keep a single cancellable display task with the existing hint frame, recheck actual window bounds and mux cursor, and withdraw on X11 focus or structure changes. This work runs off the input callback, expires with the same frame and can update only its display coordinates. Remove the subscription when XIM provides reliable focus retirement. Do not retain typed content in a task. No periodic polling, X11 input listening or text changes.

TD-175. F 0d18fc8a restored suffix geometry and focus withdrawal. Installed client 3/3 text, VIS01 failed on the inverse prefix. Newer client 1/3 text. First-letter delivery failed before the engine on one stock launch. See tech_debt/wezterm-native-preedit-followup-2026-10-26.md and /home/ubu/.cache/lay/development/td175-20261219/f1-verified.json. G addresses the second review (8/10) inside the original display scope. No change to authority or client configuration.

TD-175 G 31e66ae3. 14/14 active-word, two geometry cases, 3723/3723 fresh. On Mini Plasma XRDP the installed client passed the three text cases and showed 15/15 suffixes, median 22.326 ms for seven signal receipts. VIS01 still failed on eight inverse prefixes. A cold start missed the engine on F. Newer client 0/3 both before and after. No authority change, physical acceptance, installation or publication. See tech_debt/wezterm-native-preedit-followup-2026-10-26.md and /home/ubu/.cache/lay/development/td175-20261219/g1-verified.json.

## TD-176 GNOME Remote Desktop

December 19. Revision f7583868, IME 31e66ae3, daemon 8b599ac1,
Mini, private PID, mount and network namespaces, private D-Bus, GTK3,
GNOME Shell 50.1 Wayland, headless Remote Desktop and FreeRDP. Both
client and Shell agreed on focus. Service name matched the test server
PID. No installed session, clipboard, keymap or application changes.

- The original launcher started its own engine alongside activation
  from IBus. In ready-{ibus,wayland,ds} the processes differed and the
  session bus endpoint reported Focused=false. All three diagnostics
  were denied. Waiting for the IBus factory did not remove the race.
  This invalidates an inference about normal installs. See TD-218.
- With only IBus activation the focused PID and bridge PID matched.
  clean-{ibus,wayland} recorded two left Shift presses and releases
  in GTK3 after ghbdtn. The text stayed ghbdtn, US. Plain Space then
  produced привет with one trailing space and RU in both. The held
  letter was in preedit, so committed case is not certified.
  clean-ds delivered two literal spaces with automation off. 0/3
  manual commands. No physical keyboard test.
- Independent auto-{ibus,wayland,ds} controls reached ManualToggleV3
  in the same engine. Each returned 0x03, DelegateExactImeTail.
  The command alone does not perform the delegated mutation.
- Map: startup_runtime.rs → maintain_input_devices sees no evdev
  keyboard. ibus_interface.rs → observe_daemon_owned_legacy_shift
  sees the key with no command authority. manual_toggle.rs → as_v3,
  trigger_dispatch.rs → run_exact_ime_tail_replay requires an active
  grab. exact_ime_tail_replay.rs rejects missing isolation or uinput.
  Both are absent. An observation adapter alone cannot close this gap.
  C04/C05 and AGENTS protected Double Shift explicitly exclude local
  pair recognition, blind replay or sequential GTK deletion. A new
  authorization for a supported isolated GNOME delivery contract would
  be required before changing that constraint. No such bypass made.
- Evidence: /home/ubu/.cache/lay/development/td176-20261219/verified.json, matching input checksums
  and derived fixtures. Worker /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td176.
  The initial setpriv failure and GTK icon-loader abort were setup
  errors. A private mount namespace and undecorated test window kept
  the actual entry, route and native input intact.

## 2026-12-19 · TD-177 · base 7009c616

TD-177. Mini Plasma XRDP. In the 14 field baseline, Chrome input type search has six TAB02 failures on the first manual command, six TAB01 successes and both adjacent text controls pass. Before the second word the authenticated field and local boundary agree at 7. After Tab the page and caret are at 16 but the complete accessible field advertises only 11 and has no separate child. closed_manual correctly refuses native_document_shape. A previous isolated Chrome fixture established that literal commits avoid this mismatch.
User-authorized TD-177 field integration, Chrome HTML input type search in Plasma X11 XRDP only. Before choosing legacy preedit for the next word, require a current admission, canonical Chrome, a verified search accessible and an exact nonempty preceding word and single space at field end. Use the already existing managed literal entry when eligible. Keep the existing observation limit. Never install a document from this probe or give it mutation authority. Skip the branch for pending or unavailable evidence. The one shared seam is the decision before the first letter in managed.rs. Preserve first word, other fields, GNOME, terminal input, Tab, Space and Double Shift implementations, correction, layout, output, edit verification and identity. Remove the special qualification if Chrome makes composition and document views agree.
Unit proof for matching and mismatched field, focus, selection, text and role. Observe the actual hint, Tab result, complete native value, two gesture directions and decoder for text and search. Confirm first word, Space and editable-field neighbors. Keep initial failures and timing. Run active-word, source checks, graph, scope, independent review and native controls before acceptance.
Preflight [2026-12-19-chrome-search-owned-prefix.json](../architecture/decisions/2026-12-19-chrome-search-owned-prefix.json). Evidence /home/ubu/.cache/lay/development/td177-20261219.

## TD-219 Firefox rich TAB02

Mini Plasma XRDP on 31e66ae3, tools-1219/seq/base-verified.json
td179-firefox-base row 4. In the editable rich block the first manual
reply was 3, the second refused context_authority. The original NBSP
still followed the converted second word. The matching iframe and
the first-word control passed. All eight on 1411325a passed once
(fixed-verified.json). This is intermittent. A Chrome configuration
change does not explain an independent Firefox outcome. Check source
observation, binding and the first authority transition against the
matched trace before making any change. Never normalize the stored range.

## TD-177 decision

Declined A, kept 7009c616 and its generated graph. No install or
authority change. Trial evidence in ~/.cache/lay/development/td177-20261219
and tools-1219/seq on Mini. Affected checks passed 3723/3723 and
active word 14/14. A 1411325a search literal start on a proven second
word passed 14/14 vs 8/14 on 31e66ae3 (fixed vs base verified JSON).
Independent review 5/10 identified loss of Space authority, the final
attribute read after field verification, and coverage gaps. Verified
the first concern without granting a new edit permission.

In neighbors-verified.json, compare-verified.json the six wide
controls in each version score 3/6. Crucially, the failures moved.
On the original, Space produced «дом привет » and «test привет » in
search. The following manual gestures failed. A could no longer
produce either initial correction. Both stayed available in plain
text. DS16 passed in both fields. Chrome caps 9 gives no verified
delete for early commitment. See managed.rs, committed_tail.rs,
window_interaction/authority.rs and kde/native_document.rs. Track
the original manual failures separately as TD-220/221.

Additional controls on the original: td177-bounds-neighbors kept
11/16 despite character and range extents, attribute runs and
bounded ranges. The isolated IBus sequence fixture td177-method-neighbors
does not qualify Lay. Cursor 0, hidden show signal, visible empty,
two commits, explicit preedit before commit and underline all failed
to recover the document. An invisible preedit hid typed characters
and is inadmissible. Preserve normal preedit. A new attempt needs
a fresh, exact document observation after an accepted Tab. Do not
derive unseen characters from the cursor. Archive a/declined.patch,
source.sha256 and built.sha256. No rejected code is present in HEAD.

## TD-178 and TD-179

Plasma X11 XRDP. Same data directory as TD-177. Compare base-verified
and pilot-verified JSON to fixed-verified JSON using the engine and
log hashes and the exact per-step text, caret and decoder checks.
On 31e66ae3 both DS03/EDIT01 vocabularies passed in all three web
fields, and the same six on A. The Chrome omnibox and URL input
are outside this test. Count no product fix for TD-178.

The synthetic rich and iframe-rich fields passed all DS15 and DS16
gestures in Chrome and Firefox, both words. Chrome also passed all
four Tab cases. Firefox failed second-word rich Tab at the second
gesture, see TD-219. A passed all sixteen. No evidence of a change
to Firefox, no credentials used, no personal drafts opened and no
acceptance for either actual WhatsApp client.

## 2026-12-19 · TD-181 · base d439d603

TD-181. Plasma X11 XRDP. An inherited IBUS_ENABLE_SYNC_MODE=0 reproduces the lost Backspace after accepted completion in GTK 4. Lay returns the unmodified key. GtkEntry sees the press and release but has no corresponding change. Removing only the override in the new process works. Zenity and GNOME Text Editor independently exhibit the same refusal.
Provide an explicitly invoked GTK 4 compatibility launcher on Plasma X11 XRDP with GTK IBus, like the existing isolated Ptyxis entry. Remove only the forced zero for the requested executable. Preserve the environment of the desktop and parent, input handlers, installer, verifier, GNOME session and application settings. Document inheritance and separate the empty-field decoder check from subsequent Space.
Test environment, argv, exit status, rejected launch contexts and paths. Compare native GtkEntry, Zenity and GNOME Text Editor with the same inherited environment and the adapter. Keep physical checks on the Mini private session. Track post-Tab manual refusal separately and never turn a missing setup into a pass.
Preflight [2026-12-19-gtk4-entry-xrdp-process.json](../architecture/decisions/2026-12-19-gtk4-entry-xrdp-process.json). Evidence /home/ubu/.cache/lay/development/td181-20261219.

## TD-180 and TD-182 recipient qualification

31e66ae3 on private Plasma X11 XRDP. Receipts under
~/.cache/lay/development/td181-20261219 and tools-1219/seq on Mini.
Base matrix in td177-20261219/base-verified.json, diagnostics in
{transport,focus,cursor,key}-verified.json. The two Python widgets
passed empty switching and accepted Tab. All four manual first steps
failed. In td180-gd-fixed and td180-qd-fixed the daemon emitted
kde_xrdp_unverified_window before any erase, with no pending events.
Target::acquire in lay_daemon/kde/xrdp_browser.rs admits the two
verified Qt editors, not arbitrary scripts.

The original controlled delivery protocol froze the core keyboard with
two digits queued. The plain GTK 4 control ignored the client frame
on its focused child and on its owner. The document stayed at 1, then
123 and 1235. GNOME Text Editor showed the same result at the top
window, in addition to xm24x at the child. In Qt 6 the document changed
to “hi ”, then “hi 23” and “hi 235”. Three initial fixture startup
errors referred to an uninitialized snapshots dictionary. Fixed the
fixture and used the new labels gwr, gownr and qwr only.

KWrite and Kate with the existing allowlist each passed 6/6 in
td180-realk-cursor and td180-reala-cursor, including both post-Tab
gestures at both positions, the decoder, Backspace, Shift and Space.
Do not add an interpreter identity to the permitted recipients or
accept a GTK frame that was never received. No change to native_input,
the master, verifier, signal handling or application attributes.
GTK and unspecialized Qt replay remain pending verified destinations.

The DS01 observer in real27x used Z and then Space. The td182-stamp-focus
rows both observed RU → US at 250 ms, the decoder saw z (keyval 122)
and Space emitted active_composition_applied, converting it back to я.
A Right arrow still navigates inside preedit, so observing the document
after Right is inconclusive. Instead record the field, layout, Z and
screen before a bare Ctrl commits existing preedit. Both switches and
removal then pass with client default and explicit sync in
td182-normalctrl-key and td182-syncctrl-key. This correction to the
diagnostic leaves the original failure after Tab untouched. The stock
session's inherited value 0 causes a separate Backspace failure on the
very first probe in td182-inherited-inherited. The other five rows there
are setup blocks. Never combine these different environments.

## TD-181 process control

Baseline d439d603 kept the 31e66ae3 IME from TD-175. Confirmed the
same setting in the actual Mini startwm and the isolated XRDP profile.
Both export IBUS_ENABLE_SYNC_MODE=0. On GtkEntry the window received
Backspace 65288 press and release. The IME returned false, updated its
tail from 10 to 9, and GTK never emitted the text change. Waiting
another 400 ms did not help. No key synthesis or extra deletion.
Raw, sync and process measurements are in {key,timing,env,entry,
inherited,focus,adapter}-verified.json under the TD-181 directory.
Original event rows in refresh-td181-{rawkeys,synckeys}-key-tray.log
on Mini. The earlier gtk4 run confirms only 0/5 on the forced async
process. Unsetting only the variable passed 2/2, changing PYTHONPATH
alone passed 0/2. With the override Zenity also lost the first
Backspace and blocked its next reset. Earlier successful tests had
silently selected a different environment.

On the new explicit launcher checked the executable and /proc environment
for actual children and the unchanged parent. GtkEntry passed all five
TAB03 attempts plus DS01. Zenity passed 3/3 TAB03, held Shift and
Space, refused empty switching in both earlier controls and this run
(TD-222). GNOME Text Editor --standalone passed both DS01 directions,
TAB03, held Shift and Space. Its two post-Tab manual commands still
lack an accepted recipient. No claim for an existing window or menu.
The three verdicts are 6/6, 5/6 and 4/6 across the selected scenarios.
A previous standalone test without the launcher using explicit sync
also passed five TAB03 cases. Artifacts under tools-1219/seq and
~/.cache/lay/development/td181-20261219. No binaries replaced.


Independent review scored the adapter 9/10. Kept SPC01 and TAB03 as
separate assertions, specified process reuse and added a negative
control with an executable relative path. The five adapter tests
passed, including the two adjacent Ptyxis checks. Active-word 14/14
and changed suite 3,723/3,723 passed. Rechecked the affected Python
tests, architecture graph, field scope and canon after review.
Final receipts are gtk-{adapter,graph,scope,canon}-final.log in the
TD-181 evidence directory. No change to a running service.


## TD-183, TD-186 and TD-223 · isolated productive package comparison

Source 7153be7c. Mini's productive file has the v90 filename but the
v64 digest 9fd8c950398f. With a warmed V9 (bf5a1619a890), the current
test executable 590905ce5123 ran the unchanged 18 cases. Installed
pair 11/18. The earlier lexical file alone also gave 11/18. A private
copy using the V9-bound V90 pair 40fb6a9f0d92 and de7972c80448 gave
16/18 plus 6/6 modal controls with either lexical file. Forcing the
historical explicit locations preserved each result. A missing or
unready socket is not evidence for this comparison.
Native hypothesis after the prior, admitted, model and fresh reports
in tools-1219/seq. If this binding explains the initial substitution
or the boundary failure, a coherent copy should recover it while
holding the same V9, selection, ON configuration and input driver.
Use only checked immutable reference files without a learned history.
Separate the no-refusal pair from a second typing after manual undo.
Keep the unchanged composition, Tab, release, ownership and delivery.
No working settings, models, services or installed executables changed.


## TD-185 · separate the Ptyxis process from the shell

The normal and standalone launch both retained IBUS_ENABLE_SYNC_MODE=0
in the editor and dropped the first Return after DS01 and TAB01.
The compatibility adapter passed both. Attempts defaults/defaultt
removed the variable from the shell as well. Its existing startup
assertion intentionally exited before the first prompt. Neither has a
product verdict. In tools-1219/seq compare the same non-standalone
command and unchanged shell variable 0 with only the parent's mode
absent or explicit 1. Check /proc/<active pid>/environ and the original
Bash assertion. Private X11 on Mini, 31e66ae3, same xrdp profile.
Require the very first primary Return. Recover the exact effective
environment before proposing a change to an existing menu.


## TD-186 through TD-192 · first transition checks on the reviewed models

Mini Plasma XRDP, 31e66ae3, same private Firefox and Chrome launchers,
coherent-verified.json. Changing the model binding recovered five
offline rows but no initial substitution or two-word result in these
controls. Firefox first refusal for SPC03 was context_authority with
the word start unknown after clearing a populated field. Chrome kept
the input, verifier stage. Separate a first undo on an initially
empty field from a later undo, and pause after the separator to check
whether the second word was started before evidence could arrive. A
failed first correction means undo is untested. Keep the driver, server,
engine and all nine static model hashes pinned for this comparison.
TD-187–192 and TD-162 compare the isolated precomputed frame to the
actual field at Space. In particular test the physical keys for the dot
and the leading punctuation, and the difference between an apply verdict
and a retained alternative. Negative controls include URLs, punctuation
and correct word forms. Diagnostics only. No configuration edits.


## TD-183 and TD-184 · first correction and gesture evidence

19 December, base 7153be7c, IME 31e66ae3 on private Plasma X11 XRDP.
Receipts ~/.cache/lay/development/td183-20261219. The named prior,
admitted, model, coherent, fresh and parent JSON summaries retain the
raw log locations, hashes, analyzer warnings and individual steps.
Terminal reports can warn about a missing browser end. Independently
counted the FINISHED records, role, actual lines and gestures. No
interpretation of an unknown trace as positive evidence.

TD-183. All seven retained the substitution превет on Space. Even with
the complete private set, spellingbind.trace shows привет in the typed
L2 lattice as SuggestOnly, productive_v90_lattice_requires_common_l3.
With the prefix привет the same observed substitution did receive a
decision. The first loss in the context-free example is admission to
automatic correction, not an expired Space wait or a missing candidate.
Neither the Ready service alone nor enabling the feature restored it.

The other probe првиет corrected in all seven initial trials. The old
terminal sequence first reverted by hand, then typed again in the same
profile. The subsequent first correction no longer applied, so the
reported shift2 failure cannot establish a second-gesture defect.
In independent profiles saw привет → првиет → привет and a Russian
decoder in Firefox, Chrome, Kitty, Konsole, GNOME Terminal and the
Ptyxis adapter. Checked the 12 terminal frames independently beside
the end text. WezTerm produced Latin keys before the first gesture,
see TD-175. Keep all original scores. Never substitute this result for
the failed first correction. Maintain same-line before/between/after
evidence and separate a new spelling after a rejection from two gestures.

TD-184. The three Qt 6 widgets under the script host retained every
letter in the nine pre-Space trials (1, 2 and 5 gestures). After Space
all nine refused at the first gesture as in TD-180. KWrite committed
text survived all three series, including intermediate results. No
WeChat session was touched and no claim covers that client.

TD-185. Confirmed the Bash environment through its startup assertion
and the actual Ptyxis environment in /proc. Both untouched GTK defaults
and explicit 1 gave an immediate primary Return on DS01 and TAB01
(4/4). Standalone with 0 still failed both. The isolation helper from
the repository passed both. No global session edits or menu acceptance.


## TD-187–192 · field and offline comparison, source 7153be7c

surface-verified.json, td187-{chrome,firefox}-surface.fields and the
private *bind.trace files in ~/.cache/lay/development/td183-20261219.
Mini XRDP. Firefox 16/22, Chrome 14/22, no blocked or skipped rows.
The 44 rows are specific probes and are not the full browser matrix.
Both retained настроки and услть despite context. Offline the targets
are present. The former has l2_field_tie_requires_context, the latter
productive_v90_lattice_requires_common_l3. Both retain correct words
in all four positions and match all three aspect expectations.
The new controls тыего and своего passed. This does not requalify the
full historical negative set. Both refused drk.xb with or without the
Cyrillic and Latin prefix. No candidate and the domain-shape guard in
word_recognizer/technical.rs matches. Firefox handles the leading
apostrophe and internal semicolon, Chrome neither. Neither converted
the semicolon-leading example. Both retained the English controls.

## 2026-12-19 · TD-186 · base 64de13a6

Authorized field integration for TD-186 on Plasma X11 XRDP Firefox. An applied two-word correction produces a confirmed exact result after Reset, but the post-Reset token remains UnknownStart and the first manual command is denied. Chrome's earlier rejection is outside this change.
Use one optional receipt on the existing sealed pair undo, authenticated before dispatch settles. Match a single reset under the same activation, then require the exact result, current token, tail, caret, revision, owner and existing focused Firefox check. A receipt can only reach the previously recorded inverse via the existing verifier and executor. It never grants a word start, arms a new edit or changes selection, Space, Backspace, focus, layout, terminals, GNOME, model scoring or physical delivery. No new timer or text cache. Remove the receipt and its dispatch checks together if an old inverse or wrong target can pass.
Test the stored pair and negative controls under actual reset admission. Private Mini Firefox SPC03 first and later positions and controls for DS04, DS05, Tab and held Shift. Verify isolation of Chrome and compare the ordinary active-word lane. Keep failed observations. Do not count untested repeats, managed extensions or live sessions as accepted.
Preflight [2026-12-19-firefox-recorded-pair-reset.json](../architecture/decisions/2026-12-19-firefox-recorded-pair-reset.json). Evidence /home/ubu/.cache/lay/development/td186-20261219.


Mini surface controls confirmed that waiting 520 ms after the
separator did not recover either first-stage failure. In an empty
Firefox field, a managed pair correction published the exact final
12 characters, then the first request was refused before dispatch.
The focused actual-reset test failed on the exact variant before the
change, then passed all 13 variants. Validate against fresh browser
sessions without altering the real session or classifier. Receipt
traces contain only phase names. Expected to affect the first gesture
after Reset. The original boundary action has one legal inverse. The
repeat test is retained as a distinct control and a refusal is still
reported. No claim for subsequent re-application.

### TD-186 B · private Firefox, first inverse and repeated request

Baseline 64de13a6. Source 3724 fresh / 0 reused, private release 5a3f2650.
In two clean single-case fields and both end-to-end Firefox cases, the
first inverse restored both inputs exactly, including the terminal space
and Russian decoder. Three traces crossed reset_bound and observed.
The fourth dispatched without Reset. All four failed at redo, so the two
complete browser series remain 7/11 Firefox and 3/9 Chrome including
DS04 controls. Chrome's original six SPC03 refusals occurred at Space.
Evidence in ~/.cache/lay/development/td186-20261219/repair-verified.json.
Review 8/10. The reducer test alone cannot prove bridge admission, hence
the live gesture with verified PID and result. For C bind dispatch_bound
only AFTER obtaining a live token to avoid a misleading positive event.
No change to the stored token, output, dispatch or proof. Check the same
two failed controls and the first inverse with and without a text prefix.

### TD-186 C · Plasma X11 XRDP

Private IME 8134a8d8c3682ae168bc41404ca7994ba40e381fe8aacd250d168ba99e639114.
Independent final review 10/10 scoped to first inverse. Removed the
premature dispatch_bound event. Guarded active-word, architecture, field
scope and 3724 fresh / 0 reused source checks passed. C kept B's
admission and used the exact same sealed action and executor.
Map @ 64de13a6
src/bin/lay_ibus_engine/tail_memory.rs -> remember the sealed boundary action
src/bin/lay_ibus_engine/kde/firefox/boundary_return.rs -> capture and matched_reset
src/bin/lay_ibus_engine/window_interaction/observation.rs -> observe_pair_result
src/bin/lay_ibus_engine/window_interaction/authority.rs -> exact inverse opportunity
src/bin/lay_ibus_engine/shift.rs -> require live Firefox XRDP projection client
src/bin/lay_ibus_engine/committed_tail.rs -> plan_recorded_boundary_inverse
src/bin/lay_ibus_engine/kde/correction_return.rs -> stage_kde_return_with_origin excludes pairs

In Firefox the 11 primary rows were 7 pass / 4 fail, in Chrome 9 rows
3 / 6. This includes the DS04 one-word controls which passed in both.
Both single cases and the last two combined SPC03 rows reached the
exact original spelling on undo and failed the repeat. Recheck of the
first inverse only in 4 separate Firefox fields gave 3 pass / 1 fail,
including a failure after an existing prefix (TD-225). The 7 verified
undo latencies including primary rows had median 42.54 ms, maximum
42.83 ms. DS05 and held Shift passed, including lowercase after release.
The target ерка was absent in all 3 Tab rows (blocked). The actual
suffix ерить was pinned separately and the expected проверить, both
directions for TAB01 and TAB02, and TAB03 passed 3/3. No reassignment
of the original blocked rows. The helper for the extra private trials
validated text, caret and decoder. No visual acceptance is claimed.
Receipts under ~/.cache/lay/development/td186-20261219. red.log,
a-focused.log, c-{active,canon,graph,scope,changed,native}.log,
repair-verified.json, repairc-verified.json, cross-verified.json.
No service, installed file, global session or release was changed.

### TD-187–193 · separate observations on 19 December

All paths below are under ~/.cache/lay/development/td186-20261219.
No release, installed bits or real user learning. Extra controls use
private profiles. A fresh comparison is necessary for profile changes.

* TD-187–189. Model source compared to 7153be7c. scenes, pins,
  results.sha and extra.log describe 22 offline probes and their trace
  digests. This is diagnostic, outside the fixed audit. In the initial
  trace omitbind.trace under ../td183-20261219/, настройки already leads
  (1.257, L3 neutral, no directional certificate). Two new contexts
  containing that exact earlier word yielded настройки. The query
  проверь настроки abstained. With two omissions услать outranks
  усилить (1.227 vs 0.922). Neither has directional support. Repeating
  усилить earlier did not give authority for услть. Do not lower
  a common threshold. In technical token trials, the dot guard holds
  for terminal components of length two to four, drk.xtybt converted
  to включение. Four technical controls were preserved.
* TD-191. cross-verified.json and episodes-verified.json used the
  old read-only model directory. They cannot certify persistence.
  191-write-sandbox.sh links only the immutable models from a fresh
  writable private parent on tmpfs. With that change countable-verified.json
  and write-counts show one general event, no restoration IDs in Firefox.
  The original spelling survived each Backspace edit three times, but
  the fourth occurrence changed. Reset followed each client Backspace.
  In Chrome the second occurrence stayed unchanged so a second refusal
  could not be collected and the full sequence is not established.
  The neighbor control after the fourth restoration was not reached.
* TD-192. contrast-verified.json includes three fresh Chrome sessions,
  one for each punctuation pattern. All failed on both the first input
  and the second attempt after clearing. All six neighboring checks
  passed. Ctrl+A alone does not explain the difference vs Firefox.
* TD-193. On the Mini private nested KWin Wayland desktop actor.py
  checked window and widget focus before and after each reading. probe.rs
  used the actual checked-in focus observer. Five PID/title matches and
  stable A → B → A identity (result, origins.sha, log.sha, td193-focus1.log).
  The full manual gesture did not work. The native GTK B field had ф
  before and after the pair, A showed п on return. No held keys.
  No acceptance on a physical compositor or real keyboard.

### TD-194–196 · private Kitty on Plasma X11

Base 17cf1703, IME 8134a8d8, Mini QA, /usr/bin/kitty 0.45.0, Bash read -er
captured text without shell execution. Evidence directory
~/.cache/lay/development/td194-20261219 (pending-verified.json, title-verified.json,
editor-verified.json, 195-{rus,eng}ready.py and title.png).

* TD-194. Whole-token projection in src/manual_toggle.rs::plan_manual_toggle
  yields цусрфе-у and еудупкфь-ом. Both whole-word controls, кто-то
  and привет, passed. A suffix-only feature is still deferred.
* TD-195. First launch attempts never reached the editor. In a private
  child, kitten ask failed opening /dev/tty with ENOENT. The terminal
  fixture already has a new devpts instance. Supply only the controlling
  tty alias in that private namespace, with no inherited controlling TTY.
  The original Ctrl+Shift+Alt+T now works from English. Verify an actual
  kitten ask, clear the prefilled title in EN, then set the typing
  language. Reopen after Return and read its exact --default argument.
  The abc control round-tripped. With fragments disabled in the private
  profile the two independent receipts were привет + six U+007F + ghbdtn
  and ghbdtn + six U+007F + привет. With fragments on, the initial
  automatic correction also appended literal DEL. A terminal_erase_commit
  dispatch receipt is not a content receipt. Bash interprets DEL, this
  editor stores it. The C04 single-frame rule forbids trying a second
  writer or global key injection to compensate. No changes to Kitty.
* TD-196. Visible question controls came from private Bash. A plain y
  had the same outube suffix before and after the two English questions.
  The Russian answer д displayed альше. All five captured answers were
  exact. No prompt side channel or one-letter filter added.

TD-197 and TD-198 remain deferred feature work. Neither cosmic-session
nor flatpak is on PATH on the two machines checked. TD-199 conflicts
with two existing gestures, TD-200 remains explicitly deferred until
last. No packaging, alternate gestures or editor integration in this step.

## 2026-12-19 · TD-203 · base 4560f6ad

The same verified V9/V90 inputs reached ready in 15.58 s under dev and 1.40 s under release. The IME rejects a warmup exceeding five seconds before registration. Debug stacks in the private worker show SHA-256 compression and validation of L2 postings and bindings. The direct and lifecycle measurements agree.
Only change Cargo development code generation for lay and sha2, preserving debug assertions, debug information and the unoptimized test overrides. Keep the existing readiness checks, five-second maximum, library, features, lockfile, release and metrics profiles, session controls and field routes. Verify the effect on the build cost separately.
Compare the private startup probe and actual dev engine on Mini. Confirm the test profiles via Cargo metadata, the manifest and the isolated worker. Preserve failures and record the precise comparison with the unmodified profile.
Preflight [2026-12-19-dev-ime-warmup.json](../architecture/decisions/2026-12-19-dev-ime-warmup.json). Evidence /home/ubu/.cache/lay/development/td203-20261219.

## 2026-12-19 · TD-203 · Development engine startup

At 4560f6ad the same isolated L2 probe with the startup worker took 15,582 ms with the old dev configuration, 4,780 ms with Lay at 1 and SHA-256 at 3, 1,726 ms with Lay at 2 and SHA-256 at 3 and 1,396 ms in the reference release. Direct warm calls took 15,577 / 4,771 / 1,732 / 1,396 ms. The probe does not run Exact in parallel. Compare profiles.json, probe.rs and */both.out. Cached builds of the two experimental profiles took 41.36 and 48.29 s. Not a clean build comparison.

The real dev engine 68301b4122783bdc reported ibus_startup_warmup.completed including Exact with all ready flags true in 1,186,788 and 1,188,281 µs in Plasma (startup.log). The two warm-verified.json runs show typed, undone and reapplied text with one separator and caret 7 for Firefox and Chrome. The same bytes activated via private GNOME Shell Wayland (b-gnome.log, td203-wayland.sha256). Shift pairs reached the client there without converting ghbdtn under C04 (TD-176). Space converted it to привет and RU. The two desktops use separate fixture profiles.

Independent review 9/10. Added actual test compiler-artifact.profile records (test-profile.json, Lay, SHA-256 and IME opt-level 0, debug assertions and overflow checks enabled). The dev optimization affects all Lay targets. No change to release or metrics. Full changed gate 3,724/3,724 fresh on Mini (b-changed.log).

Receipts in `/home/ubu/.cache/lay/development/td203-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-204 · base c3ec90ae

On the unmodified private KWin test bus, 14 direct tests pass. Under the normal read-only source sandbox all 14 fail on RequestName with the system session configuration because the DBus AppArmor policy query gets EROFS. Both versions start a fresh socket.
Use the existing test-only scripts/proof/ime-client/dbus.conf for the isolated process. Require the exact private socket in the mode 0700 test directory. Do not edit the config, system bus, AppArmor, worker sandbox, production observer, runtime or installers.
Run all seven KWin IPC tests in each real consumer inside the ordinary sandbox and directly. Verify both private bus addresses and the complete source gate without the release wrapper.
Preflight [2026-12-19-private-kwin-ipc-test-bus.json](../architecture/decisions/2026-12-19-private-kwin-ipc-test-bus.json). Evidence /home/ubu/.cache/lay/development/td204-20261219.

## 2026-12-19 · TD-204 · Private KWin IPC tests

Same seven actual_ipc tests in each of lay-daemon and lay-ibus-engine. Before the edit, direct 14/14, ordinary hermetic sandbox 0/14. The daemon started, but the service could not request its name because the system bus config queried AppArmor through a read-only filesystem. The existing private test config is used with one exact --address in a test-owned 0700 directory. AppArmor mediation is disabled solely on this fixture bus by its existing config. Host bus, host policies and the production observer are unchanged.

Review 9/10. After review, require the entire output line including a single 32-digit hexadecimal bus GUID. In both revisions 14/14 directly and 14/14 in the actual source sandbox. Both full development gates passed on Mini, without the release wrapper. Initial 3,724 fresh, final 3,607 fresh and 117 confirmed from unchanged units. Red, green, final logs, ipc.py, b-changed.log and c-changed.log record the comparisons.

Receipts in `/home/ubu/.cache/lay/development/td204-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-212 · base df2bd703

Both whole test registries currently participate in every reusable unit key in addition to the complete manifest object. A local change to one discovered target therefore expires unrelated proof even with identical binaries, dep-info, common inputs, policy and worker.
Partition canonical verified test metadata by target only after full discovery. Retain all common policy, exact known-failures binding and all compiled consumers of both files. Keep integration and release checks, source closure, worker identity, and final input recheck intact. Fall back to a fresh run for unverified dependencies.
Prove a pre-change miss on a one-target row change, move, remove, isolation and a compiler consumer. Exercise bad bindings and global inputs. Replay actual TD-186 manifest versions one factor at a time and run normal worker verification.
Preflight [2026-12-19-test-target-manifest-evidence.json](../architecture/decisions/2026-12-19-test-target-manifest-evidence.json). Evidence /home/ubu/.cache/lay/development/td212-20261219.

## 2026-12-19 · TD-212 · Test manifest scope

Before: three failures in ReuseTests (red.log) including an unrelated unit invalidated by a different target's registry rows. The implementation verifies the two canonical files, their modes, the known-failure policy and zero count. The full manifest is still discovered and compared. Only validated derived counts and the known list's exact manifest binding can be decomposed. Every row of a target is retained. Compiler dependencies retain both unmodified file digests. Integration tests still execute. Unidentified inputs require fresh work.

A/B with actual compiled artifacts and dep-info for the same Mini build (final-ab.py and final-ab.log), varying just the two registry files from 64de13a6 and 17cf1703. Total rows 3,780 → 3,781. Previously the common key changed for 11/11 units. Now one key differs (IME 1,229 correctness rows). Other 10 units account for 2,339 correctness rows. This is a comparison of keys with other inputs fixed. No wall-time savings inferred. Global policy, dependencies, target move and malformed pair tested independently.

Review 8/10 → 10/10 on two remarks. A missing pair in an incomplete inventory previously produced zero freshly executed units instead of three on a second lookup (red3.log). Removed the exception, bound tests to canonical inventories and checked both direct consumers. Final 16/16 ReuseTests, 174 tooling checks, full manifest 44 targets, 3,724/3,724 fresh because the shared harness itself changed (c-analysis.log).

Receipts in `/home/ubu/.cache/lay/development/td212-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-213 · base 46b4c656

Task lookup matches the literal first column only and misses the three linked entries TD-160, TD-161 and TD-162. Scanning into the historical archive can also return superseded text.
Read the active table only and accept the exact task number as plain text or one complete Markdown link in column one. Preserve the existing task summary, index and map checks.
Reproduce unknown linked task, test inline links, plain rows, neighboring task IDs, unrelated mentions and archive-only rows. Check every current TD in the active table against the tool.
Preflight [2026-12-19-active-task-register-links.json](../architecture/decisions/2026-12-19-active-task-register-links.json). Evidence /home/ubu/.cache/lay/development/td213-20261219.

## 2026-12-19 · TD-213 · Read linked task IDs

Before the change all three linked IDs were unknown (old-ab.log) and the regression selected an obsolete plain archive row (old.log). After the change every register row and section count matched the task and index operations (58/58, final-ab.py, final-ab.log). All five workflow tests passed including malformed links, prefixes and archive controls (final.log). Full changed gate 3,724 fresh on Mini (b-changed.log). Independent review 10/10.

Receipts in `/home/ubu/.cache/lay/development/td213-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-214 · base 5c2a16cb

Four first gestures on Chrome after a layout projection on Space are refused with no_proven_delete_backend. The same real fields can supply a closed-word observation. Chrome reports IBus capability 9 and the receiving engine retains a pending LayoutProjection, while observe_xrdp_closed_word allows only spelling inverses and plain words.
For an explicit ManualToggleV3 on KDE X11 XRDP only, let the existing reader witness one exact pending recorded layout projection on a known word in the entire focused Chrome field. Require the current token, shared owner, epoch, original/result identities, caret, no selection, single accepted boundary and current binding. Reuse the existing presentation owner for one NBSP if needed. No new transport, mutation, layout change, authority, GNOME, terminal or Firefox changes.
Red source regression and private XRDP failure, stale and foreign negative controls, literal and NBSP fields, own projection vs spelling, active-word and changed gates. Run private Chrome DS05 both settings, actual visible text, repeated gestures, decoder and position, Firefox and Tab controls.
Preflight [2026-12-19-chrome-closed-layout-observation.json](../architecture/decisions/2026-12-19-chrome-closed-layout-observation.json). Evidence /home/ubu/.cache/lay/development/td214-20261219.

## 2026-12-19 · TD-214 · Chrome closed layout result

Before (baseline-verified.json, 8134a8d8), all four first inverses returned no_proven_delete_backend and delegated (status 2). On factory activation Chrome offered capability 9 and no surrounding callback. The closed-word observer skipped the pending layout projection. A new receiver test failed against the original code because NBSP was retained in the tail only. The first implementation re-locked shared state during the quarantine check (green.log, stopped the single test). Moved it outside the lock before any native trial. In both dev trials all six Chrome cases passed (draft-verified.json). The observer requires a current known owner and exact recorded one-word conversion. It validates the whole field, unselected final caret and current native identity, then uses install_projected_space_presentation for NBSP. The existing verifier and edit executor are unchanged.

First optimized engine a952154f 18/18 (first-verified.json). Review 8/10 → 10/10. Reproduced the timeout aftermath in the receiving engine test (retry-red.log). After losing the observer binding, allow the same exact NBSP. Formerly accepted NBSP cannot change to ASCII, a different word or an omitted separator. This test simulates the state after the timeout, not the timeout itself. Final 4/4 chrome_, active-word 14/14 and 3,725 changed checks (3,260 fresh, 465 reused, d-changed.log).

Optimized IME d584e29d in isolated Plasma X11 XRDP, actual input, field, caret, decoder probes and modes verified. Four DS05 fields (plain, rich, textarea, iframe-rich), DS01 and TAB01. Chrome off and on 6/6 each, Firefox off 6/6. DS05 median / p95 in ms across 12 shifts per run 55.33 / 56.12, 52.50 / 56.85, 41.40 / 117.82. Raw log references, SHA and steps in final-verified.json. Not a complete browser matrix. Identical-text cross-field movement before observation not exercised. Delayed third Firefox shift remains TD-215.

Receipts in `/home/ubu/.cache/lay/development/td214-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-215 · base a52cd791

In all four paused DS05 fields on a952154f the first handoff has KnownStart and a complete stock IBus snapshot, but no sender-side projection receipt. First Shift returns the recorded word. Second falls through to daemon exact replay, its first Backspace loses word start and the third request is refused with context_authority. TD-174 covers only the Reset case.
Pin the already recorded single-word inverse to a fully observed KnownStart Firefox field before dispatch. Reuse its existing projection repeat slot, verified handoff, maximum age and exact field reread. Preserve the Reset-only entry and do not infer KnownStart, extend a deadline, accept suffixes, change Shift routing or add an edit backend. Only Firefox on Plasma X11 XRDP may enter the added observation path.
Red and green transfer test for the stock receiving case, stale/wrong field and replay controls. Native 800 ms pause across three gestures in four editors. Compare ordinary DS05 and control gestures in both browsers, active-word and source gates.
Preflight [2026-12-19-firefox-known-layout-return.json](../architecture/decisions/2026-12-19-firefox-known-layout-return.json). Evidence /home/ubu/.cache/lay/development/td215-20261219.

## 2026-12-19 · TD-215 · Firefox third Shift pair

The failing delayed sequence was real in all four fields with a952154f. In a known-start receiver the second gesture could be delegated for replay, where the first Backspace lost KnownStart. A later gesture then saw context_authority. This is separate from the reset-before-return case in TD-174. Red projected_inverse, then two residual pilots 3/4 each. The iframe delivered a valid stock callback on the third receiver. The textarea already had a valid bound proof. Each observation supplied a failing regression before its repair. Keep the existing proof if valid. Bind a known receiver with no previous proof only from a live, whole, unchanged stock result of the recorded projection with verified Firefox ownership. Recheck the stock result against the same accessibility field, epoch, caret, selection, layout mode and first receiving revision. No inferred original, prefix, stale record, exhausted reset or new route is accepted. No change to source lifetime, existing 700 ms transfer window, detector, verifier, executor, GNOME or Chrome.

Mini private Plasma XRDP. Optimised IME 3469aa866a00, delay-verified.json, 4/4 plain, textarea, rich and iframe-rich with 800 ms between gestures and a decoder probe. Twelve gesture observations median 39.48 ms, p95 39.86 ms. Regular-verified.json 6/6 each Firefox fragments off and on, 6/6 Chrome off including Tab and layout controls. Separate stress-verified.json 11/12 in Firefox across 220/90/320 ms. Failed first inversion after two factory activations at 320 ms in plain. Stock tail and caret length 7, NBSP, requested_exact_snapshot. No change to that request under this task. Track TD-226 independently. Verified raw hashes, phases, mode, caret, focus, selection and probe, no physical result claimed. Active word 14/14, canonical checks, graph, scope, changed 3725/3725 fresh. Review 9/10. Added KnownStart with a stock receipt on third transfer to the same test (17 variants). Focused test green, post-review changed 3725/3725 with 3260 fresh and 465 reused.

Receipts in `/home/ubu/.cache/lay/development/td215-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-216 · base 08af9976

A private guest KWin Wayland desktop with a separate kernel keyboard and XWayland WezTerm delivered the Tab completion. The daemon detected the gesture, the manual bridge delegated status 2 to its empty word buffer. Both manual_xim_profile and terminal_class exclude Wayland even for a verified X11 client. In boot11 the actual line was проверить я. In base12 the second word also remained unchanged. Do not equate missing XIM on the older client with this failure.
Limit the extra capability to the existing manual WezTerm observer when the active KDE window uses XWayland. Require the exact executable, X11 active window, input focus, WM class and XRes server PID in addition to the existing KWin and single-pane Bash observation. Preserve X11 behavior, the existing begin/end verification and expiry. No generic Wayland terminal capability, no alternative writer, no GNOME, installation, presentation, key handling, terminal configuration or service changes.
First capture in isolated KVM using the actual shipped test input driver. Negative executable, purpose and session checks. Active-word, targeted WezTerm, canon, generated graph, field diff and affected lane. Compare immediate text and language probe with before, verify both directions in the guest and the existing Plasma X11 terminal control. Preserve live input and distinguish virtual from physical.
Preflight [2026-12-19-xwayland-terminal-keyboard.json](../architecture/decisions/2026-12-19-xwayland-terminal-keyboard.json). Evidence /home/ubu/.cache/lay/development/td216-20261219.

## 2026-12-19 · TD-216 review and TD-217 preflight

TD-216 A reached IME on the KVM guest, manual status 0. Review 6/10 found that looking up XWayland before the bridge could delegate on loss. Discard that probe. Establish the exact same admission token before any await. Ask KWin first, distinguish an unrelated window from a failed XRes check of WezTerm and revalidate the token for a foreign field. TD-217 shares the same first rejected operation. In 217ab the newer client took 61 to 77 ms for five CLI queries, excluding KWin, against a total 80 ms. The stable took 29 to 33 ms. Check the same single local pane and foreground shell. Re-read only the pinned row for the second digest under the same verified focus and foreground Bash. Take the final cursor and pane snapshot after that read. Do not select a new row on changed metadata. Keep the two full row digests, exact authority and final postcondition checks, 80 ms budget, no retry and no second writer. Identify late rejection stages without text. Same three KDE Rust files and controls. See docs/architecture/decisions/2026-12-19-xwayland-terminal-keyboard.json and /home/ubu/.cache/lay/development/td216-20261219.

## 2026-12-19 · TD-216 · WezTerm XWayland and manual line verification

In a disposable guest with no network, KWin Wayland, XWayland, XIM and a private kernel keyboard driven by lay-test-input, the daemon detected both taps. boot11 saw status 2 with an empty buffer after Tab, base12 the same second word. The old desktop package failed XIM before the trigger in boot9, boot10 and a2. Treat that separately. With an active context in 20261218 the new XWayland path checks the authentic KWin window first, then the active XID, actual X input focus, WM class and XRes server PID tied to /usr/bin/wezterm-gui. Unrelated windows retain their original admission check. The first 6/10 review rejected a preliminary asynchronous PID lookup. It was removed. The existing bridge check now precedes any wait and is checked also on a foreign window. A mismatched XRes proof for WezTerm rejects. Same atomic text executor and 80 ms deadline, no authorized change to ordinary typing or presentation.

Initial regression test failed at Wayland session eligibility. Candidate A reached the intended writer but timed out in row verification. TD-217 fixes the common redundant observation below. Final 0b53042fd36d. b9 checked the first and second words after Tab via two gestures each. Bash and WezTerm snapshots showed проверить → ghjdthbnm → проверить with the original prefix, all four replies handled and the physical z position producing я after return. Fresh EN setup b8 checked привет → ghbdtn → привет after Space with both gestures. terminal-verified.json validates the exact six replies, intermediate modes, active process and raw line. No claim for an actual physical keyboard, native Wayland client, native Wayland IME, cold XIM or sustained load. The guest materializes the same verified CLI libraries in its own RAM. Earlier b1, b3, b5 and b7 show deadline refusals under variable load. b7 also never established the DS05 precondition after two prior scenarios. No retries by the product.

Active-word 14/14 and 10 focused checks. Canon, scope, graph and 3725/3725 fresh on both steps. Final independent review 9/10. The missing cursor drift check was exercised in the separate private client fault test described below.

Receipts in `/home/ubu/.cache/lay/development/td216-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-217 · WezTerm repeat observation

Compare td175-217ab with td175-217b and td175-217cc, all using the same fixture and new separate CLI timings. Five command calls took a median of 63.37 ms on the newer client versus 30.285 ms on stable before any KWin calls. The old sequence failed all three gestures on nightly, 3/3 on stable. The final path reuses the already pinned pane and shell for the second read. It never follows a new row for verification. Both fresh row digests, the final pane, cursor, shell, window and token are still required. One CLI process removed, no time extension. Newer WezTerm 3/3 on both runs. Older client 3/3 on 217cc and four blocked including visual on 217b due to no XIM input context. VIS01 typed-inverse still failed on every connected run. The separate CLI timings do not establish end-to-end gesture latency.

Negative control 217dn4 only. A CLI test double in the private mount namespace kept both rows identical and changed cursor_x in the final list reply. The intended output stayed проверка я, final_rejected row, status 0, no manual edit or daemon fallback. Preserve 217dn2 which also rejected but the harness counted an extra subsequent List from the probe. 217dn3 never obtained XIM. The corrected harness bounds the injection to the gesture and checks it before typing the probe. Raw traces and comparison-verified.json retain original attempts and statuses. This is diagnostic evidence, not a physical-client claim. Same code and gate as TD-216.

Receipts in `/home/ubu/.cache/lay/development/td217-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-218 · base bb98ca80

Real isolated desktop IBus activation followed by a manual managed launch kept the original engine running and transferred both service names to the second process. First-ibus.log has 289 on :1.13 then 289 and 554 with 554 on :1.28. This is a shared service-startup integration task for KDE and GNOME only.
Reserve the existing LayIme session name exclusively before publishing the IBus factory. Set both replacement flags to false explicitly. Do not rely on zbus 5.16 defaults. Keep the existing publisher order, startup checks, key routing, focus handling, desktop adapters, text executor, user services and installers untouched. Reuse the private test bus via a shared test-only helper for registration, refusal and restart.
Red duplicate registration, normal owner and reacquisition, legacy owner compatibility, private GNOME double launch and native KDE activation, active word, affected source lane and architecture guards. No live operations.
Preflight [2026-12-19-exclusive-ime-activation.json](../architecture/decisions/2026-12-19-exclusive-ime-activation.json). Evidence /home/ubu/.cache/lay/development/td218-20261219.

### TD-218 · separate session buses

Review 8/10 after 3726/3726 and initial private GNOME/KWin protection. The first bridge lock cannot protect the separate factory when a caller shares only the IBus address. Reproduce the conflicting IBus request in the same private bus harness before changing the flags. Keep the same files and same stop-before-restart contract. Revert both exclusive reservations together on an activation regression.

## 2026-12-19 · TD-218 · Exclusive IME activation

Before on 0b53042fd36d a concurrent activation replaced PID 289 (:1.13) with PID 554 (:1.28) while both survived. The private peer tests failed independently on bridge and factory replacement before the corresponding fixes. On 44bc8d6c377c the first change kept one owner, yet IBus remained replaceable across independent sessions (review 8/10). On 6c802fb77509fe94 both service names now refuse replacement or queuing. Private GNOME Shell / GRD with GTK3 under ibus and wayland refused both simultaneous and independent-session launches with NameTaken, 4/4. The focused field reached «привет » twice, then actual controlled lab exit and IBus reactivation changed 289 :1.13 to 723 :1.40 and 288 :1.13 to 722 :1.39. No acceptance claim for GRD manual input (TD-176). Private KWin Wayland + XWayland guest still used PID 432 :1.6 after refusal. Four toggles after two Tab gestures retained the expected word, prefix and decoder. XRDP rich and iframe controls 8/8 Firefox + 8/8 Chrome. One positive run does not retire intermittent TD-219. See verified.json, repeat/, terminal/, browser/. Target 8/8, active 14/14, 3726/3726 fresh, canon, scope and release-mode build passed on both variants. Final review 10/10.

Receipts in `/home/ubu/.cache/lay/development/td218-20261219`. The user sessions, installed bytes and published version were left untouched.

### TD-219 · isolated baseline at 81629da8

The analyzer retained a rich-field refusal on 31e66ae3 with current identity and a 9→7→16 Reset sequence after Tab. One pass on 6c802fb77509 cannot disprove the race. Observe the actual input events after each isolated trial, the previous deletion and first replacement offsets, final separator and manual status in rich and frame. Reject a wait unless paired scopes remain current and unconsumed. No new authority. Reuse the staged td218/b artifact. Bind the actual binaries, worker checkout, launcher, input manifest and configuration to the private receipts. Change no live field or desktop setting.

## 2026-12-19 · TD-219 · base 81629da8

On 31e66ae3 and 6c802fb77509 XRDP Firefox rich editors a confirmed Tab was inverted to Latin, then a late erased separator at 7/7 arrived after 2 or 8 replacement presses. The stock progress check only accounts for one. The following Reset has no predecessor and the second Double Shift is refused. No older receipt can change the text or create a word.
In the existing KDE Firefox observer only, allow the same exact, still inert reflowed separator while an authenticated replacement prefix is strictly in progress. Require paired scope, exact expected buffer, press count, focus and expiry, shrinking source, no selection and the adjacent Reset. Keep full result checks, final caret, shared authority, delivery, apps and desktop settings unchanged. Roll back both scoped files if a contradictory observation survives.
Detect the old denial with 2 and last letter callbacks. Check the original one, wrong closing separator and foreign scope, selection, cursor, client, expiry, lost progress and shared mismatch. Active word, changed sources and both browser rich controls. Distinguish callback ordering under live input from deterministic negative tests and do not claim every real race observed.
Preflight [2026-12-19-firefox-rich-second-word-tab-replay.json](../architecture/decisions/2026-12-19-firefox-rich-second-word-tab-replay.json). Evidence /home/ubu/.cache/lay/development/td219-20261219.

### TD-219 · controlled callback timing

On 6c802fb77509 the 219-rich 5/6 trace at row 5 shows eight matching presses, the late NBSP separator, one target character then the full result. The preserved two-press shape failed the old predicate. The 3 positive/negative groups then passed in isolation. An extra check after Space initially assumed UnknownStart, but Space has already produced a word boundary. Check that the first-letter echo leaves the pre-existing knowledge exactly unchanged and cannot authorize handoff, refresh or ack. The complete lane on A hit the bounded P2P timeout after adding the ten last-letter cases to twenty existing negative scenarios. Keep original deadline and original cases together, run only the new independent set under a fresh instance of the same timer. No production change for this failure.

### TD-219 · tighten expiry control

Review 9/10. Synchronize the expiry fault in the stored progress witness as well as local/shared copies. A scope mismatch must not mask expiration. Verify denial of refresh and acknowledgement immediately after the erased boundary. Only test code changes after release-mode 543fa7d46832. No claim that the exact delayed 7/7 snapshot recurred in its 6/6 probe. Positive and negative ordering tested deterministically.

### TD-219 · second cadence

Use the identical 543fa7d46832 release-mode artifact, identical current production source and field oracles. Compare an additional pair of rich/iframe TAB02 gestures with 800 ms between the settled first gesture and the next instead of 120 ms. This isolates an already settled word from the fast pending case. Keep all exact text, caret, layout and decoder assertions. No repeat until green.

### TD-219 · classify the extra full-field mismatch

Both extra 800 ms cells failed on 543fa7d46832 at a final 16/16 snapshot with expected length 9 and current identity. The frame had no intermediate SSI at all, so the new 7/7 progress predicate was not reached. Compare the same two cells and actor with 6c802fb77509 to distinguish a pre-existing, independent full-result defect from a regression. No changes to the steady-state rules.

## 2026-12-19 · TD-219 · Late Firefox separator after a partially replayed word

Baseline 31e66ae3 rich and 6c802fb77509 iframe-rich lost the repeat after an erased second word was reported late. The 7/7 separator was observed after two or eight verified replacement presses. The prior check allowed one. The KDE Firefox adapter now recognizes a strictly incomplete, matched prefix while preserving the original inert state. Confirmation still requires the actual final observation. Test red at two presses, positive and negative variants include the last letter, an intermediate first-letter callback, changed final separator and a stale or unrelated scope. The timed-out grouped test is preserved in first-failed.log. Fresh results 14/14 active word, three focused groups and 3726/3726 before the native build and again after the test-only review amendment. Review 9/10 then 10/10. The production file digest remained 4350e3449da71a47. The private release-mode IME 543fa7d46832 at 120 ms passed Firefox 6/6 instead of 5/6, along with Firefox and Chrome controls 8/8 each. On the six repetitions, 18 successful gesture samples had median 92.465 ms and nearest-rank p95 107.67 ms. The exact intermediate 7/7 callback was not observed on these passed native repetitions. That scheduling case has a deterministic regression in the private IBus harness. See prefix219.json, check219.json and browser/ for original verdicts and traces.

TD-227 remains open. In a separate 800 ms exposure both 6c802fb77509 and 543fa7d46832 failed rich and iframe-rich, 0/2 each. Both first mismatches were at the final full field, expected token 9 and observed 16/16 with current identity. The frame after the change and rich before it had no interim snapshot at all. The new erased-boundary predicate cannot run in that case. No assertion that a time limit caused this second failure. See prior219.json and pace219.json. Total candidate controls Firefox 14/16 and Chrome 8/8. No general acceptance of all TAB02 sequences.

Receipts in `/home/ubu/.cache/lay/development/td219-20261219`. The user sessions, installed bytes and published version were left untouched.

## 2026-12-19 · TD-228 · base 28789b50

TD-228 through TD-237, verification tooling only. At 28789b50 the summary cannot explain shared invalidation, quantify individual work or separate a stale field observation from fixture time. Only the planned register is already dirty.
Keep Cargo discovery, complete per-target identity and verified worker results authoritative. Attribute misses before considering exactly one non-executable note. Retain all integration, focused, architecture and release checks. Keep measurement and resume advice read-only with explicit unknowns. No product, installed client, input, desktop, network transport, verification threshold or publication changes.
Prove key and verdict controls, compare isolated fresh and reused results, replay the 628-record interval, check XRDP evidence and incomplete traces, interrupted work, history lookup and graph drift. Roll back each independent tool change if it loses evidence. Record any unmeasured effect.
Preflight [2026-12-19-development-evidence-228-237.json](../architecture/decisions/2026-12-19-development-evidence-228-237.json). Evidence /home/ubu/.cache/lay/development/td228-20261219.


## 2026-12-19 · TD-239 · development sample preflight

Map @28789b50 scripts/check-lay-tests.sh → scripts/test_lanes/sample.py → existing manifest check and sandbox. TD-238 compares 42 process-isolated tests on the same IME binary at 1/5/20 jobs and/ or with a different surrounding batch. No product, execution contract, verification policy, release gate or manifest edits. See the [tooling decision](../architecture/decisions/2026-12-19-development-evidence-228-237.json).


## 2026-12-19 · TD-240 · daemon test preflight

Map @28789b50 src/bin/lay_daemon/tests/typing_assist_rules/pipeline.rs → src/bin/lay_daemon/tests/typing_assist_harness.rs → tests/fixtures/daemon_seed_replacements.tsv. Sample 0065 failed at pipeline.rs:76 from a fresh process at one and five jobs. Only the two Rust test files are declared in the tooling ADR. Retain all assertions and compare exact replay with the ordinary run.


## 2026-12-19 · TD-235 · scope measurement

Map @28789b50 scripts/architecture_graph_gate.py → scripts/rust_source_scope.py. Direct gate projection 4/4 distinct. Inner projection 1,624 calls on 812 inputs, 5.219 s in 6.084 s per build_receipt. Merge the two loops in the gate. Retain every check, independent verification and graph construction. Compare against the original implementation on equal inputs. TD-239 will use the existing scripts/dev-check.py worker as well as direct guarded execution.

<a id="td228-results"></a>

## 2026-12-19 · TD-228–240 · средства разработки на Mini

Основа `28789b50`. Каталог отчётов `/home/ubu/.cache/lay/development/td228-20261219`, ниже даны пути от него. Все запуски Rust, графа и окон в изоляции на Mini. Цель работы — измерить повторы, сохранив требования к выпуску и реальные условия проверки ввода. Продукт после TD-219 на паузе.

### TD-228 · Зависимости и TD-229 · Журнал

Map @28789b50 scripts/test_lanes/reuse.py → scripts/test_lanes/cli.py → scripts/dev-check.py → tests/test_test_lanes.py

В отчёте повторной проверки сохраняются изменившиеся пути и категории причины. Если данных для сравнения нет, причина остаётся неизвестной. Из общего ключа исключена одна запись истории `docs/development/td121-core-experiments.md`. Прямая зависимость из dep-info, общие неизвестные файлы и смена окружения остаются основаниями перепроверить результат. На 11 модульных целях не найдено включения журнала. Проверены путь положительного контроля, обращения к файлам и совпадение результатов. `results/control.log`, `results/trace-run.log`, `results/original.json`, `results/updated.json`. Изоляция основана на проверенных версиях потребителей. При появлении нового динамического чтения надо вернуть соответствующий ввод в ключ.

На одинаковых сборках с обратимой правкой журнала `results/fresh/SUMMARY.json` и `results/note/SUMMARY.json` подтверждают 3 726/3 726 за 495,757 с и 156/156 с повторным использованием 3 570 за 71,825 с. Полное время сократилось на 85,5% в этой паре. В отдельной копии Git штатная проверка только документа 0,445 с, Rust не запускался. `results/doc-only.json` и `results/doc-only.time`. Это три разных режима.

### TD-230 · Проверка после ревью и TD-234 · Следующий шаг

Map @28789b50 scripts/dev-check.py → scripts/lay_progress.py → scripts/lay-work.py → tests/test_dev_check.py tests/test_lay_work.py

Для `--since-pass` предыдущие команды, итог, манифест, разделение целей и содержимое сверяются до совета о новом запуске. Подтверждение после выполнения остаётся за рабочей машиной. При переходе между запусками сохраняются исходные и промежуточные изменения. Потеря связи, несколько каталогов, пауза и смена дерева не начинают новую работу. Пути результатов передаются явно. Состояние ввода требует своей проверки.

При фиксированных бинарниках моделирование состава снимков TD-215 и TD-219 оставляет допустимыми 2 339 результатов, меняет цель IME. Добавление истории к правке теста даёт те же 2 339 вместо нуля. TD-218 c общим архитектурным решением требует полного запуска. Это сравнение ключей, без выдачи зачёта. `results/updated.json`, `results/stage5.log`.

### TD-231 · Учёт расхода и TD-237 · Ревью

Map @28789b50 scripts/lay-work.py → scripts/lay_usage.py → tests/test_lay_work.py

Считаем уникальные ответы за интервалы (начало, конец]. Отдельные дочерние потоки привязаны к основной сессии. Паузы остаются без задачи. Историческая контрольная выборка по границам пяти коммитов дала 628 основных вызовов, 513 361 нового входного токена, 141 948 выходных, два сжатия. TD-216 и TD-217 делят один интервал. `control.jsonl`, `tokens-v2.json`. Уменьшение токенов на будущих задачах ещё не измерено.

| Проверка | Вызовы ревью | Новый вход | Выход | Замечание и проверка исправления |
|---|---:|---:|---:|---|
| TD-218 | 19 | 35 536 | 3 602 | Перехват регистрации фабрики IBus, исправлена защита второго имени. GNOME 4/4 попытки перехвата отклонены и 2/2 штатных перезапуска, `../td218-20261219/steps`. |
| TD-219 | 18 | 39 976 | 3 125 | Проверка истечения срока отделена от несовпадения контекста. Контроли Firefox и Chrome 16/16, `../td219-20261219/steps`. |

Между успешными проверками до и после замечания в основном потоке зафиксированы 41 вызов (23 328 новых входных и 5 773 выходных) и 27 (13 262 и 4 264). Это верхняя оценка дополнительной работы, включая параллельные дела того периода. Вызовы уже учтены в 628. `check-intervals.jsonl`, `repair-intervals.json`. По ревью без замечаний и без отдельного журнала расход неизвестен. Обязательность независимого ревью сохранена.

### TD-232 · Короткий отчёт и TD-233 · Время XRDP

Map @28789b50 tests/manual/xrdp_focus.sh → tests/manual/xrdp_focus.py → scripts/native_diagnostics/xrdp.py → scripts/native_diagnostics/receipts.py → scripts/lay-diagnose.py

На пяти прежних журналах объём ответа 827–1 150 байт при исходных 769 177–2 846 523 байтах. Сохранены 21 успешный и пять неуспешных сценариев и исходные номера отказов (`results/st3c.log`). Сравниваются байты вывода. Частота повторных чтений и экономия токенов пользователя не установлены.

Отдельный прогон DS04 в rich с двумя Double Shift, ранее проверенные бинарники TD-219. В каждом браузере по одному сценарию, план 2, наблюдения 2. Итог Firefox 1/1 и Chrome 1/1, объединённые интервалы 5 451,981 и 4 376,048 мс. Это измерение стенда, без переаттестации клиента. Вложенные интервалы один раз входят в объединение. Пропуски и старые неполные записи не считаются нулями. `results/timing2-firefox/summary.json`, `results/timing2-chrome/summary.json`, `results/stage5.log`.

### TD-235 · Архитектурная проверка и TD-236 · Поиск по реестру

Map @28789b50 scripts/architecture_graph_gate.py → scripts/rust_source_scope.py → tests/test_architecture_graph_gate.py

Первые замеры прямого вызова видели лишь четыре разные проекции. Ревью обнаружило ещё два обхода в обработчике исходников. Объединили обходы внутри одной операции. Отдельная проверка готового результата сохранена. Получение строк 1 624 → 812 вызовов на 812 файлах, полная операция построения квитанции 6,084 → 3,272 с. `results/pilotgraph.json`, `results/allbefore-metrics.json`, `results/allafter-metrics.json`.

Проверены 70 номеров и 89 заголовков, затем 75 и 92 после расширения реестра. Повторный поиск по 1 066 769 байтам двух журналов, медиана 6,123 мс внутри процесса, максимум 22,242 мс. Проверены номера и строки оригиналов, отказ для архивного и неизвестного номера, контрольные карты. Ускорять поиском по отдельному индексу пока нецелесообразно. `results/history-bench.py`, `results/history-bench.json`, `results/history-after.json`.

### TD-239 · Выборка по группам и TD-240 · Независимость тестов

Map @28789b50 scripts/dev-check.py → scripts/check-lay-tests.sh → scripts/test_lanes/sample.py → scripts/test_lanes/execution.py → tests/test_test_lanes.py

Для 3 570 проверок в 11 целях получилось 458 сочетаний цели, модуля и изоляции. Ротация меняет 383 представителя, 75 групп содержат один тест. Разные модули не гарантируют разных требований. Вне прохода 3 112 модульных, 120 интеграционных и 36 пакетных проверок. См. [инструкцию](../../DEVELOPMENT.md#быстрая-выборка-по-группам).

Первый проход до исправления при 1, 5 и 20 процессах дал 457, 457 и 456 из 458 за 453,021, 134,261 и 128,422 с. TD-240 выявлен именно отдельным запуском. Инициализировать учебный словарь должен сам тест. Условие, ожидаемые результаты и продуктовый код сохранены. После изменения при 5 и 20 процессах по 458/458 за 143,081 и 133,063 с, из них подготовка 3,468 и 0,746 с. `results/sample-first.log`, `results/sample-fixed.log`, `results/verified-5/SAMPLE.json`, `results/verified-20/SAMPLE.json`. Первый прогон не является контрольным результатом новой версии при одном процессе.

### TD-238 · Нагрузка, TD-241 · Подсказка, TD-242 · Повторы

Первые 41 случая процессной проверки прошли и при одном, и при 20 процессах. В остальных 283 найдено одно расхождение. На тех же байтах 42 проверки группы при 1/5/20 процессах дали 42/42, 42/42, 41/42. Порядок ответов 159800 и 159801 в `residuals.rs` требует отдельного разбора. Отдельно при 20 процессах одна проверка кэша подсказок не нашла кандидата. `results/cpu/`, `results/control20.log`, `results/sample-20/SAMPLE.json`. Поэтому 106 выбранных проверок (весь IME и все process, без дублей) идут последовательно после завершения остальных 352. На этом этапе причины ещё не были разделены. Итоги TD-238 и TD-241 записаны ниже. Анализ тел тестов выявил одну пару дословных повторов в одном модуле и 33 пары между целями. Манифест сохранён.


## 2026-12-19 · TD-241 · cold cache preflight

Map @28789b50 src/nanda_wave/mod.rs → src/nanda_wave/usage_prior.rs → src/nanda_wave/candidate_gate.rs → src/bin/lay_ibus_engine/preedit_readout.rs. Compare src/bin/lay_ibus_engine/precognition_worker.rs. Round 1 isolated a candidate cache failure even on one worker. Warmup after the first refresh took 7.172 s, beyond the 1 s refresh interval. Only test setup in the two declared cfg(test) sections may change. No edits to runtime or cache expiry.


## 2026-12-19 · TD-238 · test dispatch preflight

Map @28789b50 src/bin/lay_ibus_engine/context_admission/adapter/tests/active_composition_space_receipt.rs → src/bin/lay_ibus_engine/context_admission/adapter/tests/word_scope.rs → src/bin/lay_ibus_engine/context_admission/adapter/tests.rs → src/bin/lay_ibus_engine/context_admission/adapter/tests/residuals.rs . A signal marker observes text but does not wait for the detached dispatcher. Expected serial 159801 on Reset, received 159800 from the immediately preceding letter. Reuse complete_absent_manual_dispatch like firefox_empty_reset_expect_probe_commit. Change only the first test file.


### Итоги TD-235, TD-238–241

Объединены два прохода по производственным строкам внутри одного построения отчёта. У старой и новой функции при одинаковых данных совпало всё содержимое результата для шести входов. Без изменения получен PASS, после изменения тела, переноса, удаления, изменения зависимости и добавления нарушения получен WATCH. В последнем случае также сработала проверка typed-transition-capability. Сценарии сравнивали обработку одного исходного графа при изменении файлов. Само построение графа не менялось. Отдельно выполнено полное обновление на итоговом дереве инструментов. Ревью TD-235 после упрощения 9/10. Материалы `results/parity.json`, `results/verified-parity.log`.

В тесте TD-238 прежний маркер гарантировал получение текста. Требовалось также дождаться отдельного ответа перед следующим Reset. Существующая проверка Ping завершает предыдущий обмен и проверяет точный номер. На тех же 42 сценариях и 20 процессах 41/42 → 42/42. Независимое ревью 10/10. В TD-241 обновление данных после прогрева перед чтением восстановило 4/4 изолированных проверок вместо 3/4. Время истечения кэша, код продукта и ожидаемая выдача не изменены. Включены контроли TD-240. В раунде 1 с 5 процессами 458/458 за 189,619 с, подготовка 40,344 с. Пересечение двух раундов 75 тестов, объединение 841 тест. Ранний сбой проверки shell-входа показал зависимость от имени и формы отдельного запуска focused. Исходный вход оставлен явным, у sample свой обработчик. Пройдена проверка обеих команд и 185 тестов инфраструктуры, ещё один системный сценарий пропущен согласно его условиям. Материалы `results/{CB1,CB2}/control.json`, `results/probe-cache.log`, `results/dispatcher/run-05hz0v/tests/SAMPLE.json`, `results/wrapper-self.log`.

Итоговая проверка Mini. Полная команда `scripts/check-lay-changed.sh --compact` прошла 3 726/3 726, повторное использование 0. Тестовые этапы Rust 496,566 с. Проверки формата, библиотек и исполняемых файлов пройдены. Изолированная проверка релизного журнала пропущена при отсутствии `recent_actions.jsonl`. После восстановления отдельной команды focused повторный запуск с T480 `sample --jobs 20 --round 0` завершился с кодом 0, те же 458/458, внутри исполнителя 158,592 с с подготовкой 25,509 с, вызов целиком 169,0 с. Материалы `results/changed-full.log`, `results/dispatcher/run-wddRx6/tests/SAMPLE.json`, `final20.json`, `КАК_ПРОВЕРЯТЬ.md`, `Группы_458.csv`, `Каталог_3726.csv`.

<a id="td244"></a>

### TD-244 · Дополнительные наблюдения при перегрузке

После успешных 42/42 было отдельно запущено 282 соседних проверки IME принудительно на 20 процессах. Прошло 280. В `exact_replay_requires_current_unselected_external_tail_at_each_lease` истекло ожидание обмена (`word_scope.rs:94`). В `td121_cursor_handler_first_reset_preserves_inert_source_until_matched_receipt` не подтверждено ожидание актуального наблюдения (`native_cursor_edit.rs:23`). На этом этапе неизвестно, общий ли механизм у этих двух событий. Не приписывать их приложению. Изолированно проверить порядок наблюдений и срок ожидания. В штатной выборке такие проверки идут по одной. `results/cpu/{control-1,control-5,control-20,fixed-42,fixed-282}/results.json`.

<a id="td243"></a>

## 2026-12-19 · TD-243 · первое слово и позиция в строке

Map @28789b50 src/bin/lay_ibus_engine/space_autocorrect_prefetch.rs → src/ime_correction.rs → src/exact_layout_authority.rs → src/word_recognizer/lexicon.rs . Проверить подготовку кадра, различение известного начала и неизвестного хвоста, выбор исправления и применение в поле. Разница в позиции сама по себе не доказывает особый запрет. Исключения для одного слова, списка или окна не допускаются. Сначала сопоставить одинаковый кадр для первого и последующих слов через открытый API на Mini, затем сравнить с натуральным вводом. Приложение и текущая конфигурация пользователя по сообщению не установлены. Исходники обработки ввода не менять.

### Наблюдение и граница исправления

P1 · SPC01 · в работе. По сообщению пользователя, после `ult␠` в начале строки остаётся `ult␠`, а во второй, третьей и четвёртой позиции получается «где␠». Требование одно для всех позиций. Если Lay может подтвердить всю границу слова, место курсора и право на замену, правила распознавания, сравнения и применения должны быть общими. Наличие предыдущего слова может менять оценку языка или смысла. Отсутствие левого контекста само по себе не доказывает ни английский, ни ошибку ввода. Проверять отдельно начало документа, начало очередной строки и первое нажатие после возврата фокуса в середине чужого текста.

### Почему различаются решения в режиме normal

**Воспроизведено в ядре.** Первое расхождение возникает при выборе правил до ранжирования. В режимах normal и experimental условия добавления источника различаются. На проверяемом T480 в настройках 1.0.173 выбран normal. Существенные для решения файлы в рабочей копии совпадают с тегом 1.0.173. На изолированном Mini проверена одна оптимизированная библиотека Lay, SHA-256 `e76dff57a94f9c14ffbe3ce5125e4491ac5433ef346ec798db2e103c9261c3ec`. Подставлены только параметры проверки и синтетические наблюдения. Пользовательские данные обучения и окно не переносились.

| Ввод перед Space | Точный вариант | Полный расчёт normal | Наблюдение |
|---|---|---|---|
| `ult` в пустом поле и повтор после прогрева | нет | оставить `ult` | `keep_original`, `no_candidate`, 0 кандидатов |
| `скажи ult` | нет | `скажи где` | 1 кандидат |
| `ты знаешь ult` | нет | `ты знаешь где` | 1 кандидат |
| `а ты знаешь ult` | нет | `а ты знаешь где` | 1 кандидат |
| только перевод строки и `ult` | нет | оставить `ult` | нет слова слева |
| `строка` затем перевод строки и `ult` в том же снимке | нет | заменить `ult` на «где» | виден текст предыдущей строки |
| `tot` и `скажи tot` | нет | `tot` и `скажи еще` | вторая словарная коллизия |
| `the tot` | нет | `the еще` | встречный дефект, теряется правильный английский |
| `rfr`, `ghbdtn` | есть | «как», «привет» | сработали во всех 26 условиях normal |
| `max`, `fps`, `ULT` | нет | без замены | сохранены во всех 26 условиях normal |

В таблице для удобства показан префикс. API выдаёт замену последнего слова с одним пробелом. После первоначального ответа в пустом поле повторный отказ занял 191 мкс при том же результате с нулём кандидатов. Длительное ожидание не создаст отсутствующий вариант. Сопоставлены 208 одинаковых входов normal в двух порядках с разным значением флага фрагментов, все решения и источники совпали. Вызов происходит на Space, обработка букв до него отдельно не моделировалась. В контрольном experimental с теми же данными пустая строка даёт `experimental_layout_en_to_ru`, но `open yt` тоже меняется. В normal `open yt` и `find yt` сохраняются. Глобальное включение experimental не годится как исправление.

1. `src/word_recognizer/lexicon.rs:181` читает Hunspell, в том числе `ult` и `tot/SGMDR`. В `src/exact_layout_authority.rs:343` известная английская форма длиной три буквы блокирует точный вариант во всех позициях. Отдельная логика для двух букв к этому случаю не относится.
2. `src/correction_core/candidate_sources.rs:123` передаёт текст в `src/typing_context/pipeline.rs:34`. При normal правило `contextual_layout_en_to_ru` включается только с подтверждением `should_enable_ascii_to_ru_layout`. В пользовательском журнале успешной замены виден тот же источник. Он не подтверждает позицию отказа в приложении.
3. `src/typing_context/layout_signal.rs:20–44,96–107` делит текст по пробельным символам. Для пустого левого контекста нужен сильный признак либо особая начальная пунктуация. При русском предыдущем слове проходит и более слабый контекстный признак. В `src/typing_context/layout_signal/candidate.rs:10–49` известное английское написание без начальной пунктуации исключает сильный признак. Распространённое русское прочтение ещё может дать контекстный. Перевод строки здесь тоже пробельный разделитель. Само положение на экране не доказывает пустой левый контекст.
4. `src/typing_context/layout_signal.rs:150–153` разрешает контекстное преобразование и после одного естественного английского слова для короткого хвоста. Отсюда проверка в другую сторону на `the tot`. Нельзя просто распространить этот допуск на все слова.

**Предлагаемая граница.** Одна оценка формы и её проекции для всех позиций. Учитывать словарную неоднозначность и характер левого контекста при выборе между сохранением исходника и переводом. Не отбрасывать вариант исключительно из-за отсутствия предыдущего слова. Разделить доказанное пустое начало и неизвестное начало после потери фокуса. Во втором случае по-прежнему требовать точного подтверждения слова от поля. Отдельно согласовать, какой контекст допустим через перевод строки и какие неоднозначные формы можно менять без контекста. Одна строка `ult` не доказывает намерение автора. Не удалять защиту словаря и не расширять исполнителю права на запись. Сначала контроль на независимой выборке таких совпадений, корректных английских слов, команд, аббревиатур и технических обозначений.

Результаты · `results/profile243/` и `results/cause243/`, включая исходники частных драйверов и хеши, `TD-243.csv` с 832 строками сравнения. Они подтверждают решение ядра при готовом кадре. Исправление продукта, физическая доставка и проверка пользовательского окна остаются открытыми.

### Карта наблюдения за полем и готовности результата

```text
src/bin/lay_ibus_engine/
  context_admission.rs:168,774    подтверждена граница или пока неизвестна
  window_interaction/observation.rs:680,1065   актуальны ли слово, фокус и точный хвост
  preedit.rs:1261                 сборка кадра для Space
    KnownStart                    достаточно обычного снимка
    UnknownStart                  сверить наблюдение поля, свой ввод или точный хвост
    подтверждения нет              отказ до распознавания
  preedit.rs:1347                 одна сборка текущего слова и левого контекста
  space_autocorrect_prefetch.rs:179,626   подготовка точного варианта
  space_autocorrect_prefetch.rs:805       фоновое решение с контекстом
  committed_tail.rs:155,217       сверка актуальности и готовности при Space
src/
  ime_correction.rs:549           добавить предыдущий текст для оценки, если он есть
  exact_layout_authority.rs:321   защита исходной формы при точной проекции
  word_recognizer/lexicon.rs:181  английский словарь, системные слова и защита пользователя
```

После фокуса или разрыва наблюдения IME может видеть только последние буквы уже существующего слова. Считать их полным словом опасно. `KnownStart` и `UnknownStart` описывают полноту наблюдения. При наблюдаемом разделителе начало следующего слова подтверждено. У первого слова допустим и другой источник подтверждения. Например, для терминала сравнивается длина реально введённого хвоста и текущего слова. Потеря фокуса или неподтверждённое выделение исключают перенос этого разрешения.

Для трёхбуквенных совпадений с английским словарём `exact_layout_authority.rs:343` завершает точную проверку до контекстного правила для двух букв. Это не исключает решение общего расчёта. При Space проверяется готовый результат общего расчёта, затем доступное точное решение. Остаток ожидания ограничен 3,5 мс с начала обработки события, фоновая работа может начаться раньше. Продление обработки пары через пробел предусмотрено для двух кириллических слов (`window_interaction/observation.rs:1394`). Оно неприменимо к правому слову `ult` независимо от его позиции.

### Предварительные опыты на Mini · экспериментальный профиль

* На T480 и Mini совпали SHA-256 `en_US.dic`, в словаре есть `ult`. Для точного варианта на штатном словаре 0/7, после удаления только этой строки в изолированном представлении того же файла 7/7. В остальных 42 строках результаты совпали. Системный словарь не менялся. Изменять словари пользователей или добавлять исключения в продукт по этому опыту нельзя.
* Полный расчёт с подтверждённым кадром и без ограничения ожидания вернул «где␠» 63/63 в девяти процессах. Позиции 1–4, новая строка, английский контекст, повтор. У `tot` та же коллизия, точная проверка не дала варианта, полный расчёт вернул «еще␠» 63/63. Это наблюдение механизма. В английском контексте правильность замены требует отдельного обоснования. `rfr` и `ghbdtn` прошли оба этапа. `max`, `fps`, `ULT` остались прежними.
* В отладочном профиле после отдельного вызова прогрева L2 первый полный расчёт занимал 995–1 015 мс даже для четвёртой позиции или другого слова. Ввод `ult` в пустой строке после расчёта для четвёртой позиции занял около 1,1 мс. Это время вызова API на тестовых данных. Оно не измеряет задержку реального нажатия. Прогон использует экспериментальный уровень коррекции, изолированные данные и фиксированный L2, без пользовательского обучения. Фактическое окно не участвовало.
* Проверки `src/bin/lay_ibus_engine/context_admission/adapter/tests/terminal_delivery.rs:3020,3165` заранее устанавливают готовые решения. Они подтверждают доставку при известном результате и не ловят опоздание вычислений. Контроль SPC01 до расширения не сравнивал позиции и порядок прогрева.
* В доступном локальном журнале 1.0.173 есть предложение `ult → где` и обратное действие. Сохранённое событие не показывает отказ в начале строки. Засчитывать его за воспроизведение нельзя. Не копировать в отчёт историю набора.

### Условия закрытия после правки выбора правила

1. В изолированном поле набрать одинаковый кандидат в позициях 1–4 и после перевода строки. Повторить в обратном порядке, в новом процессе и в прогретом. Контрольный опыт после фокуса в середине слова обязан сохранить чужие буквы. Равные условия клавиатуры, EN, времени между буквами и до Space. Фрагменты отдельно выключены и включены. Не подменять отсутствие решения заранее загруженным ответом.
2. На первом несовпадении сопоставить начало слова, видимые символы, границы и наличие кадра, совпадение поколения запроса, точную подготовку, завершение фоновой проверки до Space и исход применения. Отделить отсутствие кадра, `prefetch_not_ready`, `stale_lease`, запрет ранжирования или проверки и неверный текст после записи. Проверить курсор, один разделитель, язык следующей буквы и отмену Double Shift.
3. После проверки общего правила меняйте наблюдение или применение только при отдельно воспроизведённой ошибке на этом этапе. Сохранить общую проверку права, тайм-аут, маршруты GNOME и KDE и защиту корректного английского. Требуются исходный пример, другая коллизия, `rfr`, `ghbdtn`, технические и регистровые контроли. Сохранить `open yt` и `find yt` в обычном режиме SPC02, отдельно контролировать английское `the tot`.

Материалы относительно каталога TD-228 · `results/td243/comparison.json`, `results/td243/{probe,control}.tsv`, `results/context243/probe.tsv`, `results/order243/*.tsv` и `src/main.rs` внутри каждого каталога. Нумерация префиксов 0–6 задана в исходнике. Один и тот же тестовый архив библиотеки. Входы и словари рабочей установки не менялись.

## 2026-12-19 · TD-220 and TD-221 · Chrome second-word baseline

Map @2b7e0230 src/bin/lay_ibus_engine/committed_tail.rs → src/bin/lay_ibus_engine/tail_memory.rs → src/bin/lay_ibus_engine/kde/native_document.rs → src/bin/lay_ibus_engine/kde/chrome/presentation.rs → src/bin/lay_ibus_engine/window_interaction/authority.rs .

Isolated diagnostic only. Review of td177-near-neighbors on 31e66ae3 confirms DS04 first gesture changed the layout of the corrected word in text and search. DS05 first gesture in search preserved corrected text, text passed. Analyzer 3/6, three UNKNOWN_TRACE_ROWS. Check if these are still distinct on the TD-219 candidate. Hypothesis for DS04 is loss of the inverse before selection of a manual action. Discriminate from an incorrect deletion by checking the exact edit source, active word and destination. For DS05 compare the same Latin prefix and committed boundary in each field. No early-commit experiment from TD-177. No edits to runtime, installations, global session or services. Mini private XRDP fixture only. Source 2b7e0230 has test-only changes since TD-219. Exact IME 543fa7d468328abcd7db462ea02c42d40ba3d94687ad7e7655ecacd595cbd089, daemon 8b599ac105b9db4b3e88dda541b53bef3a998ee6935606183a9ba7058aeeb79a. Frozen actor 827e73deec97a914259591534dddc33c0e2b6c1474aa67f12e67b87a0f2ccfdd, template fcb4e1ab54254394c8fe6e027f8237891405d8ce7cfdf08949ca9ad8cf8ad4d4, XRDP profile 6cf0364a8f6c9120122c8e3981494b5580d4ee63a4f4f2a6e901b508cbfbcecd. Receipt tools-1219/seq/td177-near-base220, input list refresh-td177-near-base220.inputs.sha256. Active word 14/14 before this experiment.

## 2026-12-19 · chrome-spelling-word-after-prefix · preflight 2b7e0230

TD-220. Private Plasma XRDP Chrome DS04 on 2b7e0230. td177-near-base220, 3/6. Lines 833 and 875–881 prove a live correction with 11 field scalars and a 7 scalar replacement. The Chrome reader requires equal extents and skips native acquisition. The missing delete backend restores the undo and delegates the physical typo to WordBuffer. Its layout projection is the wrong action. The Latin-prefix DS05 block is separate TD-221.

Compare the complete owned field at the end caret with no selection in the existing closed Chrome reader. Keep the edit and both sides of the inverse word-sized. Require a real boundary before the recorded word. Only the emitted final space may be observed as NBSP. Keep the common whole-word test for the other readers. Preserve owner, lease, time, inverse, native identity and executor. Risks include prefix deletion, accepting a changed field and bringing back a prior receipt. Roll back this observation and receipt refinement together. No detector, daemon, write, layout, model, Firefox, GNOME, terminal, session or installation change.

Extend the existing Chrome receipt matrix with a transposition after a prefix, a different spelling and unequal width, wrong prefix, no boundary, selection and stale-field controls. Require RED then GREEN, active-word and affected lanes, real Chrome DS04 both directions, DS16 and DS05 adjacent controls in text and search. Record denominators and residuals. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-chrome-spelling-word-after-prefix.json`.

### TD-220 A · control probes for TD-221, TD-222 and the Firefox pair

Before the change the extended Chrome receipt test fails on the accepted
prefix, then passes with word and field extents separate. Mini td220/red.log,
green-a.log and active-a 14/14. For DS04 the post-Space 11/7 lengths
exclude the stock spelling read before the first gesture. Re-run the same
two fields on A, keep both gestures and the independent decoder probe.
Only the result of the full affected check permits the native build.

The td177-near-base220 analyzer retains all six verdicts, including three
unknown trace labels. QA-EVENTS row 3 and the passive AT31 replies pair
the DS05 refusal with CharacterCount 11 twice, caret 12, no selection and
11 read scalars. A fragment had already converted the word before Space.
Probe 221-read distinguishes an out-of-date GetText value from a complete
GetStringAtOffset or TextAtOffset line. Check both properties before and
after in the isolated Chrome fields. No inference from cursor length.
Compare against TD-177 where the search count stayed at 11 for 16 typed
and accepted scalars. Keep the same caps and preedit. A diagnostic read
is never an extra permission to edit.

The td181-zenity-adapter analyzer reports six unknown trace rows and
missing end. The FSM saw the gesture and the focused owner declined
after Space. Probe 222-start compares the fresh first gesture and the
same control after Space and the exact local events around each.
The pair traces td186-firefoxb-repairc have six unknown labels. Rows
7 and 8 contain confirmed inverse and a second context_authority refusal.
td186-context-repairc reports the 4-scalar prefix and then all 16 scalars.
The pending receipt consumes an empty reset and loses the proof on the
exact surviving prefix. Compare both pair examples in the same private
coherent model profile before changing the Firefox adapter.

Evidence under tools-1219/td220/probe-inputs.sha256 and tools-1219/seq,
worker base 2b7e0230 and original TD-219 binaries for the new independent
read-only probes. Existing XRDP launcher, empty temporary learning state,
no live desktop changes. Prior raw evidence and verdicts are preserved.

### TD-220 A · private replay

On the changed 5dfa476f6c54c0def389f1fabd747c5eed2486380365a15bc84e65cc8746d756
IME, source checks 3726/3726 fresh. td177-near-a220 is still 3/6 with
three unknown trace labels. QA-EVENTS row 5 now has two exact returns
and completed RPCs, then full_no_apply/rank on typing the same rejected
word again. Separate the single and paired trials into fresh homes,
add the first word and unequal length controls. This distinguishes the
precondition from a failure after the gesture. Check each gesture, the
end cursor and decoder. Same launcher, separately pinned actors 220-one,
220-pair, 220-first and 220-other in tools-1219/seq. Keep the aggregate.
Static review 9/10, add prefixed field change and extra revision cases.

On the baseline 543fa7d4 td221-read-probe221 has two passes and four
failures, two unknown trace rows. LINE reports the new end but returns
stale search text, 10/11, 11/12 or 11/16. Cached strings cannot stand
for the actual field. Test an independent accessible event stream on
the isolated Chrome peer with the normal preedit. Actor 221-events.
The Zenity failure has native_tree_limit on DS01 in the initial empty
field as well. td222-start-probe221 has two failures of four including
the repeat after Space, missing end marker and four unknown labels.
Actor 222-tree measures the actual hierarchy before considering any
change to the existing bounded GTK editor classification.

A · tools-1219/seq/td220-{one,pair,first,other}-split220. Separate
private profiles pass 4/4. The initial word, two-word forward-only,
two-word round trip and a shorter original after «мой » all have a
complete native trace and a passed physical decoder check. Seven
matched gesture times 55.68, 48.76, 62.03, 48.37, 55.25, 56.50 and
46.98 ms. Auto-replacement 41.35–41.67 ms. No claim for an unchanged
learning profile. TD-191 covers the subsequent correction decision.
No change to the original 3/6 comparison, the other browser or any
installed session. Read the decoder probe for a live preedit, since
its current engine name may be retained by design.

TD-221 · td221-events-split221 preserves 2/6 and an isolated event
stream. The search caret advances to 12 at t+2.151, the IME reads 11
at t+2.577, the inserted space event arrives at t+4.805. Similarly a
16-scalar caret at t+7.215 precedes a stale 11-scalar observation at
t+7.613 and the missing suffix event at t+9.829. Subscribing to the
text stream alone does not establish a fresh field. No broader authority,
guessed suffix, added timer or change to client input.

## 2026-12-19 · zenity-empty-layout-xrdp · preflight 02833900

TD-222 field integration. Private Plasma XRDP X11 on Mini. The 543fa7d4 actor recorded 18 accessible objects with one focused control and native_tree_limit before an empty Double Shift. Both empty attempts on td222-start-probe221 and td222-tree-split221 left RU selected, while held Shift and Space passed. The intervening 02833900 changes only Chrome spelling presentation. See tools-1219/seq and the stored profiles from TD-220.

Classify the canonical GTK4 Zenity executable with the measured XRDP editors for empty-field metadata only. Retain the original deadline, visible traversal budget, required unique focused editable, privacy and two empty readings, exact PID and native window revalidation. Unknown executables, GNOME, compositor, service, trigger, terminal, text reads, verifier and output paths stay unchanged. Possible regression is admission of a similarly named program or hidden entry. Remove just this executable classification and its tests to roll back.

Check the existing synthetic 18-node bus control, ambiguous entries, large trees, noncanonical lookalikes and a real private Zenity startup. Run both directions, physical decoder probes, held Shift and Space, then three Tab control cases and adjacent GtkEntry. This edit cannot reach the Chrome or Firefox executables. No browser matrix for this path. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-zenity-empty-layout-xrdp.json`.

### TD-222 · Zenity · results on Mini

With the previous private engine 543fa7d4, td222-tree-split221 recorded one
focused editable text box at node 18, native_tree_limit, two failed DS01
checks and 2/4 total. The same extended bus test failed on that limit
before the executable was admitted. It passed after the change. The
active-word lane passed 14/14 before and after. On 02833900 plus the
declared change, check-iw58gt68 executed 3,726 tests with no failures
and no reuse. The source and graph checks passed.

Private release-profile engine 7b7bcd26 on Plasma X11 XRDP, td222-tree-a222.
The tree still contained 18 objects and one focused editable text box.
Both initial and later empty gestures went RU → US → RU. The same physical
key committed z then я in each round and each erase left an empty field.
Held Shift gave П and Space committed привет with its separator, 4/4.
Independent review 9/10. The live tree addresses the difference between
the flat mock and GTK ancestry. No inference about the numeric role from
the localized role name. No changes to the common observer, verifier or
executor. No installation or claim for other sessions.

The adjacent records td181-zenity-a222 and td181-entry-a222 each passed
6/6. The three private actors have explicit FINISHED counts 4, 6, 6
matching their declared sequences and individual field rows. The generic
browser analyzer reports missing END and cannot classify these GTK traces.
These are private client checks only. Evidence and engine hashes in
/home/ubu/.cache/lay/development/td222-20261219-mmpuBvts/{evidence,native}. Raw private logs on Mini under
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/../refresh-<actor>-tray.log.
For TD-223 a separate private dry run accepted all six input sets including
the four known mismatches. See td222/red223.log on the same worker.

## 2026-12-19 · install-productive-pair · preflight 8260249e

TD-223, installer only. On Mini the installed files named V90 under the canonical location actually contain a different generation. With the same admitted V9 and binary the fixed sample was 11/18 compared with 16/18 for the matched V90 pair. The existing resolver authenticates V13 but can accept stale optional files before staging. This is a package identity fault upstream of scoring. There is no publication source for automatic repair of these two files.

Check the optional canonical V90 files together by exact length and SHA-256 before V13 resolution, including offline/cache hits. Compare the associated V9 artifact and receipt identity when present. Keep V13-only and separately named experimental packages independent. Tie pins to the existing TD-007 manifest by test. A mismatch fails visibly before a write, with the old installation intact. No changes to candidate retention, ranking, verifier, learning, delivery, service admission, live systems or reload. Streaming hashes on install only, bounded memory, no per-key CPU, allocation, cache or deadline change. A separate process can still change files later. The resolver grants no runtime trust, the current runtime validation remains final. An operator must restore a coherent set before retrying. Update the release pins with the package proof if generation changes. Revert this preflight, pins and tests together if the optional configuration cannot be safely distinguished.

Compare six private resolver fixtures before/after, including current bytes, half and mixed pairs, invalid receipt, matched pair and no pair. Exercise pre-staging refusal on a populated destination and run the changed-file and architecture checks. No field dependency or runtime installation. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-install-productive-pair.json`.

TD-223 installer preflight after review. The outer install.sh --update currently copies two unit files and reloads the user manager before model resolution. Move the unchanged resolver call ahead of those copies. No change to package setup, unit content, service behavior or desktop control. The risk is a partial update if resolution fails. A private checkout fixture with no units or service manager must reject the wrong pair before touching the destination. The same guard in install-release-binaries.sh remains necessary at staging. No changes to running services or language models.

TD-223 update-order contract. The existing public test fixes the old order reload then resolve. Change that one order assertion to match the preflight requirement and add an independent rejection case checking both original unit payloads and the full command sequence using the same private fixture. All succeeding phases, their count, learning and session assertions stay in place.

### TD-223 · production model identity at installation

Map @8260249e install.sh → scripts/resolve-l2-package.sh → scripts/l2-package-contract.sh → scripts/install-release-binaries.sh
The installer kept V13's cache and offline contracts. Six private on-disk
fixtures were accepted before this change. After it, only V13 alone and
the coherent optional generation passed. The stale Mini copy, a mixed
pair, an incomplete pair and a false lexical receipt all failed. Six extra
controls included a changed V9 binary, dangling receipt, default discovery,
explicit path, optional absence and a differently named experiment.
The real Mini model directory was read only. No deployment, runtime
admission, scoring change, or new quality claim. The earlier 11/18 and
16/18 scores belong to the separate comparison on 7153be7c.

An installer test first demonstrated productive_mismatch on the old resolver.
Review 8/10 then 9/10 found uppercase hashes, an ill-typed byte count,
multiple JSON values and the early unit copy. Tests now check all of these
including an invalid document preceding an otherwise valid receipt.
The first public run on the new ordering found the former reload-before-resolve
expectation. The updated 18-test suite includes proof of preserved timer and
service contents and no reload on refusal. On a first installation system
prerequisites still precede model resolution. A failed preflight requires
a verified replacement package, never automatic deletion of learned data.

Both scripts/test-install-release-binaries.sh and scripts/test-public-issues.sh
passed on Mini. The verification scope for this installer change was the
shell and Python entrypoints and their tests. The Rust suite and any
physical release checks are separate. Receipts in
/home/ubu/.cache/lay/development/td223-20261219-9swVgQku/evidence and /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td223.
The original red223.log and diagnose223 on the worker are in td222.

## 2026-12-19 · firefox-sealed-pair-cycle · preflight 7ce61573

TD-224 and TD-225, Plasma X11 XRDP Firefox. On the isolated baseline td186-firefoxb-probe221, the first manual undo restored each pair but neither repeat had an intervening final surrounding callback. td186-context-probe221 and td186-contextb-probe221 lost their initial receipt on a prefix-only delete after Reset. The observed four characters matched the prefix of a 16-character target. No evidence that granting KnownStart or repeating a layout projection is justified.

Reuse only the current sealed two-word correction and its existing recorded inverse. Match one exact surviving prefix after the same authenticated Reset, then require a fresh exact full result. For a manual cycle bind the existing KDE field receipt and Firefox observation to the same focused non-sensitive field, token, lease, epoch, revision and complete tail. Alternate only the two verified physical plans through the shared request slot in committed_tail.rs. No change to ordinary Space, Backspace, layout, candidate generation, rank, delivery, verifier, GNOME, Chrome or other client behavior. No renewed learning on later manual returns. Limit to the existing stock XRDP Firefox proof and one optional field read on an explicit gesture with the original deadline. Preserve old records' TTL. No new cache, model reads or polling. Extra cost is limited to matching one bounded suffix and recording the already selected action. Retire on stale evidence, focus, selection, partial failure or changed field. Remove the paired branch and its tests together if any unrelated range or new target can be applied.

Reproduce both losses with existing tests before enabling the branches. Check exact and different prefix, stale revisions, selection, changed activation, sealed action direction, unchanged one-word controls. Compare private Firefox two-pair and two prefix runs, controls for active typing, Space, Backspace, Tab and held Shift, plus the active-word lane and complete affected source suite. No release or actual session modifications. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-firefox-sealed-pair-cycle.json`.

Map @7ce61573 src/bin/lay_ibus_engine/kde/firefox/boundary_return.rs → observe_pair_result → src/bin/lay_ibus_engine/committed_tail.rs → stage_kde_correction_return → src/bin/lay_ibus_engine/kde/firefox/spelling_return.rs
Mini private Plasma X11, adopted 186-context actor with four independent lines and three gestures. Compare the same 224-cycle before and after the patch and retain the original 186-firefoxb controls. Engine 7b7bcd26 from TD-222 and V9/V90. Verify that only the second manual action needs a new exact field read in the missing notification case. No ordinary prefix grants start authority.

TD-224/225 before the candidate. td224-cycle-base224, checksum cd9f6af7 for the private actor, four declared and recorded text rows, 0/4. The first three restored the original pair before failing the repeat. The fourth reported a 4-character prefix, then the exact full result of 16, and refused the first inverse. A completed RPC did not establish field change. The two extended test identities both failed first on the missing proofs, then passed. The candidate binds the origin and full expected suffix, rejects a changed field on re-arming, and shares the existing request and verifier. Check the release-profile private actor only after the source gate.

### TD-226 and TD-227 · next discriminating observations on Mini

Map @7ce61573 src/bin/lay_ibus_engine/kde/layout_sync.rs → src/bin/lay_ibus_engine/window_interaction/observation.rs → src/bin/lay_ibus_engine/kde/correction_return.rs → src/bin/lay_ibus_engine/kde/firefox/presentation.rs
TD-226 baseline 3469aa866a00, td174-215stress-f-off row 11, SHA-256
646a3e9393f3b8e4abc8134b84a655ae2cbcc27751d20d84f3e9a00528a9f6a9.
The analyzer could not classify WITNESS. The independent PILOT-SSI record
shows the old US engine 41, no field or key event for intermediate RU
engine 42, then a 7/7 SSI with a trailing NBSP on RU 43 before the first
manual pair. The two transfer_ready records had revocation 114. The
first receipt is revoked on a second transfer. The old observation never
proves an exact inverse in that receiver. The successful plain controls
at rows 3 and 7 also saw in_flight_context_conflict, so that diagnostic
alone cannot distinguish failure. The daemon already selects the alias
before notifying the private XRDP listener. The IME selects the KDE group
first. Do not copy the daemon order without checking token invalidation.
The private 226-wire actor preserves stress.py's 12 trials, delays and DOM
checks and adds the passive IBus records including factory operations.

Map @7ce61573 src/bin/lay_ibus_engine/window_interaction/observation.rs → acknowledge_owned_space_boundary → src/bin/lay_ibus_engine/tail_memory.rs
TD-227 baseline 543fa7d46832, td219-slow-pace219, two failed rows.
The DOM has ASCII Space before the word and NBSP at the end. Row one
reported nine key presses, including the closing Space, and an armed
9-character suffix. The next revision is 16/16 and current, with no
selection or prior-erasure echo. Compare raw SSI versus the DOM and
the final Reset/release order with the 227-wire actor. No change to
the scope of accepted whitespace or the verifier is inferred from length.
Both actors derive from the existing 219-slow sandbox with separate
temporary profiles and no access to the user session.

TD-224 and TD-225 follow-up after the 4a00f6ed0f06 Mini run. td224-cycle-a224 improved 0/4 to 3/4 with td186-firefoxb-a224 8/8 and td186-context{,b}-a224 2/2. Cycle row four logged a new matched activation Reset, 4/4 prefix then 16/16 exact result on the manual dispatch. The original origin could no longer match. Review found a prior contrary real callback could be hidden by the 500 ms settle window. Limit the shared observation.rs change to forwarding an already matched reset and passing the same pending result by mutable reference to the existing KDE receipt. Reject any other intermediate result permanently for this return and never rebind on a second reset. Keep the existing empty sentinel for ordinary pairs. Require the established KDE XRDP Firefox client predicate for nonempty prefix receipts. Consume matching manual feedback even if a repeated pair loses its pin. Preserve all other observations, delivery, timers, word authority and postcondition handling. Verify a selected or foreign callback followed by the expected text, unsupported KDE, repeated Reset and exact third gesture before accepting this change.

TD-224 review follow-up, Mini $X/td224/b candidate. The reviewer found that removing
the staged entry can lift shift.rs's pending dispatch barrier during the settle
window. Confirm rejection between two callbacks and retain an inert dispatch
with no repeat proof after a contradiction or two matched resets. Add one
and two real Reset calls to the existing isolated test with a pinned field
fixture. The fixture supplies no input token, text, binding or gesture.
No added paths or changes to shared admission or the settle deadline.

### TD-226 and TD-227 · controlled delay and activation probes

Prior worker 4a00f6ed0f06, files under /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/seq/.
The 226-wire-evidence226 run passed 9/12. Its three losses are all the
second Double Shift inside iframe-rich with a deliberate extra 650 ms.
The first gesture in plain passed in all three trials, including 320 ms
lead. Preserve the historical failure of the first gesture separately.
The 227-wire-evidence226 run failed 2/2 on the second gesture after Tab.
PILOT-SSI under the same private run records exactly the right 16 input
characters ending in U+00A0 on receipt, 1002 and 1014 ms after Reset.
On 226-wire all rich and plain returns with NBSP and 319–331 ms succeeded,
three slow iframe-rich returns with NBSP and 973–981 ms failed, three
slow textarea controls with U+0020 succeeded. The replay timeout is 700 ms.
Hypothesis for the two slow cases is that the full field arrives after
the replay has expired and the ordinary literal comparison rejects the new
last separator. Before changing behavior, compare the same two Firefox
editors, two actions and two delays, then run only the original plain
and textarea input patterns with the 320 ms lead to separate the first
gesture. New actor hashes 227-delay 9f72c1fdedd0c36ec0cf04d807b7c177e9ce4ddcb7171ee41c722220f20c63b4
and 226-collision 4a2b13d19fe3375ec831930f178beb5a97f4b7c531f75c0dc32865114e6555e2.
Verify the actual on-wire gaps. No relaxation of expired handoffs is assumed.

TD-244 setup using $X/stress244.py SHA-256
0a3b8a505a5dfab8c4bae1b381c5dc9d7d6e0d06b53b095c7379b8c6d7894f76.
The two former failures took 1.035 and 0.569 seconds respectively. The
first test puts nine independent fixtures under one one-second budget.
The second shares that budget across eight editors and additionally checks
that polling the handler returns Pending before the canonical observer.
Determine which condition fails under contention. Use the verified private
launcher from TD-238 and separate per-process homes, run just the two alone
then three 20-process groups with the 18 longest successful neighbors on
the same binary. A timeout does not establish a product fault.

TD-242 source inspection @7ce61573. Both identical assertions have been
present together since at least 50c4303a. active_composition_gate_text
already covers the prefix and a matching single word with known layout.
The missing independent control is the same active word with no usable tail
and unknown layout. Keep both registered identities and the separate
compilation targets for the other 33 pairs.

TD-224 and TD-225 second pass, b58497f7b0f87e1b593f434291a99a771a86175ef62f0c635369dce03f8320d1.
First review 6/10 and 7/10, corrected missing client isolation and mismatch
retention. The added negative tests reproduced prefix_unsupported and
callback_selection on the initial patch. After repair both complete test
groups passed, including three manual actions and missing Firefox pin.
The second static review (8/10 and 9/10 respectively) confirmed both fixes
and recommended the two additional callback controls recorded above. It
began before completion of the second full lane. Only accept results
after the full lane and the extra controls pass.
Mini active-word 14/14, check-pj_rgapl 3726 executed, 0 reused, PASS.
The private Plasma XRDP standard text component in td224-cycle-b224 gave
4/4 (first patch 3/4, initial 0/4), matching complete text, one separator,
caret and ru mode after each Space, undo, redo and undo again. Four Space
responses median 13.58 ms, p95 and max 13.97 ms. Twelve gestures median
41.30 ms, p95 and max 42.41 ms. Two normal prefix checks 2/2 and the
separate eight Firefox controls 8/8. Field observations under
/home/ubu/.cache/lay/development/td224-20261219-pjcQQWeN/native. The standalone analyzer does not classify the new
trace rows. These private results rely on the actor's explicit observed
fields. This is diagnostic development evidence only.

### TD-226 and TD-227 · same-field time controls, TD-244 · CPU controls

Plasma X11 XRDP, b58497f7b0f8. `td227-delay-contrast227`, four identical
field/action comparisons. At 110 ms 4/4 passed. At 800 ms all 4 failed
on the second gesture, both after Space autocorrection (DS05) and after
Tab on the second word (TAB02), in rich and iframe-rich. The DOM and
the input bus both have the correct entire first result. On the slow
rows the first final snapshot was 1009, 1005, 1008 and 1003 ms after
Reset. The last separator alone differed from the sent Space.
`td226-collision-contrast227` 8/8 at 320 ms typing lead, plain and
textarea with two gestures, no duplicate adjacent SetGlobalEngine alias
in 32 requests. No proof of the old activation race being solved.
Keep TD-226 open. Do not equate delayed second gestures with that first
gesture. Receipts under /home/ubu/.cache/lay/development/td224-20261219-pjcQQWeN/native/tools-1219/seq/.

TD-244 on the same revision, executable e7729fc302570048. The two
named tests passed 2/2 on one worker (0.862 s). With 18 long neighbors
on 20 independent processes all three groups passed 20/20 (13.236,
13.671 and 12.988 s). The old failures occurred under a different order.
Next compare their actual original neighbors with the saved task order.
Receipt /home/ubu/.cache/lay/development/td224-20261219-pjcQQWeN/evidence/fresh244/.
Do not lengthen the runtime deadline or mark the stress failures fixed.

TD-243 Linux dictionary check, identical on T480 and Mini. Among lowercase
3-letter projections of the existing common Russian and short-function
word sets, the two English collisions in the host files are `ult` (bare
Hunspell entry only) and `tot` (inflected Hunspell and plain dictionary).
Other frequencies give control pairs such as `dbl` and `вид`. This is
evidence for a comparison, not a rule for responding to less common words.

TD-244 retained control. $X/order244.py fingerprint
0199ff2e336bc5969540d29e5e2ae4187a222d8022f343453311f13ae1ee034c
reuses the verified launcher and original 282 ordered identifiers, including
the two cases formerly failing at zero-based rows 27 and 86. Keep failures
with their private logs. On the final TD-224/225 candidate, compare the
standard isolated 186-controls on Firefox and 186-chromeb on Chrome to
the saved pre-change observations to check the scope of the common call.

### TD-224 and TD-225 · Firefox Plasma X11 XRDP · 2026-12-19

Private Mini, base 7ce61573, decision
[firefox-sealed-pair-cycle](../architecture/decisions/2026-12-19-firefox-sealed-pair-cycle.json).
The existing Space correction owns the sealed pair. A verified manual return
can alternate that pair only after observing the actual whole field,
including unchanged prefix, end caret and no selection. Only a pinned
Firefox X11 XRDP receipt can pass the nonempty intermediate prefix after
one authenticated Reset. A conflicting callback or repeated reset destroys
the repeat proof. The pending dispatch still blocks a second edit until
settlement. No learning is repeated by a replay. No new mutation authority,
transport, timeout, model or configuration change.

Private build 9a5e3a585a81d44e460d840f3c0e5db97bccdfb0dcdde7be86eefad058d55a6a.
Initial implementation 0/4 → 3/4. Both follow-up builds reached 4/4
through Space and three consecutive undo/redo/undo gestures. Last run
`td224-cycle-c224` checked both pairs with and without a preceding word,
preserving cursor, text and ru layout at all 16 observations. Space
median 13.33 ms, p95 and max 13.82 ms over four samples. Double Shift
median 40.50 ms, p95 and max 42.58 ms over twelve. The separate
`td186-firefoxb-c224` and `td186-context{,b}-c224` controls passed 8/8
and 2/2. Private driver checks the live field even where the generic trace
analyzer marks a row unknown. No user desktop, new installation, general
browser certification or publication.

Focused tests reproduced the mismatches and the unblocked gesture during
a pending selection. The final focused run includes a single and a double
Reset, third gesture, changed field, intervening selection, expired record,
withdrawn lease, missing origin and negative adjacent cases. Both groups
passed. Active-word 14/14. Mini check-gu31r2kq verified 3726 results,
3261 fresh and 465 reused. Evidence /home/ubu/.cache/lay/development/td224-20261219-pjcQQWeN/
under evidence and native. Static review TD-224 6→8/10 and TD-225 7→9/10,
followed by the extra tests and pending-dispatch fix.

TD-244. On Mini Rust executable 15b3bbe26a8f53e7 the exact original
282-test selection passed 282/282 on 20 workers in 15.726 s. The order
and group alone are not sufficient to reproduce the earlier scheduling
failures. The small repeated group also passed without source edits.
The original red logs remain evidence. No deadline, scheduler or production
code has been changed for this task.

Adjacent controls, 9a5e3a585a81. On the same Firefox profile DS05 and
held Shift passed. Three fixed TAB01/02/03 checks were blocked, showing
«проверить» instead of «проверка» as on the baseline. The independent
pre-existing «проверить» variant passed 3/3 including the following key.
Keep both totals. Chrome SPC03 preserved its existing 2/8, including
the refusal before delivery at pair_scope_missing. Checking the repeat
in Firefox gives no evidence that the first correction works in Chrome.
Private receipts td186-{controls,alt,chromeb}-cross224 under the same directory.

## 2026-12-19 · firefox-observed-replay-space-after-idle · preflight dc82f55d

TD-227 and the delayed second DS05 found investigating TD-226. In two stock Firefox controls on private KDE X11 XRDP a native replay has already completed and Reset has armed its receipt. A late first field callback is exactly the expected text and caret except for Firefox rendering the single new closing Space as NBSP. The 700 ms handoff expired before the callback. Same editor and action with short vs long pause on b58497f7b0f8 gives 4/4 vs 0/4. The independent TD-226 duplicate factory issue is not certified by these runs.

Classify only the first real full-field result of an already completed, identity-bound replay in the dedicated Firefox adapter. The ordinary Reset owner, not a queued command, must be current. Require proof the replay completed in time, an unmodified exact field prefix and body, one trailing separator, a live recipient and the complete unselected result with the caret at the end. Use the existing shared presentation owner and keep expiry, elapsed time checks for input and queued actions, freshness, Reset alignment, revocation, learning and text delivery unchanged. No deferred mutation or new owner. No hot keystroke I/O. Inspect a desktop client only on the rare matching closing-separator candidate. No GNOME, Chrome or other KDE path changes. Remove the narrow classification and observation call if the exact postcondition is not proved in the existing flow.

Isolated tests before/after with complete replay, expiry before vs after completion, foreign prefix, selection, stale origin, displaced caret, incomplete replay and different client. Re-run existing negative cases for stale replies. Compare 227-delay, 227-wire and 226-wire with paired button timing and actual text, active-word and affected Rust checks. Release gates and the full window matrix remain separate. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-firefox-observed-replay-space-after-idle.json`.

TD-227 fixture calibration. The first test with partial_replay(true,3) failed before and after the deadline. The diagnostic confirmed source_token absent, without completed Reset or boundary source. It is an essential negative control only. Include context_admission/adapter/tests/late_native_replay_refresh.rs for the existing td121 inherited closed-word setup with a real source token and matched callbacks. Establish an on-time positive first. Do not repair the missing-source case or broaden the rule based on unproved input. This additional path contains tests only.

TD-227 red_closed. With the inherited context the quick control passed and the late control failed. At the late full callback a live reset and same paired proof had all eight native presses, a source token and exact recorded external prefix. The ordinary Reset did not carry a completion timestamp. Save the original completed replay deadline as inert metadata only on the matching completed Reset, before expiry. Add the field with None in the two native cursor constructors in window_interaction/native_cursor_observation.rs. No change to cursor behavior. An expired-before-Reset control must remain denied. An actual full result can only confirm the authenticated pending observation. No extension of any UInput or callback authority.

TD-227 compilation exposed a private boundary. Share only the visibility of the existing stock_pair_client predicate with the sibling Firefox presentation module in kde/firefox/boundary_return.rs. Reuse its exact exclusions for private, terminal, native and non-KDE fields. No predicate or previous caller change.

TD-227 on dc82f55d · Mini /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td227. In closed.log the real short and late controls passed but removing the shared receipt was accepted by the ordinary typed-Space path. Keep the candidate probe independent of the missing proof and consume the contradictory Reset on validation failure. Final lost.log passed 6/6 including the short and late controls and negatives for either lost receipt, missing source on both copies, a foreign prefix and an expired original. No new gesture or edit was enabled by a late response. Native window results are pending.

### TD-226 and TD-186 · distinguish delivery from missing evidence
Mini private XRDP at /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/seq, original diagnostics only.
On dc82f55d fixture td226-collision-contrast227 (inputs manifest 55f784ddc26887652e33901b6fbe39fa681d75cc0f21f363bc8dcae6f1900f92) observed 8/8 without duplicate activation. To isolate the first-gesture refusal, use 226-double, the same private bus plus one more request for the identical RU engine while Firefox's Space correction activates it. Inspect the actual factory sequence, transfers, first SSI, decoder and first gesture. A second request is not evidence of two activations. Never retain a token after an intervening input, focus change, field observation or a real second transfer with another alias. The production listener and users' profiles remain untouched.

On td186-chromeb-cross224 (inputs manifest d1648f2b593b4e43f6a73f5160ccac1edf336991cc8b00c0a771e888397a74f9) the six failing Chrome rows have no witness at preedit_start_capture, before pair_scope_missing. Two control traces were unclassified by the analyzer. Chrome advertises 9, so no client surrounding-text support. The second word is still preedit. Compare actual DOM and the same private focused AT-SPI field after first Space, at first letter, with full composition, and after final Space. Reuse 186-chrome and 221-read in 186-read. No inferred text, per-letter production reads or changes to delivery. Compare with TD-227's exact private artifact if it passes the affected suite, preserving its inputs.sha256 per actor. No client acceptance implied.

### TD-220 follow-through / TD-191 · isolate the retype decision
Chrome text on the private Plasma X11 XRDP session. Source dc82f55d with TD-227 scope, 728177eae2c44e02f640f7a1b20df8fb93f13ae7bb352c03f6a7e3be380d2b37, in /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td227/a/artifacts. The original 220-pair-split220 report classified 1/1 with an unknown trace label and 177-near-a220 had 3/6 and three unknowns. Read original per-step field, cursor and decoder witnesses. The repeat refusal at rank might follow the first rejected replacement, a second gesture, or a fresh input regardless of the gesture. Run 191-accept, 191-undo and 191-redo with identical original profile, same checked input and decoder, zero, one and two gestures after the first correction, respectively. Then clear only the same private text field and retype once, followed by one gesture if the correction occurred. Keep actual outcomes even when opting out after a manual rejection is intended. Each native run records and checks its own inputs.sha256. Do not infer cross-profile learning or change user data.

TD-227 A source review 7/10, notes from review227 archived here. Test the combination of a missing shared proof and a failed Firefox window check, and a first foreign prefix with a zero-width right sentinel followed by an otherwise exact full result. The ordinary receipt may advance armed_revision for intermediate observations. The late permission must remain tied to the first callback only, independently of the current Reset revision. Keep both negative tests in the existing replay fixture; no timeout increase.

TD-227 A · full source 3726/3726 fresh, active 14/14 and replay 6/6. Compare outputs at /home/ubu/.cache/lay/development/td227-20261219-UUrFeP2R/native/tools-1219/seq/td{227-delay,227-wire,226-wire,224-cycle}-a227.{fields,json}. The original controlled comparison advanced from 4/8 to 6/8 with one refusal and one blocked post-clear setup. Both DS05 long delays passed. TAB02 iframe-rich recovered its second gesture before a post-clear native geometry block. In row 7 a different trigger preceded the delayed second gesture. At serial 2247 Firefox Reset after all eight letters but before final Space. At 2249 the client reported the erased prefix with trailing NBSP. The eight-character source was rejected against this seven-character prefix, then Reset 2252 had no valid callback stamp. At 2258 no predecessor was available. Treat separately from the fresh complete response after a settled replay. Additional 227-wire 2/2, 226-wire 12/12, 224-cycle 4/4 (four unknown automated trace labels). No acceptance claim. Both review findings reproduced in review-red.log and review-second.log. Bind the first eligible revision at Reset and prohibit rewriting delivered Space as typed Space after missing proof even if focus identification fails. No extra input, wait or mutation.

TD-220/191, 226, 186 · independent diagnostics on A. Same directory, td{191-accept,191-undo,191-redo,226-double,186-read}-split227. Each retains the diagnostic-only warning. The three original DS04 correction trials all passed with terminal decoder probes. At retype only accept passed (one unknown trace), after both undo and undo plus redo retype was declined at rank. User rejection protection is expected for undo alone. Do not count manual repeat as another learning episode. Follow the initial rejection to its owner in committed_tail.rs, atomic.rs, typing_cpu/runtime.rs and nanda_wave/usage_prior.rs. In 226-double both extra SetGlobalEngine requests that created two consecutive RU engines in 0.6 ms or less failed at bridge_admission, and both without consecutive creates passed. This reproduces the symptom but only one intermediate transfer reached installation in each failure. Distinguish from the original two granted transfers. In 186-read two unchanged controls passed (both trace labels unknown), four corrections refused. READ186 shows the active Chrome text field, exact caret and no selection over the full typed pair during composition and after commit, even though capability 9 provides no IBus surrounding text. Investigate reuse of exact verified documents only. No fallback or installer changes.

TD-227 review follow-up on dc82f55d · isolated part of a previous replay can make Firefox move the provisional successor revision. The two negative cases failed in review-red.log (foreign_sentinel) and review-second.log (lost_unverified_window) on Mini. The original observation revision is now bound with the cutoff and a missing completed pair prevents a typed-Space fallback on this tagged Reset. review-green.log passed. Evidence /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td227; A matched 24/26 diagnostic cases including 1 FAIL in a prior erasure and 1 BLOCKED on post-clear geometry, both retained. B must preserve the early and late full-field controls and original previously failing comparison in the same four actors. No authority extension.

TD-220 → TD-191 · compare final intent on a writable private model profile. The split227 inputs used the original read-only reference, and therefore do not prove a persisted event. In the 191-redo trace the first turn and the second turn both completed, two field results matched and a third key cleared the repeat slot. Yet committed_tail.rs::undo_recorded_ime_autocorrect publishes the rejection on the first dispatched inverse and skips later repetitions. atomic.rs::record_system_revert_evidence → TypingCpu::record_reverted_system_apply → usage_prior::record_typing_memory_episode_if_enabled is upstream of the next word. An initial refusal may be intentional. The final choice must be measured independently.
Run 191-writeaccept, 191-writeundo, 191-writeredo and 191-writethird under 191-rwchrome.template with the same checked 191-write-sandbox, V9 and V90. Preserve private launcher and identity checks. Before every trial verify an empty writable private usage journal. For 0/2 expect the next correction followed by a single exact inverse, for 1/3 expect the manually restored original on the next entry. Compare before retyping and after it. Count distinct rejection episodes, do not use initial undo/redo as a second reinforcement. Never alter installed learning data. Pending private candidate B, exact worker inputs and binary digests in each refresh-td191-write*-baseline191.inputs.sha256.

TD-227 B · 3726/3726 fresh, review 10/10 for both fixes. Private e736e7044eb2, 25/26. The original seed 227-delay row 8 failed in iframe-rich at the second gesture. The isolated IBus capture contains Reset 2656, a full prior surface 2657 with the original word and only its trailing separator deleted (15/15), and exact complete 2662 after 1012 ms (16/16). No second activation, intervention or foreign sentinel. Keep the immutable original revision and prove only that one exact first delete using the existing paired replay prior proof, same preceding text, no selection and end caret. The observed prior surface alone must never confirm anything. Reject any other intermediate text and more than one skipped revision. Pin both the clean and hostile variants before revisiting the same four actors. TD-219's different late erasure at 2249 in A is not a partial proof of this case.

TD-220 → TD-191 on the 191-write* controls above. All four initial corrections and all 6 requested gestures were exact and the private decoder was confirmed. Retype passed after 0, 1, 3 gestures. With 2 gestures the actual field was «дом првиет » despite confirmed re-acceptance. The original alias is not involved. On the first private field before retyping there were 0, 1, 1, 1 rejected_candidate/reverted events respectively. In all three rejects the initial accepted_fix had outcome censored. Do not equate undo of a manual repeat with another rejection of an independent automatic edit. This supports a bounded learning-only change to the already confirmed Chrome spelling record. A single observed rejection must remain one rejection. No gate, detector or delivery change. Evidence /home/ubu/.cache/lay/development/td227-20261219-UUrFeP2R/native/tools-1219/seq/td191-write*-baseline191.* (three original PASS trace labels unknown; separate witness TD191-EP in raw logs).

TD-227 C · same marked Reset. prior-red.log declined the exact prior field after deleting the former separator. prior-green.log confirms one and only one such intervening observation, using the original revision, the observed earlier field, the existing prior replay proof and exact full final result. A different prefix, second echo, shortened prior word, selected text, absent paired proof and zero-width sentinel all remain ineligible. Scope unchanged. Verify with all B series, including raw timing and endpoint text.

### TD-227 C · Firefox on Plasma X11 XRDP
Private build aa449dc113bf676bf610b3b2d328c960ca8f7982ec87a02df6780a54f8ea50b5, baseline dc82f55d. Independently checked B's two review issues at 10/10 after 7/10, then added the separate exact-first-delete case from B with its own red/green test. The final Mini affected scope passed 3726 fresh, 0 reused. Focused replay 6/6, active-word 14/14. Native development counts 8/8 on 227-delay (before 4/8), 2/2 on 227-wire, 12/12 on 226-wire, 4/4 on 224-cycle. Results /home/ubu/.cache/lay/development/td227-20261219-UUrFeP2R/native/tools-1219/seq/td{227-delay,227-wire,226-wire,224-cycle}-c227.{json,fields} with original input manifests. All reports are diagnostic only. The four pair control trace labels were unknown. The first comparison measured 24 matched Double Shift steps, median 93.87 ms and nearest-rank p95 101.80 ms. The full 16-character delayed field arrived after 1004–1020 ms in the comparison. The specific 15→16 sequence after one Reset is proven by the deterministic test and B's failure capture. It did not recur on C. Separate partial erasure in A reopens TD-219. The deliberately duplicated engine issue TD-226 was not exercised by 226-wire. No runtime authority, installation, user data or release change.

## 2026-12-19 · chrome-repeated-spelling-final-feedback · preflight 28158270

TD-220 follow-through / TD-191 on the private Plasma X11 XRDP Chrome text field. On the baseline writeredo actor with the same validated V9 and V90 models, two manual gestures return the correction exactly. Before retype the journal still has the same one reverted replacement as the one-gesture control. The next fresh entry with the same prefix is declined at rank. The first inverse in committed_tail.rs reports rejection before any decision about the confirmed Chrome repeat slot. A confirmed repeat swaps that slot, but currently cannot change the prior rejection. The recorded result lives in the existing native Chrome lease in kde/correction_return.rs. The common atomic.rs learning entry then publishes a single typed event. The following candidate ranking is downstream.

Restrict the decision to one automatic same-layout spelling inverse using the existing closed Chrome binding and confirmed return slot. Carry the last choice in the existing Chrome receipt and settle only the final proven rejection on the next ordinary input that retires the slot. The next key must still clear it. A reaccepted spelling, loss of confirmation, changed ownership, expiry or privacy must produce no extra negative event. No extra reads, detector, undo slot, event type, re-ranking rule or write route. Preserve the existing automatic correction, verifier, scope, Space and Double Shift execution, layout projections, paired actions, terminal, Firefox, GNOME, atomic and Backspace behavior. Revert only this change if an isolated supported control regresses.

Source controls for one and two gestures, confirmed scope, changed owner and privacy. Verify initial corrections, retyped words, selection, cursor, decoder and count of private rejection events for 0…3 gestures and one-word/shorter variants. Check active-word and affected tests before native build. Preserve the combined comparison (search is TD-221). Evidence, actual versions and receipts in the owning experiment log. Check unchanged non-Chrome owners without running an unrelated release matrix. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-chrome-repeated-spelling-final-feedback.json`.

TD-220 + TD-191 · originals in /home/ubu/.cache/lay/development/td227-20261219-UUrFeP2R/native/{td191-baseline191.txt,tools-1219/seq/td191-write*-baseline191.*} on e736e7044eb2. Three PASS trace labels unknown. Compare the same 0…3 private writable actors after this change. Before the edit use 191-writefirst and 191-writeother on the unchanged closed Chrome route in 28158270, isolated build aa449dc113bf. These controls distinguish the original prefixed six-letter transposition from a first word and a shorter input after another prefix. Same 191-write-sandbox, L1.1 V9, L2 V90, private keyboard and config pinned by the per-run manifests. No application launch settings or installation edits.

### TD-220 and TD-191 · retype controls before native candidate A

At 28158270 the isolated active-word component passed 14/14. On the earlier TD-227 B IME e736e7044eb2 the unchanged four-script writable run returned 3/4. The number of reverted replacement records before retyping was 0, 1, 1, 1 after zero through three gestures. Two additional controls on the TD-227 C baseline aa449dc113bf returned 0/2. With no prefix the second acceptance again left a refusal. With the shorter omission after a different prefix the initial auto-correction itself failed before a gesture. This is separate ranking evidence. Keep it in the denominator. The first six targeted source controls passed, then the fixture gained an explicit event count, text orientation, second retirement and owner change. Pending aggregate, binary and native results. No change in edit authority. Receipts under /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native, including td191-baseline191.txt and tools-1219/seq/td191-write*-sibling191.fields.

TD-220 comparison. The four baseline191 reports have the earlier TD-227 B binary. C also changed the Firefox guard at window_interaction/observation.rs. Keep those reports and run the relevant one-gesture control and the failing reaccepted word on the exact unmodified C before attributing the difference. Compare first-stage events, full field and subsequent input with candidate A. For the shorter-word failure, 191-writemine (7771c84de0bb) and 191-writeshort (31d822455fb2) keep one of the original inputs at a time. Same isolated 191-write-sandbox, V9 and V90. Determine whether initial ranking follows the prefix or the missing letter. This comparison does not authorize changing rank.

### TD-220 candidate A · exact owner and revocation

A compiled IME 73a207028fd4 on the isolated Mini. Changed gate 3726/3726 fresh, focused 6/6 and active 14/14. Mini Plasma XRDP check31 derivatives, input manifests in /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native. Exact unmodified aa449dc113bf confirms the late rejection after two gestures and the correct one-gesture control, 1/2 (exactc191). A passes both. A reports 4/4 writable repeated spelling, first word 1/1, other omission 0/1 before the first gesture, 4/6 combined profile with two remaining search errors, three isolated spelling controls and three Firefox rows passed. Counts in validated-a191.json total 15/18, including 3/3 Firefox. Before retype the original four A profiles have 0,1,0,1 rejected replacements. Eight successful primary gestures median 55.12 ms, p95 and max 55.90 ms. Each actor retained the original diagnostic-only verdict. See the trace warnings there. No acceptance or installation.

First independent review 7/10. Check a late key after word revocation with the same tail, epoch, focus and lease, and a delayed input cleanup from a previous owner against a real confirmed Chrome receipt on the shared store. The first is a new risk when both native handles are absent. The second predates this change. C08 forbids deleting the new owner's receipt. In the already declared committed_tail.rs, tail_memory.rs, kde/correction_return.rs and kde/native_document/tests.rs, restrict this next-key retirement to a current owner for that Chrome receipt and validate live word scope before feedback. No change to ordinary cleanup of other receipts, focus or eligibility for edits. Require both controls to fail before the fix. Roll back within the same five-file scope on a different client regression.

RED on A, both controls. In redowner.log the real revoked word produced an event and the previous engine removed the confirmed current receipt. B calls the existing context_word_is_known() (live scope and revalidated admission) at settlement, and checks active path and generation for this receipt under the same lock before next-key cleanup. Plain cleanup, Backspace and incompatible receipts retain their existing handling. Test disclosure and evidence tracked in /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/evidence. Repeat the A scenarios on these bytes plus the two previously declared prefix/omission controls.

### TD-220 · ordinary typing guards and TD-221 contrast

If B passes the source gate, check the unchanged physical gesture path on the same IME via the private Plasma XRDP compiler worker. Standard baseline in Chrome only for the affected native spelling slot. Keep 60 cells and 120 independent roundtrip/rapid-five trials for normal, private and fullscreen. Use 220-matrixnormal 4d23576bbe56, 220-matrixprivate b85304e385c6 and 220-matrixfullscreen cec3e555e022. Only mode and manifest differ from 191-writeredo with the private V9/V90 writer. Verify every intermediate state, control letter and exact focus. Keep incomplete coverage and release acceptance separate. No input through live user devices.

TD-221, same Mini diagnostic engine. The archived 221-read and 221-events reports each retain 2/6 and two unknown labels. The earliest divergence is the native character count falling behind the actual end cursor in the second search term. The ordinary text control receives both. In [Chromium's Linux accessibility implementation](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/ui/accessibility/platform/ax_platform_node_auralinux.cc) text and count both consult the hypertext view, while caret has a distinct accessor. That upstream implementation is context, not a version match. Compare 221-read in the normal profile with the exact same actor forcing the [complete accessibility mode](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/accessibility_switches.cc) at process startup in a disposable namespace only (221-allax 7a12c728170a, launch argument asserted on the owned PID). This distinguishes a delayed renderer accessibility activation from stale output in complete mode. Compare raw text, count and caret before the gestures. Never use an experimental browser flag to qualify a normal user installation or to force a write. No change to production startup, IME delivery, field recognition, or either desktop.

TD-221 setup. On B 695b4d2a2a1f, 221-read in contrast221 returned 3/6. In 221-allax the PID and executable were confirmed but the single NUL-delimited argument check failed before row one (0/6 exercised). Retain failure as unusable evidence. Check exact argument tokens after flattening process-title whitespace and NUL separators on that same isolated browser via 221-axflags ead24d3544aa with lengths, delimiter count and matching switches. Do not treat a mere requested switch as an observed change.

Chrome process title 281 bytes, 1 NUL in the owned session. Confirmed the exact option from the isolated process. With forced complete mode 221-axflags shows 3/6 again. Both have three text passes and three search failures before the first gesture takes effect, respectively 11/12, 11/16, 10/11 count and caret. This rejects the startup mode alone as a remedy. One early DS05 read in normal mode became current during observation, with no stable guarantee on the next trial. Do not retry on timing alone. Apply the same exact token check for incognito in the standard matrix via 220-matrixincognito f2889acd6ba2. Normal and fullscreen remain unchanged. No experimental mode flag in these three actors.

TD-221 · passive point observation. Both 221-read and 221-axflags on 695b4d2a2a1f exposed the second search field with a short AT-SPI string, never a sufficient edit proof. The Chromium [Linux component](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/ax_platform_node_auralinux.cc) and [browser implementation](https://chromium.googlesource.com/chromium/src/+/main/ui/accessibility/platform/browser_accessibility.cc) connect accessible-at-point to a cached asynchronous hit test. Check whether a read at the already authenticated search field centre makes an exact result observable within the pre-existing 80 ms. Private 221-hit e2589c684fc6, identical driver and controls as 221-read, sample times 0/10/26/54 ms, no pointer movement or input to address freshness. A hit identity, equal cursor or past user text alone cannot qualify. Do not retry if no fresh text.

TD-221 · first point evidence. Same IME B with 221-hit e2589c684fc6. The read-only centre of each confirmed search field resolved to that same accessible 6/6. GetText returned the complete actual text at the first sample in 1.1–3.8 ms. Search passed DS05, TAB02 and DS04, while the subsequent ordinary text spelling trial was already refused before the gesture. Overall 5/6. Separate the single request from the sampling delay and GetExtents. Compare 221-bounds with the same four samples and one extra GetExtents instead of GetAccessibleAtPoint, and 221-point with one immediate sample only. Same B, RID controls221, raw transcripts and stages under /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native. This is diagnostic evidence. No extra production action or timing change.

### TD-220 B · Chrome confirmed spelling choices

Source 28158270 plus the five files in 2026-12-19-chrome-repeated-spelling-final-feedback.json. Mini, release-profile IME 695b4d2a2a1fd23c2ad334b009d9eb91388a15f0e7f256c6c42283e6cd972ee3. Both previously failing isolated ownership cases pass. Review of the two corrections 9.5/10. Active 14/14, focused 6/6, changed 3726/3726 fresh, canon, graph and scope passed. Private testing only. No new input rights, no installation or publication.

- See /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native/validated-b191.json. Chrome text on the private writable V9/V90 profiles, original «дом првиет » with zero, one, two or three gestures 4/4. Rejections before retype 0,1,0,1 against the earlier 0,1,1,1. A separate exact baseline confirmed the one and two gesture difference. On the first word and after «мой » reacceptance also passed. All eight timed main gestures median 54.78, p95 and max 55.67 ms. All eight timed main Space decisions median 42.05, p95 and max 42.40 ms.
- The other two writable profiles «дом привт » and «мой привт » stopped at full_no_apply/rank before any gesture (td191-writeshort-b191 events 246–247 and td191-writeother-b191 events 243–244). Preserve in TD-187. No inferred missing-letter fix. The distinct earlier model control td220-other-b191 passed. Across both browsers 16/20 cases, Chrome 13/17 and Firefox 3/3 including three private isolated Chrome spelling controls and the combined Chrome DS16/04/05 comparison 4/6, previously 3/6. Both remaining combined failures are search. Do not treat a retype control after a deliberate single rejection as an independent clean initial correction.
- Separate Chrome normal, private, fullscreen matrix on the same IME. The 60 cells each exercised roundtrip and rapid-five, 120/120 passed with 180 physical key decoder checks and 300 intermediate burst targets. Cadence in ms 45 hold, 70 between taps, 36 after release, 120 between gestures. Ordinary 120 samples median 47.14, p95 63.79, max 84.39 ms. Rapid 300 samples median 23.45, p95 49.64, max 70.67 ms. Diagnostic X11 XRDP keyboard and DOM clock observations, separate from physical acceptance. Profiles and exact inputs in summary-matrix191.json and td220-matrix*-matrix191.fields. Per-row native trace missing for all 120 successful rows (actor exports QA-EVENTS for failures only). The comparison proves field and decoder observations. It does not certify trace attribution, the other desktop, a release or every typo.

TD-221 B contrast, stage evidence in /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native/td221-stages. Reading only bounds for the same interval (221-bounds 56021077d8c7) passed 3/6, search 0/3. A single GetAccessibleAtPoint and immediate sample (221-point 2752b42d7e1f) passed 5/6 including search 3/3. All six point results identified the current field. The first GetText already had the exact value at 0.9–3.0 ms in the immediate group, although the initial count still lagged in four readings. The previous missing Tab suffix and corrected spelling now appeared. In both point actors the final text-field spelling setup was refused after a deliberate single search rejection in this profile. Preserve that comparison, separate each profile for the next gate. Next, scope a single same-field passive lookup after a short count on the existing authenticated Chrome search observation only. Read and verify the whole live document and ownership afresh. Do not extend the existing budget or give the point result edit authority.

## 2026-12-19 · chrome-search-manual-observation · preflight e79de2e6

TD-221 with TD-177 and search DS04. On e79de2e6, isolated release IME 695b4d2a2a1f, 221-read and 221-axflags are each 3/6. Search rejects all three authorized commands at native_document_shape before editing. The cursor is ahead of the count in Chrome XRDP and the normal field text can lag for seconds. Querying the same element at its screen centre refreshed six full real strings in 0.9 to 3 ms in 221-point, 5/6 overall and 3/3 in search. Dimensions alone failed all three in search. See /home/ubu/.cache/lay/development/td191return-20261219-B7SNMFwK/native/td221-stages. Repeated typed rejections within one shared profile can affect the final scoring case, so use fresh profiles too.

Only the existing closed manual Chrome source observation on Plasma X11 XRDP can request a point read. A short coherent count before a later bounded caret, no selection and the focused editable HTML input of type search are mandatory. Ask once at the centre of its checked screen bounds. Require the exact same peer and path. Revalidate focus and privacy and read the complete actual document again within the original deadline. Preserve final field, token, snapshot, range and executor checks. On any mismatch do not infer missing text. No change to key handling, other clients, GNOME, delivery, learning, settings or timing. Remove the special read when the client provides coherent text. Rollback limited to this scoped change.

Private D-Bus tests for exact result and rejection of a stale read, moving field, changing privacy, selection, stale caret, bad hit, bounds and non-search controls plus previous read guards. Check active-word and affected sources. Use the same unassisted real Chrome search and ordinary text controls including TAB01/02, DS04/05, DS16 and decoder. Verify latency and first stage. No runtime authority change. Compare intentionally repeated profiles separately. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-chrome-search-manual-observation.json`.

TD-221 · The private bus regression failed before the point query (red.log).
The first implementation passed 11/11 source checks (first.log). After narrowing
the request type, repeat the affected dev gate and use unassisted Chrome search
and text actors with original order, independent spelling, omission, wrong layout
and Tab cases plus Firefox controls. Preserve original failures including any
subsequent refusal at Space. Receipts under /home/ubu/.cache/lay/development/td221-20261219-OGUyEgUy.
No installed runtime or write authority changed.

TD-221 · a-changed.log stopped before the client build. The new entry was
registered but the two aggregate counters still described the prior set.
Recounted lane and isolation from all rows. Kept the regression, thresholds
and all previous entries. Reuse 14 active and 11 focused tests and graph
from a, with unchanged Rust. Rerun manifest self-check in the affected gate.

TD-221 · b-changed.log. Discovery confirmed exactly 3,691 correctness,
36 package, 11 performance and 46 ignored tests. The empty known failure ledger
required its manifest SHA-256 to follow the new entry. Declared this paired
metadata path and updated the hash only, retaining zero allowed failures.

### TD-221 C · limit a repeated read to the same search input

e79de2e6 plus the first implementation, IME 73b29254e4ef. Changed scope
3,727 fresh, no known failures. The original Chrome 177-near-c221 went from
4/6 to 5/6. Search is 3/3 including DS04 and DS05, and 221-spell is 1/1.
Row 5 of the original shared session changes at Space before Shift. Its
QA-EVENTS record 359 reports full_no_apply, rank. Reverse field order and
split sessions to distinguish manual rejection from a per-field refusal.
Keep both raw scores. Receipts under /home/ubu/.cache/lay/development/td221-20261219-OGUyEgUy/native.

Independent review 9/10. Use the existing count-change fixture after the point
query. A field can stop being search between reads. Require the exact field and
type on the resample too. Check one coherent retry, persistent drift, changed
role, changed field and private field. Keep the final identity check, one point
query, read limit, eligibility and original timeout. Same source scope.

TD-221 · C/177 reached 14/14 including both spellings of the Tab
sequence (8/14 baseline). Unassisted Chrome search 18/18 with 35 decoder
probes, ordinary text 7/8 and Firefox 3/3 in c221. Miss is the pre-gesture
decision noted above. Shift in search, 53 samples, median 55.44 ms and p95
72.65 ms. Original rows retained, success rows do not contain individual
QA-EVENTS. The new retry_type test then failed against C (red_retry.log).
D rechecks focus and search type before both bounded reads after a hit.
One point request, same deadline, never repeat a third read or guess a value.

### TD-221 D and TD-177 · verified Chrome search reads

Mini private Plasma X11 XRDP. Base e79de2e6 plus this change.
IME a0942353d2ec88306297492f1ea68535746a8bc5968f703317920f2e1285af07.
Evidence /home/ubu/.cache/lay/development/td221-20261219-OGUyEgUy/evidence and /home/ubu/.cache/lay/development/td221-20261219-OGUyEgUy/native
(validated-d221.json, validated-pair221.json, audit-d221.json, audit-pair221.json,
refusals.json, tools-1219/seq/td*-{d221,pair221}.{fields,json} and input hashes).
Active word 14/14, focused 11/11, development 3,727 fresh, zero reused.
The second static review accepted the retry after its failing test, 10/10.
Native tests use the stock isolated xrdpKeyboard test driver. All retain the
original field verdicts. Successful rows lack individual QA-EVENTS traces.
No edits to writes, selection, timing, correction, user data or installation.

- Tab on first and second words, td177-d221, 14/14 after 8/14 at baseline. Both
  the round trip and a separate forward flip checked the next key. Search DS05
  after a Latin prefix and DS04 after a spelling correction now reach both
  gestures. Another typo and the adjacent plain field were exercised. An
  independent recheck verified actual and raw text, active field focus,
  caret, no selection, each probe and the corresponding desktop group.
- Functional d221 and pair221 combined. Chrome 42/44, Firefox 3/3,
  no blocked or missing rows. There were 84 decoder probes in successful rows.
  Chrome search latency from release to the observed target in successful rows,
  ms median / nearest-rank p95. Double Shift 55.29 / 72.98 (78 transitions),
  Tab 12.59 / 13.09 (24). For the ordinary Chrome text field Double Shift was
  48.61 / 56.45 (48). No physical keyboard timing claim.
- The two original failures are both DS04 before the gesture. In 177-near
  (search first) text failed at row 5. In 221-swap (text first) search failed
  at row 5. Both are rank at Space, with zero manual calls. Each prior field
  ended in an intentional rejection. Independent sessions 221-text and
  221-search each passed 3/3. Reaccepting at the end of DS04 in the original
  order, 221-reaccept, passed 6/6. Do not mask the refusal or override learning.
  Future DS04 field comparisons must use independent private state or end
  the previous case by reaccepting, with the shared refusal sequence retained
  as a separate feedback check under TD-191. This does not certify Backspace
  or prove persistent storage. Count TD-221 and TD-177 as one product cause.

TD-221 D · Same IME, separate private Plasma X11 XRDP Chrome matrix
(summary-matrix221.json and td220-matrix{normal,incognito,fullscreen}-matrix221
field and diagnostic files). Ten fields, active and closed states, roundtrip
and rapid five, 40/40 in each of the three modes. All 120/120 scenarios,
60/60 conditions, 180 decoder checks and 300 intermediate burst targets.
Release to sampled target, ms median / nearest-rank p95, 47.76 / 57.89 for
120 ordinary transitions, 21.98 / 49.38 for 300 rapid transitions.
Original diagnostics preserve UNKNOWN_TRACE_ROWS=40 per mode. Field, focus
and decoder evidence only, no successful-row internal trace or human keyboard
acceptance. Final D functional plus matrix totals 165/167, including both
rank refusals above. No new Firefox integration, no install or release.

## 2026-12-19 · firefox-erased-prefix-with-source · preflight b65c0567

TD-219 reopened. Private Plasma XRDP Firefox rich text, caps 41, td227-delay-a227 row 7. Original inputs and analyzer /home/ubu/.cache/lay/development/td227-20261219-UUrFeP2R/native. TAB02 confirmed, first flip emitted, second gesture kept Latin. After 9 deletes and 2, 5, 8 replacement presses, client snapshots contain 14, 13, 7 characters. Reset 2247 is armed. The last callback is rejected as surrounding_receipt_mismatch (lines 1083 and 1084) before Key 2250 and Reset 2252. The stock zero-source proof tested partial replacement, but the handed-off source token currently requires completed presses while the last separator is still in flight. Inspect this contradiction against the real inherited replay on b65c0567. No assumption that every Reset failure has this cause.

Limit the adjustment to the existing inert delayed erasure check in the KDE Firefox adapter, with the original context admission, verified contiguous presses, same local/shared scope, prior shortened source, exact prefix plus one reflowed separator and no edit rights. A partial reply cannot acknowledge the completed word. Do not relax completed receipts, final surface or client checks, expiry, reset or delivery. Restore the completion requirement here if the client supplies complete receipts before the last press. Retain all other clients, GNOME, Shift/Tab, layout and writers unchanged.

Add the inherited-source case to the existing registration. Require failure before the change, no early acknowledgement or manual authority, and success only on final receipt. Include lost provenance, incorrect boundary or field, selection and incomplete controls. Check neighboring Firefox cases and the original delayed XRDP actor on the isolated Mini. Existing scope test and active word before change, then focused and affected scope, review, native checks. Report reproducibility separately. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-firefox-erased-prefix-with-source.json`.

### TD-219 · transferred replay with the closing space still pending

TD227-delay-a227 row 7. Analyzer retained 6/8 with one refusal and one setup
block. The earlier exact rejection is line 1084. Reset 2252 is downstream.
The original test setup used a real desktop filter without an XRDP session
(red.log and red_meta.log). Repeat using the same Firefox foreground fact
as the existing stock test. Receipt red_receipt.log fails on the old check
at retaining a partial result. The authenticated source, local and shared
scope and progress exist, but the replay is not complete. partial.log then
passed by requiring completed presses only outside the exact erased boundary
for a closed word. The unchanged separate completion branch still requires
a verified count, current buffer, lease and deadline for a partial replay.
There is no edit or new acknowledgement at this stage.

Eight targeted checks passed including wrong prefix, selection, foreign client,
lost paired scope, a manual request before the last press, a contradictory final
word and an exact final word with the confirmed second manual operation.
See probes.log, unchanged Rust since the targeted test. Check private Plasma
XRDP Firefox, same 227-delay at two speeds, 227-wire, ordinary 219-rich, 226-wire
and the 224-cycle controls. All actor inputs and final fields retained.
The actual delayed interleaving must be distinguished from overall client PASS.
No change to the shared input handler or delivery.

TD-219 A · review control. After retaining the inert prefix, send a second
ordinary surrounding update with a matching suffix but no closing separator
before the last pending press. Check both the correct and an unrelated prefix.
The original early manual case did not exercise this ordering. No manual
authority or mutation may come from this second partial update.

## 2026-12-19 · firefox-erased-prefix-rereceipt · preflight b65c0567

TD-219 B, separate integration step for the same KDE Firefox Double Shift after Tab. See 2026-12-19-firefox-erased-prefix-with-source.json. A verified 32/32 private actor rows on a7b2b607738a, but the independent review identified an uncovered sequence. Before the closing Space, Firefox can follow an erased second word with an ordinary snapshot ending in the partially emitted suffix. In next_ssi.log that admitted a different external prefix. next_effect.log confirmed Ok((3,false)) delegation in the private engine test. That is not evidence that a real display changed. The KDE-only classifier can decide to retain the progression but cannot control pending.armed_revision. Advancing that revision in window_interaction/observation.rs allows a second ordinary suffix observation to confirm an unfinished word. No publication or installation of A.

Restrict the shared change to keeping the existing receipt unconfirmed on the already identified Firefox interim erasure of a handed-off closed word. The KDE adapter decides whether finishing key presses and a fresh Reset are still required. Consume the one observation without arming another ordinary suffix. Preserve exact final observation, mandatory original admission and all other observation classes, clients, timeouts, feedback, key detection and delivery.

Record denial of the early manual operation after a second SSI with the same or foreign prefix, lack of direct output, and a valid second operation only following the closing Space and complete matching field. Check the original actor, adjacent cases, full affected source and standard Firefox matrix on the private worker. Record successful rows separately from proof of the event order. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-firefox-erased-prefix-rereceipt.json`.

TD-219 B · The first bounded attempt skipped advancing the observation
revision. It blocked both premature attempts (effect_b.log), but through.log
showed that a legitimate intermediate reading "привет фис" before the closing
Space also revoked the paired replay. Reject this version. At the original
erasure, retire the pending ordinary Reset candidate entirely. Require the exact
same authenticated in-flight replay to survive and no usable suffix candidate.
The independent post-Space Reset must prove the whole field. Check both early
manual attempts, legitimate intermediate then final, contradictory final,
lost proof, selection, foreign prefix and the different-client control.

TD-219 · spend.log. The same interruption between the last letter
and closing Space now refuses immediate delegation, with or without a matching
second snapshot. The final exact field still permits the second operation,
including after a legitimate intermediate snapshot. The earlier red outcome
and the rejected intermediate variant are retained. Rerun the affected scope,
the same five XRDP actors and the ten-field Firefox protocol.

### TD-219 B and TD-227 follow-up on Plasma X11

19 December 2026, b65c0567, private XRDP Firefox on Mini. Build B IME
7602b1e807358817552738a52157dd6f5bed2e28f106e8fbe2acf10911ad63ef.
The active-word slice passed 14/14 and the replay slice passed 8/8.
The affected development gate ran 3727 fresh, 0 reused, all passed.
Review 6/10 on A found the premature second surrounding update. Review
9.5/10 on B reviewed the retained source, early denial and exact final
confirmation. All three source files match the worker manifest. A's clean
32/32 did not cover the unsafe sequence. It is not the selected build.

Private Firefox diagnostic on B, 29 PASS, 2 FAIL, 1 BLOCKED, 0 untested.
Two TAB02 controls passed, six repeated rich-editor cases passed and four
paired correction cycles passed their field assertions. The last four
lack an independent trace classification. On the six repeated cases Tab
median 13.59 ms, p95 and max 14.12 ms (12 samples). Double Shift median
95.27 ms, p95 and max 104.50 ms (18 samples). Keep the failures below in
the denominator. Timing is for successful rows only.

- td219-rich-b219more row 1 and td227-delay-b219more row 7 both contain
  a 7/7 surface while typing the second word, after 2 and 7 replacement
  letters respectively. The earlier refusal is now retained_unconfirmed
  in both. The first completed the full test. The second failed later.
  Keep TD-219 partial pending a full repeat under the late ordering.
- Reopen TD-227. td227-delay-b219more 6/8. Row 7 (rich, 800 ms)
  matched “привет проверка ” on Tab and “привет ghjdthrf ” on the first
  gesture. Reset 2234 retained 7/7. The closing key completed, the callback
  for Reset 2241 retained 8/8. Reset 2247 with the same tail epoch 551
  rejected 16/16, no selection, current identity, replay scope present.
  Gap between adjacent callback metadata samples 1006.45 ms. The second
  gesture refused context_authority. Counts do not establish the literal
  contents of each intermediate snapshot. The final field stayed Latin.
  Row 8 reached the second target and first decoder probe, then blocked
  during post-clear geometry validation. No evidence of a wrong letter.
- td226-wire-b219more 11/12. Row 1 DS05 rich failed on the SECOND
  gesture. Resets 129, 133 and 137. Retained lengths 4 then 1. The
  7/7 mismatch had replay_scope_present=false and initial_matches=true.
  Callback metadata gap 333.95 ms. Do not equate this with the duplicate
  activation on the FIRST gesture in TD-226 or infer the same cause as
  the slow TAB02 case. Preserve both traces before changing admission.

Receipts /home/ubu/.cache/lay/development/td219more-20261219-CGpUY8WI/
under evidence/{b-*.log,b/{built,source}.sha256}, native/audit-b219more.json,
native/{callbacks,interleavings}-b219more.json and native/tools-1219/seq/.
Zero-based diagnostic event indices 968 and 711 refer to the uncompressed
per-row QA-EVENTS streams. Preserve the observed expiry, source pair,
full prefix and exact Reset conditions. The next comparison needs two
distinct Reset callbacks with the final full field on the second one,
alongside a no-source control. No delivery, user installation, working
session, GNOME mode or release change.

TD-219 B · Firefox standard, same executable on private Plasma X11 XRDP.
Ten fields × two word states × three windows. 58/60 cells passed both
scripts. Normal 40/40, private 39/40, fullscreen 39/40. 118/120 scripts,
2 FAIL, zero blocked or untested. Ordinary 60/60 (120 response samples,
median 66.05 ms, p95 100.20, max 107.57). Rapid-five 58/60 (290 response
samples from passing rows, median 80.45 ms, p95 87.30, max 90.60). All
240 start-to-start intervals including failing sequences, median 328.79 ms,
p95 330.39, max 331.55. The observer flagged one unknown trace in normal
and one in fullscreen. Counts certify field and next-key observations only.

DS07 in iframe-rich. Private row 40 after Space saw two completed manual
requests then three context_authority refusals. The 7-character callback
had initial_matches=true and replay_scope_present=false at event 1036,
also seen in DS05 above. Fullscreen row 38 on the active word saw the
first target only. The first rejected observation at event 555 was still
two characters long, with replay_scope_present=true. The retained trace
has only three manual RPCs for five attempted gestures. Do not equate
the two failures or assume the Kitty mechanism. Extend TD-161 with both
same-class examples, preserving Kitty as a separate pending check.

Receipts native/{summary,cadence,rapid}-fire219.json, field rows, manifests
and td191-fire219.txt under the same evidence directory. Chrome was out of
this Firefox-only change. No physical keyboard, live profile, GNOME, C10
or publication claim. Keep the two original diagnostic denominators separate.

## 2026-12-19 · firefox-completed-space-second-reset · preflight 12e98a5f

TD-227 follow-up and TD-219, isolated KDE X11 XRDP Firefox. Baseline 12e98a5f. td227-delay-b219more row 7. A completed replay armed on time. Firefox supplied an interim snapshot of length 8. The next Reset in the same tail epoch, roughly a second after completion, rejected the 16-character field. The next manual request was denied. A length alone does not establish exact text. In observation.rs arm_context_reset_rereceipt constructs delivered_space only from a live lease. presentation.rs kde_observed_delayed_space admits one previous deletion, but no replacement progress between completed replay and full observation. First isolate these transitions with the existing IBus harness. Separate absent replay provenance and first-activation failures.

Keep the existing inert record of on-time completed delivery through one authenticated intervening progress observation and its subsequent Reset only for the same verified source, recipient, untouched prefix, field epoch and ordinary KDE Firefox client. Check the original immutable observation and deadline as well as the complete unselected field with its terminal caret before confirmation. Do not revive a key lease or admit a suffix. Only the current Reset and the existing owner and verifier can confirm. No new detector, mutation, layout change, GNOME handler, polling, installation, application setting or clock extension. A foreign prefix, unrelated progress, repeated observation or lost authority must still deny. If disproved remove the narrow carry and classification, retain the evidence.

Use the existing delayed_full_boundary regression against the unchanged source before a production edit. Test exact, foreign, incomplete, unpaired, non-Firefox, prior negative and repeated callback controls. Active-word 14/14 on the isolated worker already passed. Run targeted tests, canon, all affected tests, current wire actors and normal, private, fullscreen Firefox protocol. Compare stable iframe and dual activation controls. A broad source pass does not prove a specific native callback order. Release gates remain separate. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-firefox-completed-space-second-reset.json`.

TD-227 follow-up @12e98a5f. The private PILOT-SSI capture corrects the
timing assumption. In refresh-td227-delay-b219more-tray.log, engine 35,
2241 Reset at 1797700306.437572, 2243 “привет g” 8/8 at .440130, 2247 Reset
at .446257, 2249 “привет ghjdthrf” with NBSP and 16/16 at 1797700307.445719.
Both callbacks were armed on time. The almost one second gap precedes
the final field. red.log and red_pair.log simulated an expired second
Reset. Keep denying that order. on_time_reset.log passes if the only
transition is a replacement prefix and another timely Reset. The missing
step is the earlier erased second word. Combining both existing fixtures
in red_combined.log reproduces the failure. Both timely Resets have a
paired completed replay, so the former delivered_space condition skips
its deadline at both. No need to transfer or restore an expired lease.

Record an on-time deadline for the same paired completed replay as well
as for ordinary Reset. Distinguish the already attached replay from the
actual late client confirmation explicitly. Only matched XRDP Firefox
and the complete, unchanged actual prefix, replacement, final NBSP, caret,
source and epoch may confirm. Old negative tests, missing client and
unpaired, selected, expired Reset or mismatched prefix must stay closed.
No change to the shared tail executor or layout, no renewal of an input
deadline. The rollback is limited to the deadline classification and
confirmation marker, retaining the new test and earlier guard.

TD-227 confirm.log · red_combined.log denied the correct late result
after an inert erasure and a preattached source. Now the two timely
Resets keep exactly the same deadline. A separate observation bit only
becomes true on the verified Firefox full-field callback. Matched result
yields the same existing typed disposition without a local write. An
expired second Reset, unverified client, lost pair, foreign prefix and
selection do not authorize a change. The input lease stays expired.
Targeted harness passed, broader checks pending.

## TD-219 and TD-227 · second Reset after intermediate replacement

On the isolated Mini Plasma X11 XRDP worker with Firefox, the 1.0.173 control 3a9ff5d25ef3 produced 4/8 with two delays. The previous failure in td227-delay-b219more row 7 involved the early disappearance of the second word, an on-time Reset after one replacement character and a late complete 16-character field. Replaying a late Reset alone must fail. An on-time Reset without that earlier disappearance already worked. The combined sequence failed in red_combined.log. The lost transition was arming the immutable completed Space observation alongside the carried replay. Only a matching Firefox observation can mark it observed. This does not renew the input lease. Both copies consume their source on confirmation.

The initial source checks were 14/14 active-word, 8/8 focused and 3727 fresh passes. Review 9/10. After review, one more case of the existing test verifies both consumed copies and a subsequent Reset with the same field. An initial assertion referenced a private member, corrected to use the observable suppression copies and delivery state. All eight focused tests passed again in spent2.log. No subsequent production edit.

Candidate 87bbe291a9e2. Delay 8/8, wire 2/2, rich 6/6, DS05 controls 12/12, paired correction 4/4. The captured early erasures during the replacement at one, three and eight characters followed by the full field all passed. Private and fullscreen iframe ordinary and rapid-five controls 16/16, also 16/16 on stable. This does not rule out an intermittent failure in the larger matrix. Separate TD-226 double activation 2/4 on both builds. In the candidate the request pairs 57/58 and 111/112 ended in passive admission, then bridge rejection. The single-request controls both completed. Diagnostic total 50 PASS, 2 FAIL. The evidence and verifier are in /home/ubu/.cache/lay/development/td227next-20261219-223RSO3s/native, including audit-a227next.json and callbacks-a227next.json. Source logs and hashes in /home/ubu/.cache/lay/development/td227next-20261219-223RSO3s/evidence. No change to execution authority, installed services or user windows.

## 2026-12-19 · plasma-xrdp-adjacent-profile-requests · preflight ea3b56ef

TD-226, isolated Plasma X11 XRDP. In td226-double-stable227dec the same IBus connection requested two successive RU engines, serials 57 and 58. The second request revoked the pending transfer before any FocusOut or source seal. The later Firefox field had the expected word but could not authorize the first manual conversion. Single-creation controls passed. Treat a second completed handoff as a separate case.

Use the existing KDE startup backend and the one ordered observer. Only in Plasma X11 XRDP, carry an adjacent request identifier for one immediately consecutive authenticated factory call, same serial stream, same path, same target and existing activation budget. The reducer can replace only an untouched pending cross-profile reservation for the same live owner. Retire the earlier binding before a new ticket. No replay or extension of grants, seal, ownership or deadlines. Any intervening callback, target activation, source event, outstanding key, unsettled request, profile mismatch or further overlap retains the existing rejection. Keep the existing source seal, target focus, marker, verifier and executor. Do not change text delivery, GNOME policies, user settings or installations. Rollback removes the narrow adjacency input and branch, preserving all evidence.

Use an isolated IBus connection to reproduce on the original code. Cover both orders of the old callback bind, unchanged non-XRDP behavior, nonconsecutive requests, intervening events, different profile, stale binding and third request. Run active-word, focused and affected scope, canon and independent review, then real duplicate and single creation, known reset and iframe cases. Verify exact release artifacts on both desktops separately before publication. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-plasma-xrdp-adjacent-profile-requests.json`.

TD-226 ingress after ea3b56ef. The controlled authenticated IBus pair reproduced Denied before any production change in /home/ubu/.cache/lay/development/td226dup-20261219-AIEyCQu8/evidence/red.log. Eight targeted tests now pass, including the same two serials 57 and 58, stale callback denial before and after the first bind, no premature grant, third request denial and non-eligible controls. The same owner remains responsible for all target activation decisions. Next check the affected scope and collect private client evidence.

## TD-245 · two running sessions

2026-12-19, Mini, read-only from the running Plasma XRDP c1 tray environment. The installed updater found 1.0.173 on disk and online but returned 1 for the daemon of this session. The loaded daemon 3115613 and engine 3115602 were both still 1.0.172 and mapped to replaced executables. The other daemon 2007032 was 1.0.173 and matched disk. The t480 GNOME check matched all four loaded files. Evidence in /home/ubu/.cache/lay/development/release-174-20261219-yKVPYRmV/{plasma-before.log,plasma-before-processes.log,gnome-before.log}. This is a separate mixed-session issue. The version check correctly refused stale bytes. The event that left them running has not been identified. No restart or install. Test both initial update directions and a single-session control separately.

## TD-226 · adjacent cross-profile reservations on Plasma XRDP

Firefox on private Plasma X11. Same dual activation actor moved from 2/4 on 1.0.173 and ea3b56ef to 4/4 on 234a55c5df36. In the two affected rows both CreateEngine requests were observed, 57 and 58 on activation 3, 248 and 249 on activation 9. Each row recorded two completed manual commands. In the two control rows no duplicate pair occurred. Full field, final caret, verified next letter and KDE group all passed. Across the four rows eight measured gestures had median 92.18 ms, p95 97.01 ms. Collision 8/8, ordinary DS05 12/12, late Reset controls 8/8. Diagnostic total 32 PASS. See /home/ubu/.cache/lay/development/td226dup-20261219-AIEyCQu8/native/{dual-a226dup,audit-a226dup}.json and the source and build receipts in /home/ubu/.cache/lay/development/td226dup-20261219-AIEyCQu8/evidence.

Active-word 14/14, focused 8/8, changed 3727 fresh and 0 reused. Static review 9/10. After review a test-only extension checks explicit GNOME disablement and expiry with the same matching serial and reservation, focused again 8/8. The observer remains disabled outside KDE X11 XRDP. No target is admitted by this check and the original source seal, ordered focus and consumption are still mandatory. No change in field writes, working sessions or installation. This result does not cover a second completed transfer or arbitrary overlaps. Fresh evidence on the final release candidate remains required.

## 2026-12-19 · release-174 · preflight 1e38f7eb

The first packaging check for 1.0.174 stopped at APP_VERSION in GNOME tray_support.js. Cargo and extension metadata already identify 1.0.174 but the About text and version read by D-Bus still identify 1.0.173. The incomplete build was never published.

Synchronize only the version and planned release date in tray_support.js with the Lay package and document the current source version. No change to menu behavior, events, IME delivery, desktop settings, runtime owner, tests or gates. Keep both review and source receipts of the earlier changes. In case of failure keep 1.0.173 stable and the current installation untouched.

Verify the version check, full cumulative source and installer gates, built executables, native scenarios, CI and updater discovery. Preserve failed receipts separately. No installation or tag before verification. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-19-release-174.json`.

## 2026-12-20 · release-174-private-bus · preflight d47a2881

In the default Clippy test build for d47a2881, the IME test binary compiled tests/support/isolated_bus.rs twice, via both the server test and the included focus observer. The cumulative source gate failed with duplicate_mod after 3727 cases. Evidence in the Mini release-174/lint-first/combined-full.log.

Declare a single test-only bus module at each binary root. Import it from both tests. No production item, bus policy, test assertion, fixture, lint rule, feature, or delivery change. Restore the former test declarations together on rollback. Keep the failed diagnostic.

Check both test binaries with the existing isolated IPC and ownership cases, both release lint profiles and full release gate. Only test module declarations and imports may differ in Rust. Recheck the staged tree, release artifacts and client behavior before release. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-release-174-private-bus.json`.

## TD-246 · shared test bus compilation

Clippy duplicate_mod reproduced on d47a2881 with the default test build. The module was included by the shared KDE observer and server test in one IME binary. The same test-only module is now declared once at the root of each test binary. On the isolated Mini worker the IPC and parallel-start controls passed 7/7 daemon and 8/8 IME, and Clippy all-targets passed in both default and research-tools profiles with the project flags. See /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/release-174/{lint-first/combined-full.log,lint-ipc.log,lint-clippy.log,lint-clippy-research.log}. Tests only. No desktop, runtime, ownership or installation change. The final cumulative release gate is still required.

## TD-247 · timing-independent worksheet validation

20 December 2026 on Mini. A malformed second identifier for TD-243 broke both worksheet size checks during the release gate for ff15d629. Both variants of the first word test now live under the unique existing SPC01 identifier, including the negative English control. The validation still requires all 32 distinct cases for every target and checks that the original and additional examples are present. All 9 compatibility and worksheet checks passed. This does not claim that a real first-word replacement succeeded. Evidence /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/release-174/worksheet-first/combined-full.log and /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/release-174/worksheet-check.log. No runtime change.

## TD-248 · Plasma Firefox after the last Space

20 December 2026. Comparison only. No added authority, routing or installation changes.

Map @aa0d8757 src/bin/lay_ibus_engine/kde/firefox/preedit_echo.rs → kde_firefox_native_erased_boundary_echo → src/bin/lay_ibus_engine/window_interaction/observation.rs → observe_context_reset_rereceipt_surrounding_text → src/bin/lay_ibus_engine/window_interaction/authority.rs. Also inspect the separate cancellation in src/bin/lay_daemon/exact_ime_tail_replay.rs. A rejected observation is insufficient evidence to authorize a write.

Mini, private Plasma X11 XRDP. For Firefox type «привет пров», Tab, then two Double Shift gestures with a 120 ms pause in a rich field and in an editable iframe. Require «привет проверка » then «привет ghjdthrf » then the first complete result, including one trailing space and the next decoded letter. At 1.0.173 (cmp173, 4/6), rows 4 and 6 saw a seven-character field after 10 or 12 of 18 replayed presses. At 1.0.174 (final174, 4/6 and cmp174, 5/6) all three failures saw it after press 18, the closing Space. All refused the second gesture for context_authority. In final174 row 1 the daemon cancelled the replay after seeing processing complete but before the full field arrived. Row 6 and cmp174 row 3 rejected the short observation with replay state still present. A separate passive bus capture with the same timing passed 6/6 in each version (obs173 and obs174). It did not capture the failed field. Do not infer the exact separator, overwrite the failures or weaken the receipt checks. Next capture the actual intermediate field, focus and acknowledgement ordering together. Add a different prefix and word, keep the 110 and 800 ms controls, changed focus and selected range as negatives. The precise cause remains open.

The paired comparison also covered Chrome DS04, DS05 and DS16 on text and search. Stable 3/6 and candidate 5/6. On the candidate the second «дом првиет » remained unchanged before Double Shift. Reversing the field order in a fresh session (order174) moved this to search. In both orders the first field passed. Input was ready and rank returned no_apply in the original order. This matches the cross-field history control in TD-191. Keep independent histories for first-use cases and the original outcome for this shared-history test.

### 1.0.174 candidate evidence

Public main aa0d87571bcbeb9b054cb0d61fb3e439fec961ef. Mini built all ten installed binaries. Full source 3727 fresh, no reuse. Suite 429, performance 11, physical owner 7, CI 4. Audit reported zero vulnerabilities, three unmaintained and six yanked warnings. Before publication the actual menu check saw stable 1.0.173. On GNOME four loaded executables matched. On Plasma c1 the check refused the stale daemon (TD-245). Neither installation changed.

Original cases by group, excluding comparison runs. Firefox 174/177, Chrome 171/174, GTK and Qt 36/36, terminals 36/36. Of these, the ten-field regular and rapid-five browser runs passed 120/120 per browser with each intermediate target and the next letter checked. Two Firefox email rows had incomplete internal traces. DOM and accessible text were checked independently. The six other failed cases include three legacy factory-name checks despite correct text, InputMode and next keys (TD-172), two post-Space failures (TD-248) and the repeated spelling after the prior manual rejection (TD-191). Delayed final field 8/8, dual activation 4/4. The dedicated physical-key test is a separate publication requirement. The first attempt p174u013825 received zero edges.

Receipts in /home/ubu/.cache/lay/development/release-174-20261219-yKVPYRmV. See release-gates.json, native/qualification.json, field-counts.json, native-release.json, mode-proof.json, native/audit-final174.json, native/audit-cmp173.json, native/audit-cmp174.json, native/audit-order174.json, native/audit-obs173.json and native/audit-obs174.json. Raw private input traces remain on Mini under /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/refresh-td219-rich-{cmp173,final174,cmp174}-tray.log.

## 1.0.174 publication

20 December 2026 on t480. The focused GTK window recorded four physical left Shift edges over 255 ms in p174u020855. The isolated Plasma X11 XRDP Firefox field on Mini changed привет to ghbdtn once with the caret at 6. The next physical position decoded z. One daemon action, four unhandled IME edges, one exact plan. As in TD-172 the legacy factory-name assertion failed. Its raw verdict is retained. The independent physical observer and separate eight-step InputMode and decoder records passed under C10.

Annotated tag v1.0.174 points to aa0d87571bcbeb9b054cb0d61fb3e439fec961ef. GitHub latest returned release 489512123. Both installed menu entrypoints on GNOME and Plasma XRDP c1 returned code 0 and offered 1.0.173 → 1.0.174. This proves discovery only. No installation, no service restart. Per the register, unconfirmed clients and TD-245 and TD-248 remain open. Receipts under /home/ubu/.cache/lay/development/release-174-20261219-yKVPYRmV, keyboard-result.json, mode-proof.json, verified-latest.json and {gnome,plasma}-released.log.

## 2026-12-20 · firefox-closed-replay-erasure · preflight dc949208

TD-248. Field integration on Mini Plasma X11 XRDP for Firefox. Candidate aa0d8757, documentation only through dc949208. The installed desktops stay on their own version. In final174 row 6 and cmp174 row 3 all 18 native presses preceded the 7/7 surrounding observation. The preceding 9/9 or 12/12 was retained, then the short observation failed while the local replay still existed. Row 1 lost it separately on daemon cancellation. Map @dc949208 src/bin/lay_ibus_engine/kde/firefox/preedit_echo.rs → kde_firefox_delayed_replacement_candidate → src/bin/lay_ibus_engine/window_interaction/observation.rs → observe_context_reset_rereceipt_surrounding_text. Verify the case where a genuine earlier deletion remains in the current snapshot after all native keys. The previous TD-219 tests concern ongoing key delivery. The actual character in the failed field is still unproven.

Use the existing KDE Firefox stock client proof and the existing observation reducer only. Extend inert progress for an adjacent earlier partial deletion followed by the exact erased boundary once a closed replay finished. Do not retain contradictory text, stale focus, an expired or missing source, repeated erasure, selection or a session on another desktop. No selection, layout, Space handling, daemon or text executor edits. Only the exact later full actual receipt can permit the second gesture. Keep the shared observation call inert outside the existing Firefox classification. No installation, user session changes or runtime authority changes. Revert this local recognition if disproved.

Mini active-word baseline 14/14. Prove the exact intermediate steps and a negative prefix, selection, stale source and other-client controls with the existing IBus callback fixture before changing code. Run active-word, focused source, canon, changed scope, independent review, private client control and delay checks. Preserve the observed denial on missing paired evidence, and separate the daemon cancellation. Original monitor series 11/12 plus one field preparation block and short control 20/20 did not capture a failed intermediate text. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-firefox-closed-replay-erasure.json`.

### TD-248 · old text returns after a short observation

Review of the first candidate raised a separate risk inside this scope. Once the old suffix has disappeared, an older report of that suffix followed by another Reset might renew the observation. Test the reverse sequence and a FocusInId transfer to a second field with the same prefix before accepting the change. The original source gate passed 3727/3727. No native verdict from that gate.

### TD-248 · distinguish shrinking observations from a replayed stale report

The regression test failed in A and passed with the direct renewal guard in B. The saved failing native sequences include 13 → 9 → 7 after key 18 in final174, while cmp174 has 12 → 7 → 10 after key 18. Preserve both orders, including Reset between each report. Reject equal or increasing old fragments and reversal after a second Reset. Only strictly decreasing lengths of the same original word may support the separator once.

### TD-248 · revision guard and ordered suffix

Mini reproduced the extra cycle in backward.log. The first proposed one-revision guard then lost a legitimate second partial observation in shrinks-b.log. In shrinks-c.log both real orders and the repeated, backward, changed-focus and other-client controls pass in the same private IME callback test with the X11 XRDP candidate check enabled. Store only the remaining length of a verified old suffix. A nondecreasing or interrupted sequence spends it. A later exact field still needs the original paired evidence. No output authority or timeout changed.

### TD-248 · final review extension

Review C found a missing adjacent control. A late new prefix, Reset, old prefix and then the short separator must not be accepted. An old fragment reappearing after the short separator must also invalidate the observation even when the next update is already the full word. These are negative controls for the same transition.

### TD-248 · revoke before the next complete field

late-c.log confirms progress revived after the target prefix. late-d.log confirms the old suffix after the short field remained armed. late-e.log passes both controls with the same paired source and Reset path. The Firefox branch rejects regression before retaining any earlier suffix. A previously observed separator is required to reject the unprobed immediate reversal. These observations cannot select a client, edit a field or extend the deadline. The separate TD-224 follow-up in td224-cycle-c248 row 2 used surrounding_text_immediate_delete_commit, not exact_replay_native. It lost the third gesture after an empty report and exact final receipt.

### TD-248 · ordered deletion observations in Plasma Firefox

Base dc949208. Private evidence /home/ubu/.cache/lay/development/td248-20261220-JS2VsbYo/evidence and native/audit-{a,c,e}248.json. In Mini XRDP Firefox, candidate E (IME ba287a166a888a2dfcd1674a85f448d40259ab55b49cd3a206b58714ac83bf3e) passed TD219-rich 6/6, TD227-delay 8/8 and TD226-double 4/4. The TD219 18 timed steps had median 94.06 ms and p95 98.91 ms. TD248-wire had 11/12 with one geometry block (TD-250, iframe-rich row 8). One complete late separator was observed after all 18 keys on A, row 9, with earlier deletion before the final key. E observed the separator before the last press on wire rows 4, 6, 9. Native checks exercise actual clients but did not force every ordering. The private callback fixture reproduced the original lost observation and the final two orders with all presses before the delayed report. The distinct daemon cancellation in final174 row 1 is still open.

Each of A, C and E passed 3727 fresh checks in the development gate. The private X11 XRDP test enabled the real candidate predicate. Read-only review 7/10, then 8/10. The extra negative control proposed on C failed before E and passed on E. No third review. Revision, focus, exact field, expiry and source checks remain compulsory.

Separate SPC03 control TD224-cycle A 4/4, C and E 3/4. Both failures used surrounding delete and commit, not the native replay path. The observer registered revocation immediately before restored_exact_original, at 564 in C and 583 in E. E row 3, Firefox text with prefix, reported four characters then the exact sixteen. The next gesture was rejected before writing. See TD-249. No public release, global installation or change to field writing authority in this step.

## 2026-12-20 · firefox-pair-reset-in-flight · preflight 1aec871e

TD-249. Mini Plasma XRDP, Firefox text. In td224-cycle-c248 row 2 the third undo of a moved boundary failed. The IBus observer saw Reset after dispatch and before restored_exact_original. The callback was handled after staging. No pair reset was bound. Verify if the earlier revocation invalidates the late field identification even though the same dispatched pair receives its exact result. Compare the public baseline and the local TD-248 fix.

Only the existing verified KDE Firefox two-word correction may pin the current Firefox field before the existing mutation. Keep the same observer, owner, lease, epoch, sealed forward action, matching Reset and complete actual result. No text executor, gate, timeout, model, Chrome, GNOME, installation, service or active desktop change. Roll back by reverting this pin and its tests if disproved.

Use a private Reset callback between observation and staging, a double Reset, missing field, selection and changed lease. Confirm text and layout through all three gestures with and without a preceding word on the private worker. Record unrelated outcomes separately. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-firefox-pair-reset-in-flight.json`.

### TD-249 · revocation before callback

Private baseline active-word 14/14. Mini red.log reproduced the missing staged return when the observer saw the real Reset before staging. The original observation tried to obtain a live token after returning from the writer. At that time the observer had already revoked it. The field observation now runs before the existing write only for an accepted recorded boundary action on a stock KDE client with the Firefox checks. Staging validates the retained engine token and layout. The existing pending result must still see the matching Reset and complete client receipt before it can restore a repeat. No new writer or layer of authority. green-a.log passed five focused tests, including no preceding text, a prefix, a second Reset, missing pin, lost token and changed layout. The user sessions remain untouched.

### TD-249 · revocation during the field read

Review of the first implementation raised an earlier race. The independent observer can revoke the token during the bounded observation itself. Before dispatch require the same live token after the read and deny a known different field. Preserve a genuine missing field observation on a still-authorized edit as no proof of a later repeat. An error before effects must propagate as LocalErrorBeforeMutation, never become another edit. Force Reset and FocusOut from the private observer in the read closure.

### TD-249 · revocation before the first write

Review pass 1 identified the pre-read interval. A matching Firefox field observed after the write was too late to reject an observed switch. The dedicated pre-read now checks the same bridge token before and after the observation, compares the prior receipt where present and fails before dispatch on an incompatible pin. guard-red.log reproduced stale document and Reset acceptance. guard-b.log showed an incorrect fixture assumption about FocusOut. A pending transfer retains the old live token for handoff, while revalidate_bridge already denies edits. guard-control.log reproduced the write risk against that stronger assertion (manual_read_blur). guard-c.log passed 5/5 focused checks. No change to lifecycle, verifier or output routes. Evidence on the isolated Mini at /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td249. Not physical acceptance.

### TD-249 · revocation result and window identity replan

Mini Plasma XRDP private profile. b-active 14/14, b-focused 5/5, b-changed 3727/3727 fresh. The initial native launch lacked the worker directory variable and stopped before the first actor (b-env.log). With the worker environment restored the same engine 55c8bb5540427f665cbd7e156fd80bf7f13766e4c0b2e4a46cf8cafe6664613d passed all four SPC03 sequences with their intermediate values and cursor. td219-rich-b249 5/6 (row 3, TAB02 shift2 remained in Latin), td227-delay-b249 8/8, td226-double-b249 4/4. TD-248 stays partial. The private checks total 21 PASS, 1 FAIL. The generic analyzer marked four unknown SPC03 rows, the original field steps and their independent assertions are retained. Earlier run a249 had 20 PASS, 1 FAIL TD-251 and 1 BLOCKED TD-250.

Reviews 1 and 2, both 7/10. The observer FocusOut veto is now proved. A separate issue before that observer event remains. The second KWin lookup in kde/firefox/spelling_return.rs currently maps a known different window to the same None as no accessible field. Local candidate only, do not release before a separately declared read-side change to distinguish the two and test the actual denied transition. Do not count this safety work as another product fix. Preserve ordinary post-write observations and non-KDE admission. No installed or physical acceptance. Evidence /home/ubu/.cache/lay/development/td249-20261220-m0n6DlgC/{evidence,native}, including native/audit-b249.json, native/tools-1219/seq/td224-cycle-b249.fields and td219-rich-b249.fields.

## 2026-12-20 · xrdp-stale-active-upgrade · preflight ffb7f496

TD-245. The original login keeps a desktop retry. Plasma XRDP still runs its older dedicated pair. A subsequent confirmed upgrade exits at the check of the installed version even though the same owned pair can already be refreshed when there is no newer version.

Allow only a confirmed interactive newer release with the existing foreign desktop and exact installed source pin. If verification fails, recheck the pin and installed files, ask the installed helper to refresh only the existing pair and verify the pin, pair and files again before any checkout. Keep the original desktop retry and do not touch global services, other logins or input routes. Reverting the updater hunk restores refusal before checkout.

Compare a stale pair with a current one, failed repair, incomplete pair, changed ownership, files, cancellation and timer. Run the updater, session and verifier tests, scope, graph and changed checks in the isolated worker. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-xrdp-stale-active-upgrade.json`.

### TD-245 · pre-check transition

Installed updater digest 4142e979, desktop c1, both binaries in memory 1.0.172, on disk 1.0.173, incoming release 1.0.174. Files PASS, XRDP runtime check exits 75. In isolated two-tag fixtures the original updater failed 2/5, candidate passed 5/5. ShellCheck notes SC2016 and SC2015 on unchanged lines existed in both. See /home/ubu/.cache/lay/development/td245-20261220-TNRG3GkH/user-c1-before and evidence/{red,green}.log. No input change or running deployment.

### TD-245 · menu, file and session results

Independent review 9/10. Mini confirmed 3/3 ownership/language checks. Changed suite passed 3727 fresh Rust tests and public issue suites including 126 menu checks, plus 18 runtime, 32 auto-update and 5 installer checks. Installed GNOME menu now verifies 1.0.174 and its four running files. Plasma tray still offers 1.0.173 to 1.0.174 with the pending older pair. No installed file or service was changed. A verified standalone copy for a user-confirmed update is staged at /home/e/.cache/lay/upgrade-245-NLM411pf/update.sh. Success after interactive y is verified in private fixtures, not the live session. Skipped display checks ran separately in Xvfb, 19/20 with TD-252 registered on a captured-output timeout. No input-route dependency. Evidence /home/ubu/.cache/lay/development/td245-20261220-TNRG3GkH/{evidence,gnome-td245v2.log,plasma-td245v2.log,user-c1-before}.

## 2026-12-20 · firefox-pair-window-before-focusout · preflight 521c4db1

Follow-up to TD-249 review 2, no new fix count. The previous token guard rejects observed Reset and FocusOut. A second KWin result can already identify a different window while IBus still has a settled token. The original Option erased a known conflict as a missing observation.

Propagate a confirmed conflicting KWin identity as an error before a recorded pair reversal. Preserve an optional observation for unavailable metadata and the old post-dispatch return for other actions. No extra reads, new owner, text executor, desktop settings or live deployment. Revert this local follow-up as one change and withhold the pending pair candidate if necessary.

Use the existing same-field pair test for different window IDs under one PID, PID change and the stable case, while the IBus token is still valid. Keep FocusOut, revoked token and unknown-field controls. Verify the previously omitted sealed pair test in the focused set, run active-word and the full affected scope, then reproduce paired reversals and adjacent controls with the private client. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-firefox-pair-window-before-focusout.json`.

### TD-249 · different KWin observation

The first filter selected zero tests. The sealed pair is a helper of window_interaction::native_document::tests::firefox_equal_width_spelling_return_requires_a_fresh_exact_field. Its registered parent reached the new explicit assertion and failed with different KWin window before FocusOut on the prior None disposition (red.log). Keep the same KWin and AT-SPI read count. Only the pre-write probe propagates a conflicting result. Existing post-write readers still have Option semantics. Target the original four two-word sequences, the adjacent second-word TAB02, DS05 controls and the previous 22-row set. Do not retry a refused update or infer any effect from a missed field read.

### TD-256 · prearm fixture and receipt ordering

Mini, preflight 521c4db1, TD-249 source under test. The changed gate failed at the pending FocusIn started assertion before any spelling return. The same native transfer group passed 7/7 when isolated. This does not invalidate the failure. Preserve w-failed-full.log and w-isolate.log under /home/ubu/.cache/lay/development/td249window-20261220-LEVm4QUl/evidence. Separate scheduler order from the held Get and subsequent FocusInId for the same and a different context, without changing program logic or deadlines. See the expanded test scope in [the decision](decisions/2026-12-20-firefox-pair-window-before-focusout.json).

### TD-256 · controlled order

In the original fixture, a temporary 4 ms delay solely before processing the FocusIn stamp reproduced the same failed started assertion (late-observer.log). The normal deadline for an absent stamp is 1 ms. The precise delay during the first failure was not recorded. For the prearm test, deliver each expected callback through send_manually_observed_callback before processing its header. The observer still reads the actual messages. The Get stays held across FocusInId. Keep the existing five timing and revocation tests and the two native identity controls. No runtime change.

### TD-249 · window guard before the first write, TD-256 and TD-257 evidence

Mini isolated Plasma X11, XRDP input. Source based on 521c4db1, active 14/14, focused 17/17 including five callback timing controls, x-changed 3727 executed, 0 reused. Window guard review 9/10. The negative KWin ID and PID cases inject the second observation before the write, without racing a physical focus change. The source change is limited to the pair path. TD-256 is only a fixture change.

Engine e60f4effda85bf7b1ec78acfcd68f7535dd061b6b8944496e7f5c4440335128d. Firefox 22/22 with the real field, selection, cursor, repeated text and next-key checks. Four pair cycles, six rich Tab runs, eight delayed runs and four double activations. Median and p95 for eighteen rich gestures 91.69 and 105.41 ms. Evidence /home/ubu/.cache/lay/development/td249window-20261220-LEVm4QUl/native/audit-x249.json and /home/ubu/.cache/lay/development/td249window-20261220-LEVm4QUl/evidence/x-native.log. No installed desktop, global services, Chrome or release claim.

The earlier rich failure in td219-rich-b249 row 3 remains an independent issue. The engine acknowledged epoch 223 at #840, KWin returned UnknownObject for /1 and the daemon cancelled the suppression at #848. The next Reset lacked a predecessor and the second gesture was refused. In a separate Xvfb and private bus with kwin-x11 4:6.6.4-0ubuntu1, serial loads 0/0/0 succeeded, overlapping A/B, removal of A, load C and removal of B issued 0/1/1 and running C failed with UnknownObject. Serial control succeeded again. KWin [loads scripts using list size](https://github.com/KDE/kwin-x11/blob/v6.6.4/src/scripting/scripting.cpp#L748-L763). See /home/ubu/.cache/lay/development/td249window-20261220-LEVm4QUl/evidence/kwin257.log. This does not establish which process overlapped in the original event. Keep TD-257 open and do not infer that the full-field delay in TD-251 was the same failure.

## 2026-12-20 · desktop-upgrade-regression-and-launchers · preflight 97a77462

TD-245. Release discovery and 124 menu tests in v1.0.174 missed two interacting causes. A desktop step was outstanding in a different login and the active XRDP pair used previously unlinked files. The added coverage also needs to run when the package diff is empty. TD-252. Plasma control windows complete, but descendants hold open capture pipes. TD-253 to TD-255. Check the existing terminal wrapper after a package move, removal with a repeated data directory, and literal desktop launch paths.

Require the five named interactive XRDP and ownership tests once in the combined release check unless the installer suite already runs. No change to development selection. Keep the four window assertions, isolate subprocess output from child lifetime. Reuse the current Kitty command manager only for a pristine Lay wrapper whose vendor target disappeared, retain custom links and user settings, and exclude the local override from candidate package originals. Render literal desktop entry arguments for the settings window and KDE startup from the existing installer. No user service, real install, session selection, global IME environment, executable routing, authority or input runtime edits. Rollback is reverting this scoped change.

Check a failed and successful release child, clean release, installer change, and ordinary clean development path. Use real argv and removal controls in temporary homes and an isolated X11 window run with private D-Bus. Retain the full affected source checks. Earlier TD-249 native cases remain required for the release, not for these packaging-only edits. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-desktop-upgrade-regression-and-launchers.json`.

### TD-245, TD-252 to TD-255 · focused evidence

Mini isolated homes. Before the changes, red.log passed one control and failed five assertions. Kitty could not find a moved package through its own wrapper and left a launcher over the package entry on removal. Unescaped home paths broke the settings launcher. The release selector omitted the mixed-version case outside installer changes. Green passed 70 cases and deferred two UI cases to X11. The 22-case private X11 run including both deferred cases passed. Before isolating the runtime directory, a desktop service tried to reuse the existing portal and the first GJS window did not appear. A separate runtime directory alone allowed four real windows and a second invocation to address the current profile. Keep the 22 second limit.

For a literal percent sign in a path, GIO could not load the tray as a direct executable before expanding field codes (cases.log). A fixed /usr/bin/env executable with the quoted path as argument dispatched the same program in all five isolated homes. The settings launcher passes a single literal module path to gjs. Scope is the launcher writer, not a desktop theme, terminal runtime or user setup change. Evidence /home/ubu/.cache/lay/development/td252desktop-20261220-OS0nzPaU/evidence.

### TD-253 and TD-258 · review of absolute launcher paths and linked files

Review 1 (7/10) raised two distinct holes in the same installer scope. Resolving a moved command alone can leave a marked desktop entry using a missing absolute Exec or TryExec. Direct shell redirection truncates linked files before rendering succeeds. Keep the existing managed command owner. Restore a package entry only when changed lines are just executable relocations and all other metadata and arguments are identical. Render the settings and autostart entries through sibling temporary files after validating the destination. Preserve links. The first changed pass on this scope was 3727/3727. No desktop installation.

### TD-245 and TD-252 to TD-258 · second installer check and independent focus reproducer

Mini. The two defects identified in the review caused seven assertions across the four reproductions in negative258.log. After the repair green258.log passed 5/5 in 1.387 s, controls258.log passed 62/62 under private X11 in 7.704 s, and b-focused.log passed 9/9 in 1.433 s. These sets overlap. They cover absolute TryExec and Exec after relocation, preservation of a changed command line, settings and tray launcher contents and target type. The second guarded check ran all 3,727 tests with zero reuse. The changed step took 642 s by steps timestamps. The five XRDP cases must run even for a clean release and a deliberate child failure must block it. TD-252 changes only the test process and contributes no product fix. The action and owner are unchanged. No input dispatch change, user install, live upgrade, or claim about unrelated field behavior.

TD-257 remains separate. Two unmodified test executables on one private KWin X11 bus held the same foreground window throughout. Each invocation makes 24 exact reads. The two serial controls passed both before and after the concurrent block. Of 12 overlapping invocations, only six completed. Five ended with UnknownObject and one with a deadline. This establishes that two Lay callers can reproduce the KWin problem, without identifying which other script was present during the original Firefox failure.

Evidence /home/ubu/.cache/lay/development/td252desktop-20261220-OS0nzPaU/evidence/negative258.log, green258.log, controls258.log, b-focused.log, b-changed.log, steps, before257.log, pre257-test.sha and probe-hYmagxmV/bench.py.

### TD-259 · replan after review 2 (9/10)

Review 2 confirmed the two previous repairs. A distinct transition remains to verify. Remove the managed launcher immediately after a vendor path change, without the intermediate setup used above. Test the direct transition first with and without TryExec, user edits and a local original. If the managed copy survives, reuse moved_package_copy on the original marked input at removal, requiring the same metadata and arguments. Only scripts/lay-ime-client-setup.py and tests/test_ime_client_setup.py in the existing desktop scope at 97a77462. Verify the setup suite again, separately from KWin and before combined release. Revert this comparison if it authorizes removal of a personal launcher. No gate or service changes.

### TD-259 · direct removal evidence

Both direct removals failed before the comparison (before259.log, 58 passed, 2 failed, 2 required X11). The new comparison consumes the exact marked launcher, only when it was generated by Lay over the package entry. Removal of plain and TryExec entries now succeeds without an intervening setup. A changed argument or local copy remains personal. The private X11 run including both deferred checks and the linked-target guard passed 63/63 in 7.569 s. Evidence /home/ubu/.cache/lay/development/td252desktop-20261220-OS0nzPaU/evidence/controls259.log and before259.log. This follow-up is covered by targeted checks. The preceding 3,727 run predates this comparison. Keep the final combined release check. Same product group as TD-253. No change to the terminal or input mechanisms.

## 2026-12-20 · kwin-serialized-script-lifetime · preflight f3aae814

TD-257. The Plasma XRDP Firefox replay of a Tab completion was acknowledged and then cancelled after the KWin focus query lost its script object. Private KWin X11 reproduces id reuse at 0,1,1. With the actual daemon and IME observers the controls pass 4/4 but only 6/12 concurrent callers finish. Each process already has its own CLIENT mutex. Neither can exclude the other. Evidence /home/ubu/.cache/lay/development/td252desktop-20261220-OS0nzPaU/evidence/before257.log. Active-word baseline 14/14.

Keep the existing single observer included in both KDE callers. Hold a private advisory file lock keyed by the session bus GUID from before pending cleanup and load through run, unload, confirmation and bounded cleanup on error. Use the existing absolute deadline. An expired wait never loads a script or provides a focus result. No new IPC endpoint, focus authority, retry of a failed read or modification of GNOME, correction, layout, delivery, service launch or desktop settings. The empty lock file lives only in the user runtime directory. Revert the guard if the overlap reproducer or a foreground check regresses.

Exercise a held same-bus lease, independent buses, release, invalid paths and no RPC on expired admission. Run the existing private KWin IPC tests on both binaries, reproduce the concurrent KWin test, then replay the affected rich-text, pair, delayed and repeated Firefox cases. Require independent review, a guarded full check and physical verification before release. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-kwin-serialized-script-lifetime.json`.

### TD-257 · private file boundary, before revision B

Revision A passed active-word 14/14 and 17 focused tests in each binary. The mandatory architecture check rejected OpenOptionsExt in the observer and a thread sleep. Do not ship A. Keep private file flags, type and ownership checks in src/private_file.rs, adding a dedicated nonblocking file opener without changing the existing blocking API. Only the two KDE observers use this new entry. On contention the existing bounded executor must expire at the original deadline. Preserve both architecture gates. See /home/ubu/.cache/lay/development/td257kwin-20261220-TmNzOz3R/a.diff, evidence/a-graph.log and the revised decision. No user or client action taken.

### TD-257 · private KWin overlap and review 1

Revision B ran 14 active-word checks, 17 observer tests per binary, 3 private file controls and 3,727 fresh correctness and package checks. On KWin X11 the same two serial controls before and two after passed. The six overlapping pairs completed 12/12 invocations and 288/288 exact reads using the 250 ms budget, median 3.613 ms and p95 28.134 ms. The previous 6/12 successful runs cannot be used as a latency baseline for the entire sample. TD-260 records 20 reads over 20 ms, four over 50 ms, max 70.71 ms. Saturation in this loop does not establish a missed key. Confirm the shorter IME callback separately. Evidence /home/ubu/.cache/lay/development/td257kwin-20261220-TmNzOz3R/evidence/b-changed.log, after257.log, after257-test.sha and probe-wTQPndB3.

Review 1, 7/10. Check a timeout invalidates the previous connection and a second observer cannot run a script while the peer's previous plugin is still loaded after an unload error. Two independent plugin names could otherwise reserve two slots despite serialization. KWin checks for an existing plugin name before assigning scripts.size() in [Scripting::loadScript](https://github.com/KDE/kwin-x11/blob/v6.6.4/src/scripting/scripting.cpp#L815-L826). Keep destination, authenticated request and connection identity distinct. The bus name is the scope for a single Lay script slot. Verify the stale-load refusal and successful cleanup on the private bus and keep the original deadline. Do not retain a file lock while the client is idle or add a new cleanup service. Same protected files and owner.

### TD-257 · peer cleanup and admission timeout

Review 1 found two failure paths. The old code failed both assertions in red-c.log, including a real second D-Bus client running the script while the first unload still failed. Revision C uses KWin's existing plugin-name check to prevent a second registration on the same bus. The two processes retain different destinations, generations, requests and owners. A failed admission retires the connection. No failure grants write authority or retries a failed observation.

Mini, private KWin X11 6.6.4. A second connection requesting the same plugin received -1 and succeeded again after unload (0, -1, 0). The distinct-name control still reproduces 0, 1, 1 and UnknownObject. Under the two new test executables the serial controls passed 4/4 and the simultaneous attempts passed 12/12, 288 exact reads. The simultaneous median was 3.812 ms and p95 was 27.279 ms. Twenty reads exceeded 20 ms, five exceeded 50 ms, max 77.854 ms in the tight loop at the existing 250 ms budget (TD-260). This is not a measurement of a typing callback.

Active word 14/14, 17 observer tests per binary including the seven real private-bus cases, 3 private file tests, 3,727 changed-scope checks freshly executed in 538 s. Review 2 scored 9/10. Revision B before the two additional repairs passed 22/22 isolated Firefox XRDP cases in the four named groups. Repeat those checks using the final release candidate to establish the actual artifact result.

Evidence /home/ubu/.cache/lay/development/td257kwin-20261220-TmNzOz3R/evidence/red-c.log, c-focused.log, c-private.log, c-changed.log, steps, peer257.log, probe-t79P4Wr7/kwin.py, fixed257.log, fixed257-test.sha, probe-5TDAEc1B, k/built.sha256, k-native.log and /home/ubu/.cache/lay/development/td257kwin-20261220-TmNzOz3R/native/. No repair of another process's plugins. No global installation, live input or publication.

## 2026-12-20 · release-175 · preflight bac9cc32

Prepare the verified fixes since v1.0.174 (aa0d8757) for 1.0.175. The source at bac9cc32 contains the XRDP update, KDE, Firefox and launcher fixes. The displayed and package versions must agree.

Change only release metadata and evidence across Cargo, extension version and tray display constants. No alteration of GNOME behavior, input dispatch, services or installed files. Test the cumulative changes, including the KDE observer shared between the daemon and IME. Do not tag until final evidence is complete.

Apply the 6 to 10 distinct defect rule. Check ownership and renderer controls, release gates, actual candidate executables, private Plasma, affected fields on both desktops, keyboard acceptance, CI and updater discovery. Verify the added cross-login cases even if the updater is unchanged later. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-release-175.json`.

## 2026-12-20 · short-layout-lexical-context · preflight b3c292d5

TD-243 · correction-only on b3c292d5. Observation and text permission are unchanged. The full-field normal candidate source drops a frequent Russian reading at an empty left edge when only an unflagged Hunspell entry matches. The same source can turn two real English words into a mixed-language pair. The exact certificate refuses the ambiguous word in all positions and must keep doing so.

Compare the source spelling and its direct common Russian projection at the existing contextual rule selector. Preserve every negative for user protection, technical strings, case and two-letter inventory. Only consider a lowercase short spelling with no independent English support as a weaker competitor without a prefix. A lone English context supplies no support for changing a dictionary word. Keep the existing Russian context, word boundaries, all authority snapshots and verifier, field observation, shift, Space, layout, installation and execution untouched. Roll back this scope together if the clean controls deteriorate.

Reproduce both errors before edits. Check synthetic lexical controls and dictionary provenance, first position, Russian and English context, title and technical tokens, independent short-word sweeps and the actual Space decision on both sides. Check active-word and affected source gates. No product acceptance based on a selector alone. Scope, exact paths, rollback and evidence are recorded in `docs/architecture/decisions/2026-12-20-short-layout-lexical-context.json`.

### TD-243 A · selection and field evidence

The old contextual rule failed at the empty start in a focused test and
admitted "the tot" in both Plasma browsers. With two inventories in agreement
the English spelling remains protected. On b3c292d5 plus the correction-only
candidate, 14 active-word and 25 selected library checks passed. In two orders
754 indexed cases per order included two copies of the empty prefix.
Of the 725 unique token and prefix pairs, 12 changed (4 empty-start
recoveries and 8 English controls). No fragment-mode disagreement. In the wider selector
sweep, 3 of 95,512 decisions changed. Only two surfaces changed. A warm
isolated selector is insufficient proof of an application result.

Mini baseline on b3c292d5, 5/8 in each browser in private Plasma XRDP. First
optimized pair c243, 6/8 each on Plasma and on private GNOME Wayland. The
first-word conversion succeeds. Both English prefix controls still fail in
both browsers. On Plasma the loaded engine matched 69b1652d5d39. The exact
certificate was absent. The full-field calculation published an apply decision.
Standalone release library with the private fixture policy kept both controls.
The first GNOME setup had a stale version assertion before input. A separate
run pinned the current version. The first changed test self-check caught two
new manifest entries without summary count changes. The counters were
recomputed and the failing self-check passed.

Before another correction, log only lengths and language predicates inside
the permitted layout_signal.rs selector in an isolated diagnostic overlay.
Distinguish a prior confident-pair admission from the short-tail rule or a
different producer. No user fields, source installation, delivery or
authority changes. Compare the same typed positions and the decision timing
in the fixed frame. Receipts on Mini under /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td243first, including
first-243.json, red-focused.log, scan-v2, compare2, defaults, relprofile and
the private observations in ../seq/td243-*.fields. Retain all failed controls.

### TD-243 B · pair admission under the live vocabulary

The private selector diagnostic in Mini td243first/signal243 reproduced
6/8 in Firefox. In rows 2 and 4, two three-letter words had previous_en,
previous_clean, last_known, phrase and prev_admits all true. The isolated
short-tail rule was reached too late to reject this pair. No exact layout
certificate authorized either change. The trace contained flags and lengths,
no field contents. Discard the diagnostic overlay, verify its source digest
was restored. Keep the two-letter inventory unchanged. Test a known English
prefix with a valid projection before the phrase path, preserve recent
Russian context and a non-English prefix. Recheck all four clients in the
original isolated sessions.

### TD-243 B · source inventory

Mini enumerated 3,693 correctness tests plus 36 package tests, then stopped at the stale digest of the test inventory. Include scripts/test-lanes/known_failures.json as a metadata dependency of the two new cases. Change only manifest_sha256 after checking the base digest. Keep failure_count at zero and the empty failure list. No test selection rules or production changes.

### TD-243 B · selector, complete frames and observed fields

The baseline is b3c292d5. The private evidence directory is
/home/ubu/.cache/lay/development/td243first-20261220-FRjuY4vP/evidence.
Two new tests exercise source provenance and short words in context.
Active-word 14/14, focused library checks 25/25. See p243b-active.log and
p243b-focus.log. Both p243b/built.sha256 binaries for daemon and IME were
built in release mode. The comparison used the same coherent dictionaries
and models. Exact layout authority stayed 4467147453684285492.

* In scan-v3, 23,878 inputs each as first word and after the, скажи and
  API changed two distinct selector rows. The new first-position positive
  was ult. Both the ult and the tot stayed English. No other selector
  changes in the sweep. These are selection differences, not an estimate
  of accuracy on a population.
* In the full normal Space decision, 754 indexed cases per order included
  a repeated empty prefix. The 725 distinct token and prefix pairs agreed
  with fragments on and off. Of 17 differences per order, 4 restore the
  same word at a whitespace or line start, 8 keep
  the short English words after open or the. Five more than the first
  experiment also keep words after abc. The actual bank lists ABC in both
  English sources, and the previous clean projection had bypassed that
  evidence. Verified all five extra spellings separately. No delta in the
  controls for Russian prefixes, max, fps or ULT. The two-source English
  word tot is deliberately preserved when alone and converts in Russian
  context. The exact layout certificate remains distinct from this rule.
  See observed-final-243.json, before and boundB. The initial c243 result
  is in first-243.json.
* Private Plasma X11 with the XRDP keyboard. Firefox and Chrome each
  advanced 5/8 on the original, 6/8 in A, then 8/8 in B. Private GNOME
  Wayland, both 6/8 in A and 8/8 in B. See td243-*.fields and
  gnome-243.json. The GNOME evidence uses the GNOME mode and decoder
  directly, never the XRDP analyzer. The 32 final results include text,
  focus, no selection, caret after a single separator, input mode and a
  decoded key. Wait to first target observation in ms, median and maximum,
  eight rows per cell. Plasma Firefox 13.615 and 14.13, Chrome 12.845
  and 13.15. GNOME Firefox 13.19 and 13.69, Chrome 12.455 and 12.68.
  These private runs concern normal Space in a single text field. They do
  not qualify a physical keyboard, an unknown position after a focus
  transfer, other safety levels, installations or arbitrary client fields.
  No desktop transport or mutation authority was changed.
* The changed check passed with 3,729 executed and zero reused, zero
  known semantic failures. No extra entry was added to the skip lists.
  See p243b-changed2.log. The earlier stale digest remains in the first
  log. The native diagnostic preceded the fixed metadata gate.

### TD-243 · independent review of B and follow-up controls

Prefix 16 in boundB shows I followed by ult, tot, their title forms or dbl
still loses the English tail. The same defect was present on b3c292d5.
compile_english_words deliberately excludes single characters. Do not
change that inventory or the general previous-token test. In the existing
narrow three-letter branch, an isolated ASCII letter alone should not be
treated as positive Russian evidence over a known English spelling. Keep
the nearby Russian context check, Cyrillic single-letter words and unknown
non-English prefixes separate. Add I and another single letter to the
selector checks. Test the original controls after focus returns separately
on both desktops. No input, punctuation or transport change.

### TD-243 C · short Latin prefix and focus control

The selector regression test failed at I ult on B, then passed with the
one-letter guard. With both fragment settings, the five additional changes
in full frames all keep the English source after I. No further changes
among 725 unique pairs. The final delta against b3c292d5 is 22 pairs, four
empty or whitespace starts corrected and 18 English-context inputs kept.
The 23,878 inputs by four contexts were identical to the B selection.
On the final Rust code, active-word passed 14/14, the focused checks
25/25, and all 3,729 checks in the affected build ran fresh with no
failures. Scope and canonical link checks passed. See the same evidence
directory, shortprefix-red-focused.log, p243c-*.log and classesC-243.json.

**Field verdict · reject C.** Private text fields gave Firefox 14/16 on
Plasma XRDP and 15/16 on GNOME Wayland, Chrome 14/16 and 13/16 respectively.
There were seven failed rows and one Firefox/XRDP geometry block. In two
Chrome Wayland rows, the expected text was present at Space but the z probe
showed a continuation and could not confirm a committed letter. The GNOME
diagnostic lost some earlier preedit events. Keep those as observations
of the final text only. Do not equate the raw 56/64 with full acceptance.

A. Start with `testing ` in the first field. Tab to search, Shift+Tab back.
Place the caret at offset four. In Plasma Chrome, type `ult` and Space.
The verified base b3c292d5 leaves `testult ing `. Candidate C produces
`testгде ing `. The same experiment with `rfr` already produced
`testкак ing ` on the base. The legacy preedit received an empty local
tail after cursor movement. `exact_owned_legacy_preedit_is_current` in
`preedit.rs` tests equality with the owned composition. This does not by
itself prove a word boundary in the client. The layout selector has no
client caret or owner evidence and cannot distinguish this example from
a real first word. Do not promote the broader first-position rule.

B. In a textarea, type `строка`, Return, switch to US, type `ult` and
Space. In four private clients C kept `ult`, while the empty line followed
by `ult` passed. Firefox XRDP trace for trial 16 in td243-xfirefox-p243c
has enter_commit_passthrough, six local characters and seven observed
characters. The first US character followed printable_managed_commit with
a tail length of seven, then the Space handler fell back to the ordinary
commit. The nonempty Enter branch of `managed.rs` keeps the committed
word. The empty branch closes it. A pass-through Return is not proof of
a newline. Do not synthesize a newline or remove the ownership check.
The control with `rfr` also fails after a nonempty line on Plasma before
the change. Treat this as a separate field-boundary issue.

Both field issues need independent scoping before integration. No change
to composition, admission, verification, writing or desktop settings in
this experiment. Do not count TD-243 as a release fix. No installation.

See diagnostic243.json, td243-x*.fields, td243-t*.fields, the matching
scripts and cprior-contrast.log and ccandidate-contrast.log in the evidence
directory. The XRDP analyzer reports 14 unknown trace rows for each main
browser. It cannot analyze GNOME. The GNOME observations come from the
separate focused field, layout, decoder and IBus checks. Eleven successful
GNOME field outcomes lack a full preedit trace. Do not treat them as
verified hint rendering. The six-row comparison in Plasma Firefox resolved
the blocked geometry in a fresh session. Plasma Chrome went from 3/6 to
2/6. Plasma Firefox stayed 4/6, GNOME Chrome stayed 2/6. All three of the
latter decoder-only failures on each build lack a preedit witness. Retain
these results separately from the 64 trials above and the release matrix.

Rejected experiment archived as rejected-c/source-and-tests.patch in the
parent directory of the evidence. Both working copies are byte-identical
to b3c292d5 for src, scripts, graphify-out and active integration scope.
Keep all failing controls for the next field integration decision.

### TD-245 · real binaries in a private Konsole on Plasma X11

Installed files on Mini c1 were 1.0.173, daemon and IME were still mapped
to deleted 1.0.172 files. The read-only check reproduced the disagreement.
A private run used copies of these two executable pairs and the checked
1.0.174 artifacts. The verifier and refresh sources were compared with
the installed helper and its pinned dependencies. Both verifications of
the stale pair failed before refresh, as expected. With the foreground
Konsole and a passive buffer, the actual refresh helper changed both
PIDs, verified both loaded files, returned to the original IBus engine
and kept the XKB group. An immediate additional check did not restart
the processes. The X11 server used the XRDP keyboard. English y, 1223 and
1251 ms. Russian да, 1241 and 1242 ms. In Russian the same caller with
non-terminal input was refused before either restart. The two measured
steps per run are the 172 to 173 and 173 to 174 component transitions.

The private fixture simulated the logind record, systemd unit metadata,
cgroup label and process launch supervision. KWin, Konsole, IBus, the
two pairs of processes, executable file identities and input state were
real. This exercises the helper, separately from the shell transition
tests. It does not certify download, rebuild or a live update on c1. In
the first trial the fixture failed to reap children on its second step.
The successful rerun waits for terminated children before counting them.
The working login was left intact. Raw evidence and checksums are in
/home/ubu/.cache/lay/development/td245-20261220-TNRG3GkH/lab
(a.log, b.log, c.log, result.json, result-ru.json and blobs.sha).


## 2026-12-20 · TD-266 · Productive update repair · preflight a7f6bd1f

TD-266, user-requested installer recovery. On Mini Plasma X11 c1, Lay 1.0.173 updating to b3c292d5 stopped before the build. The optional pair called V90 was the old generation (9fd8c950, 44a20f7a). TD-223 refused it correctly but offered no supply path. The current generation is pinned by TD-007 and scripts/l2-package-contract.sh. No V90 assets in the public releases inspected on 2026-12-20.

Distribute both immutable production files with the release source. This gives verified Git, archive and local resume the same pair. Only install.sh --update requests repair from the resolver. An absent optional generation stays absent. Explicit overrides and non-owned locations remain read-only. Validate lexical identity, V13, and both production payloads before replacement. Replace the broken default pair together, verify at its final location, preserve unrelated files and roll back on a failed postcondition. Keep standalone verification strict. No global restart, configuration, training, scoring, field integration or release-policy change.

Use temporary homes on Mini for a prior-generation pair, one missing member, bad bytes, clean V13 alone, explicit paths, V9 incompatibility, damaged source and retained neighboring files. Exercise the update caller, strict standalone resolver, repeat update, package staging, architecture and changed checks. Confirm the real c1 installation separately. No production input-route changes. No need to rerun the browser gesture matrix.

Scope in docs/architecture/decisions/2026-12-20-repair-productive-package.json. Evidence in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td266.

TD-266 revision after two review passes. The first implementation returned the old model after XRDP had already restarted the previous IME. It could also skip a V9 receipt lost between validations. The existing XRDP activation stack must own model rollback between restoring files and starting previous services. Keep its process identity, guards, order, language and focus checks unchanged. Pass only the verified model contract to the existing installer. Revalidate the live pair with the strict repair binding. Extend the installer scope by scripts/compat/lay_xrdp_install.py, scripts/compat/lay_xrdp_refresh.py and tests/test_xrdp_install.py. Move the new repair code to scripts/compat/lay_l2_repair.py to share the same transaction. Test a late confirmation failure by recording the model inode and bytes seen when each IME starts. Test lost receipt after the initial check.

Review pass 1 (6/10) identified parent link traversal, a missing lexical receipt, and rollback after component failure. Pass 2 (8/10) identified a disappearing V9 receipt and the restart ordering on late confirmation failure. The revised transaction splits previous-service restoration from file rollback. Guards, session verification, layout selection and input routes are unchanged. No further review score claimed.
At /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td266/evidence/focus4 the original resolver rejected an isolated copy of the user's old generation. The new resolver restored both TD-007 hashes offline and left the next invocation idle. Ran 10/10 resolver tests, 10/10 updater install tests, 33/33 XRDP tests including the second confirmation failure. The failing service test doubles recorded both original inodes and bytes before restarting the old IME. The private checks exercise installer code. They do not measure typing or certify browser clients.

Mini changed run with the dedicated 20-CPU profile. /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td266/evidence/verify1/check.log includes 368 unittest executions and 3,691 correctness plus 36 package tests. These totals overlap the focused checks. No additive coverage claim. The Rust summary is under the checkout's target/test-lanes-results, not the shared Cargo compilation directory. Verify the timestamp and match the compact count before accepting it. No matching record for reuse on this worktree. Optional transition replay skipped for absent recent_actions.jsonl.
The first supplemental private packaging harness tried to read a binary as text in a desktop test double. Replaced that observation with comparison of hashes in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td266/evidence/prove.py. The packaging check with the real release binaries then passed, with service calls simulated. The two files extracted from this branch's Git archive match both contractual hashes. See /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td266/evidence/export-check.log. Source verification does not imply publication, physical input or launch from this new code in the live desktop.

## 2026-12-20 · TD-261 C · Word boundary and connected completion

TD-261 C on 22d9fb14. Isolated Plasma X11 Chrome, SPC01. The old branch at 34a87b2f has identical input sources. Its 10-case original result was Chrome 5/10, Firefox 10/10. In test|ing after horizontal navigation the owned preedit proves exactly the typed rfr, not that those letters form an independent word. The actual field contains adjacent letters. On Space the resulting unwanted testкак ing is visible. The same issue can occur on a fragment before Space. Variant A exceeded the default stack. B fixed the basic ten but took away the display identity used by connected preedit and lost the navigation epoch at an unhandled Backspace. Prior five-case repeat rprior261 was 3 PASS and 2 FAIL. The repeat rpost261 with B was 2 PASS, 2 FAIL, 1 BLOCKED. The blocked row failed to obtain the z suggestion for Tab. Reanalysis of both saved receipts is diagnostic only.

Retain B's boxed, bounded, read-only observer after passive navigation. Preserve the epoch for a client Backspace on that exact lineage, and reacquire on the next legacy word after local erasure. Only deny automatic actions at the Space application and fragment letter gates. No veto in preedit.rs or frames also used for display, Tab and explicit gestures. Reject unprovable Chrome boundary for a known oversized document or existing selection. No new authority, snapshot, writer, retry, timing budget or layout setting. Existing backend dispatch, active owner, observation identity, regular typing, held Shift, focus, hints, Tab, manual toggles, layout, verifier and executor stay in place. Shared integration is limited to the four declared engine source files and test, effective only on the KDE observer's negative evidence. Restore the exact 22d9fb14 code and bindings on rejection. No live install or publication.

Start with isolated active-word, explicit regression controls including the previous stack abort, test inventory and scope. Check Space, live fragment, held ownership and Tab, negative selection and text boundaries. Reuse 261-rchrome (5), 261-bchrome and 261-bfirefox (10 each) plus unaffected GNOME controls. Include Backspace and a true boundary. Follow dependencies for native gesture checks. Keep release and physical evidence separate. Stop changing this mechanism if it fails its controls and preserve all results.

Paths in docs/architecture/decisions/2026-12-20-chrome-cursor-word-interior.json. Evidence /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td261c-nMA1ZWai. Prior evidence in /home/ubu/.cache/lay/development/td261return-20261220-68JZez3w/evidence, Mini seq/td261-* and /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/task-td264-20261220-VRnc5sZC/td261c-nMA1ZWai/preflight. Original IME 10715d3a, B cc87de8d. The private launcher, version, profile and full application identities are in refresh-td261-*.inputs.sha256. No claim about the user session.

### TD-261 C · discriminate adjacent words after a literal commit

The earlier diagnostic on rprior261 only pressed z and erased it after accepting the first insertion. A second automatic action is a different control. Review located unconsumed text to the right of the caret after the first commit. On the existing 261-rchrome actor, try a second automatic letter sequence before that same right neighbor with no intervening arrow. Contrast a real end-of-field. Reuse pinned B (cc87de8d) for the first two-word Space proof and 1.0.175 (10715d3a) for the Tab control. Keep the primary five rows intact. Hypothesis: the first literal Space in B passes but the second rfr before ing is still replaced. Service, focus, layout, timing and character checks remain in the actor. A selection or size error occurs before final field validation and must stay unknown. Reject that part of the draft regardless of the two-word result. No new read authority. Diagnostic protocol, Mini seq/261-repeat and the same private worker.

### TD-261 C · Repeat after Space and Tab

The four-case repeat control proved both transitions in Chrome. B (td261-repeat-cprep261) kept the first rfr but changed the next rfr and ghbdtn before ing. 1/4 PASS, 2 FAIL and 1 BLOCKED on the known missing suggestion. The first checksum command used the wrong working directory for the two relative installer paths. Rechecked the entire witness in the actual launcher directory, X/work, successfully, then analyzed the same retained observations. On 1.0.175 (td261-repeat-cpre175) the first two failed at Space and testzoom rfr ing became testzoom как ing after Tab. 1/4 PASS, 3 FAIL. The control at the genuine end passed on both. Extend the single-use caret recheck after a confirmed insertion's literal Space or accepted Tab. Do not copy the negative result to another word. Observe the actual field afresh. Preserve the existing key handler and completion acceptance. The initial focused source suite passed, and the isolated removal of just the Space veto caused the new regression to fail with как instead of literal rfr. Early review found a risk of using rejected size or selection observations before final field validation. Keep them unknown. Unverified documents above 4096 characters and nonempty selections remain outside this repair.

### TD-261 C · Qualification on Mini

On 22d9fb14 the existing managed owner now vetoes only automatic application when a fresh bounded observation confirms an insertion adjacent to a letter after passive horizontal navigation. The normal completion frame remains available. A following word after a literal Space or accepted Tab gets a new observation, with no inherited verdict. No new edit authority, keyboard route or GNOME provider. Selection, timeout and document sizes over 4,096 characters cannot supply this negative evidence. Their existing behavior is unchanged.

Evidence root /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td261c-nMA1ZWai. The independent review found the selection/size and repeated insertion risks before qualification. The final review of the revised code gave 9/10 pending actual browser observations. Active-word 14/14, focused IME 55/55, stack control 1/1, full affected development gate 3,728 fresh, 0 reused, 0 failed. Removing just the Space veto in an isolated copy failed with как instead of rfr. See evidence/guard-red, evidence/focus3 and evidence/changed1. The dedicated 20-CPU profile ran with 20 jobs and serial stateful tests.

The isolated optimized build in evidence/p261c has IME 863e87fbe16d4d8ed22c0b0a1869160959141ae7481bc4ed5d7a21170cf7ebc7 and daemon c7885e70d9a7841b422dc69d405739f49352375400878174b28bfc7265d6c11b. Chrome on private Plasma X11 with the XRDP keyboard changed from 9/19 to 19/19, Firefox stayed at 10/10. After A → B → A and test|ing, rfr produced testrfr ing and z Tab then rfr produced testzoom rfr ing with exact separators. At a separate word boundary rfr still yielded как. The 25 Chrome observer records including decoder probes measured 15.85/17.76/17.77 ms at median/p95/max. None appeared in Firefox. Plasma key release to first stable match in ms. Space 25/25 at 12.84/13.92/13.98, second Space 4/4 at 12.93/13.25/13.25, Tab 4/4 at 12.85/13.09/13.09. No latency threshold or claim of improved speed. GNOME Wayland controls 4/4 Chrome, 6/6 Firefox by actual fields and probes. The XRDP-only analyzer does not cover GNOME. Two Firefox tail excerpts were empty despite a verified preedit suffix, caret and decoder. TD-263 remains open. See observations.json, native-boundaries.json, validation.md and evidence/native1.

Double Shift protocol and cadence per client in metricsC.json and evidence/matrix1. 60 cells each on normal, private and fullscreen. Chrome 120/120, Firefox 119/120 plus 1 BLOCKED. Chrome roundtrip 120/120 timings at 47.17/59.51/80.94 ms, rapid 300/300 at 17.87/50.27/71.30 ms. Firefox 120/120 at 57.73/104.49/120.02 ms and 295/300 at 82.02/95.29/121.13 ms. Start intervals over 240 gaps each were 329.07/330.48/333.30 ms and 328.72/330.76/334.42 ms. All rapid positions and decoder probes in the successful rows matched. Diagnostics retain original client verdicts. UNKNOWN_TRACE_ROWS limits causal claims. The normal Firefox email row after Space is still BLOCKED on the fifth DOM/native sample. See TD-269 and evidence/extra1/td269-email-em269.fields. Independent four-case check passed 4/4 without needing a fresh sample. This does not reclassify the first run.

The extra Plasma series in evidence/extra1 passed 12/12 Chrome and 13/13 Firefox. Included checks for unaccepted suggestions and accepted Tab in rich and iframe fields, two gestures after correcting првиет and ghbdtn, text, caret and next-key probes. The local SSH wait ended early. The original Mini process finished all batches, recorded in progress and job.log. No second launch. No production installation, physical keyboard acceptance or release.

### TD-267 · Plasma editor observations

User-reported visual defect in Kate belongs to part three of the active-field contract. Functional DS15/DS16 or TAB01/TAB02 success is insufficient to qualify the appearance. On Mini v1.0.175, 10715d3a, stock KDE tray 8c774951. Private XRDP X11 with the current Russian and US layouts, isolated profiles. Compare before Tab, after acceptance and the first Double Shift for each of the five installed graphical text editors. Preserve the actual presentation and count each sequence once.

The comparable controls are in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td261c-nMA1ZWai/evidence/editors3/td267-{katec,kwritec,gnomec,writerc}-ec267.fields and editors5/td267-gedite-ee267.fields. The original run used a count in the footer where the analyzer needs a list of physically held keys. Discard that footer as evidence. Final runs checked the X11 keymap. XRDP analyzer warnings UNKNOWN_TRACE_ROWS preclude using those reports alone for causality. Writer was read with its own view cursor via an isolated UNO pipe after the stock accessibility tree exposed no focused editable paragraph. The gedit sandbox needed a private null device at /dev/tty for the nested stock icon loader. Retained all failed preparations, including the diagnostic name collision, in editors1 through editors4. No desktop profile or service changed.

Kate and KWrite 8/8 each. On the first and second word both correctly accepted Tab and converted the full word twice. The rendering is wrong in both. The projected suffix on the second word is about 4 pixels narrower and 1 pixel lower than the accepted form. White on the off-white current line barely distinguishes the background. Width is approximate at the glyph boundary. gedit, GNOME Text Editor and Writer 3/8 each. 25/40 PASS, 15/40 FAIL. All 10 direct Tab acceptances were correct. The first Double Shift after Tab failed on six of those. In two GTK DS15 cases the frame already shows ghjd while the committed text observer reports an empty field, so the failed sequence cannot establish that the letters were lost. TD-270 preserves this distinction. See /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/editor-summary.json, screens3, screens5, early and input-plan.md.

### TD-268 · Browser suggestion coexistence

Original Chrome release, same exact profiles and launchers. In an ordinary field and a collapsed search combobox with aria-autocomplete=list, Lay offered ерка and Tab accepted проверка. The actual expanded list in the same local fixture showed two offers at once. The AT-SPI state differed by EXPANDED while attributes stayed the same. In the upper address bar Ctrl+L selected the private URL, the next four letters produced Chrome's own Google Search row. The Lay frame was empty. More than one accessible entry claimed focus. Keep the upper bar BLOCKED for unambiguous attribution. No search was submitted. This tests browser UI and a local page, not live Google website behavior. Original fields in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td261c-nMA1ZWai/evidence/extra1/td268-list-ed268.fields and editors4/td268-bar-ed269.fields. Screen captures in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/chrome/shots and screens4.

### TD-268 · Plasma Chrome publication decision

Base bf828919. The existing preedit publisher lacked a signal that the Chrome search combobox already had an open list. Check the same focused KDE window and field with a shared 32 ms observation deadline before showing a suffix. Use metadata only, without reading field contents. Only positive evidence can suppress an offer. The optional KDE tray switch enables competing offers. No new observation loop or delivery authority. Source and binary manifests in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/coexist/evidence/p268c. Final Mini gate in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/coexist/evidence/c268gate/SUMMARY.json, 3,734 fresh passes. Earlier candidate runs stay separate.

Private Plasma X11, actual Chrome with a local test page and synthetic input. Default 5/5, opt-in 5/5. With an already expanded search list the page received one Tab and retained “привет пров”. Opt-in accepted the Lay suffix with one separator. Ordinary field, closed list and return to focus remained useful. Late expansion at 700 ms after typing failed, both offers visible, Lay took Tab and the page saw zero. TD-271 is a lifecycle gap beyond the publication decision. The separate original address bar observation had ambiguous focus and remains BLOCKED. No claim for live Google results.

Independent controls on this candidate. Five Plasma terminals with Bash passed DS15, DS16 and TAB01–03. DS04 checked “првиет” with Space, fresh 0/1/2 gesture runs and a final probe letter. WezTerm retained “привет я” on undo. Kitty, Konsole, GNOME Terminal and Ptyxis retained “првиет я” on redo. TD-272 covers the five failures. Chrome and Firefox search on Plasma each passed 5/6 with DS04 blocked by the initial “превет” correction (TD-183). GNOME Wayland TAB01/02 in both browsers inserted “проверить” instead of “проверка”, including after “привет ”. Four failures before subsequent gestures, TD-273. No attribution to this diff without matching baseline evidence.

On the test binary, 45 pass, 10 fail, 2 blocked across 57 cases. Source of counts /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/coexist/combined.json, individual receipts in evidence/c268native, c268terms and c268control, original frames in /home/ubu/.cache/lay/development/td264-20261220-VRnc5sZC/td267-IwPmH2SS/c268shots. The earlier editor study and address bar are outside the 57. No physical acceptance, installation, push or release. Paused by request.

### TD-274 TD-275 TD-276 TD-277 TD-278 TD-279 TD-280 TD-281 TD-282 · Process preflight · 2026-12-20

Owner scripts/lay-work.py, base e4543ebb, codex/lay-model-repair-20261220. Current role accounting leaves rates, missing intervals and outcomes to manual reconciliation. Two prior measurements left 45 main calls between them. The 268 resume snapshot warns MISSING_BASELINE for a recorded branch/base followed by the checkout. The next-check advice is read-only. Work is repeatedly split between dispatch, waiting and reporting.

Use the existing chronological usage reader and registry. Price observed model records only from explicit input. No guessed pricing, remaining allowance or savings claim. Share one cost for a shared interval. Keep compact task inputs and rejected hypotheses with provenance, compare declared file and resource sets before concurrent work, return review findings to the author. A single explicit dispatch may call the existing dev-check check with its normal worker lease. Require its receipt, preserve failures and reject drift, incomplete, untrusted or blocked states. Never run suggested arbitrary commands. Keep all private histories, counters and host data outside Git. Avoid a parallel task/status database (stale authority) and a second job runner (lost lease, unsafe reruns). More manual arithmetic would leave missing records invisible.

Scope AGENTS.md, DEVELOPMENT.md, tech_debt/README.md, this experiment log and lay2-handoff.md, scripts/lay-work.py, scripts/lay_usage.py, scripts/lay_cost.py, scripts/lay_cards.py, scripts/lay_batch.py, scripts/lay_report.py, corresponding tests/test_lay_{work,cost,cards,batch,report}.py and standard generated graph products. Protect existing commands and default reports. Costs include local scanning and small JSON parsing. Do not retain prompts or raw logs. Tests cover observed counters, refusal on missing or conflicting data, mixed scopes, stale evidence, first failure and success. Validate on a private Mini with one remote lease and independent review. This is developer tooling. C01 and C10 evidence only. No ranking, learning, deadlines, model or package load, runtime caches, verifier, user keyboard, IME route or release changes. No input matrix is warranted. On rejection remove the optional commands and rules together, preserve the register and evidence.

TD-265 dependency found during TD-277 preflight. Extend the exact scope to scripts/dev-check.py and scripts/check-lay-tests.sh to include the Python regression files in both existing self-tests. Bind this tooling-only change in the active scope and the task evidence ADR. No skips in broad or release verification.

Review before dispatch. Include scripts/lay_progress.py in the scope for a paused task in the recorded Markdown heading. The initial caller of guide lacked the explicit paused and feedback arguments. Confirmed in signature-red.log and guarded by the actual function signature. Recheck against the real worker and do not infer acceptance from the stub.

### TD-274 TD-275 TD-276 TD-277 TD-278 TD-279 TD-280 TD-281 TD-282 · Evidence

Map @e4543ebb scripts/lay-work.py → scripts/lay_cards.py for declarations, scripts/lay_progress.py → scripts/lay_batch.py → scripts/dev-check.py for the existing worker. scripts/lay_usage.py → scripts/lay_cost.py → scripts/lay_report.py for private summaries. Tests in tests/test_lay_work.py, tests/test_lay_cards.py, tests/test_lay_batch.py, tests/test_lay_cost.py and tests/test_lay_report.py. The experiment is developer-only and carries no product fix or release credit.

Earlier parser rejected the existing baseline with checkout path. First dispatch stub masked missing pause and feedback arguments. A compacted event without a token row disappeared in grouped counts. The previous heading reader missed a paused TD. All four failed on the earlier code, with red.log, signature-red.log and review-red.log on the private worker and a preserved copy beside this series. Stop before a second dispatch when the first verification cannot be recovered. The agent counter originally found 23 control operations. Including the three observed model-list requests recovered all 26. Do not infer agent overhead, saved work or model identity from tool names.

Two same-baseline implementation scopes covered accounting and task declarations. Parallel scope comparison on their files allowed shared reads, blocked read/write and same-session GUI conflicts and rejected stale bytes. Reviewed assignments also bind branch and checkout. First review found a missing verification call argument pair, pause, binding, TD alias, compaction, incomplete outcome and status issues. Sent bounded feedback to the same authors. Independent recheck found no remaining blocker on those points. Review sign-off remains independent of the card. Preserve the review roles and avoid another full-log read after a verified receipt.

Mini, private development worker, dedicated-20cpu with 20 jobs and serial test threads. All 49 focused tests passed. The integrated self-test discovered 236 including those 49, 235 passed and the separate live cgroup test was skipped. Architecture graph check passed. Worker /home/ubu/.cache/lay/development/run-tgp6e0g_/RESULT.json recorded 3,734 fresh passes in the correctness and package lanes. End-to-end dispatch 565.2 seconds. A second call on the same bytes returned ALREADY_CHECKED without dispatch. This compares against an actual completed snapshot, not an incomplete job. The next step for TD-265 is a proven tool-only selector. No changes to input, no client rerun, no install, no release.

Main private evidence /home/ubu/.cache/lay/development/td274-282-20261220-LwjwY3WF. history.json matched the prior 1,197 calls and 2,303.0962325 estimated credits including an unassigned 45-call interval. series.json covers task start through 19:36:01 Istanbul, before writing this note. With the same illustrative rates, 209 calls including seven implementation/review turns across three child sessions cost 335.7469825 estimated credits. The same counts entirely priced at Astra rates would cost 419.1712. The 19.90% difference measures repricing of identical tokens. It does not measure a causal change in productivity or remaining allowance. Average main cached input per call rose from 167,217 to 170,680 on dissimilar workloads. Use a short card first and retain only the distinguishing evidence. Revisit high context if comparable series do not improve. Never use cost alone to approve or skip a check.

### TD-272 · Plasma terminal undo observations — 2026-12-20

Preflight. Baseline f0b03abc, codex/lay-model-repair-20261220. Test evidence only. Allowed tracked files at this step are this log, tech_debt/README.md, docs/development/lay2-handoff.md and tests/manual/window_checklist.md. Use the private TD-268 terminal fixture on Mini in an isolated profile. No change to C01–C10, settings, installation, release or desktop input. Evidence root /home/ubu/.cache/lay/development/td272-20261220-RCce022w. Worker /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td272-RCce022w. Source guard ran active-word first, 14/14.

In the preserved Kitty recording the third independent line received full_no_apply with reason rank after undo on the second line. Then take/missing and a normal layout change. Test the hypothesis of history-dependent ineligibility by replaying the same three lines and changing only the order of the gesture counts in fresh processes. A committed probe from an adjacent line cannot establish the precondition for this line. WezTerm showed a correction and a stored pair, but its log lacked even a first matching undo RPC. Keep the two classes separate. Compare candidate p268c with the earlier build and the same controls. Observe both intermediate screenshots, status, active group, engine, final probe and Bash receipt. Do not treat missing correction as proof of a redo bug or PASS. No change to learning to make a repeat test pass.

TD-272 field-integration preflight addendum. Same starting commit. Authorized KDE Plasma X11 WezTerm/Bash Double Shift after spelling only. Exact files in docs/architecture/decisions/2026-12-20-wezterm-spelling-observation.json and active-field-integration-scope.json. The shared state.rs seam is restricted to validation of a present KDE manual terminal line. Preserve all other callers and GNOME. No changes to correction, learning, activation, daemon, physical gestures, ordinary writing, Tab, Space or installation. Original checks on p268c and release-175 confirmed the first failure in both builds. A fresh 0/2 sequence in Kitty showed two undo events with a changed first frame and restored second frame. WezTerm showed zero changes on both frames, zero undo and a spurious final-text PASS. See first/ and compare.py in the private worker. Preserve diagnostic-only original counts and require per-gesture evidence.

Dependency review before implementation. The existing stage_kde_correction_return in kde/correction_return.rs only remembers native terminal fields. A WezTerm XIM line is deliberately temporary. Extend the KDE record to carry a pin for a fresh read of that same Bash line and never a second undo owner. Include the type export in window_interaction/mod.rs and the inverse-only condition in shift.rs to prevent ordinary projection on a denied undo. No new gesture detection or readout of non-test input. Calls from other desktops retain the prior branch. The candidate must prove a WezTerm 0/1 reversal, 0/2 pair and adjacent controls. Additional finding on the previous build, WezTerm c/e omission emitted ASCII without any trace, which calls for confirmation of XIM activation separately.

TD-272 A review. Source compiled, eleven scoped tests green, yet inspection found a missing bridge guard at the first read and recursive access to the shared undo mutex on repeat. Reject A. B passes one inert local observation request through window_interaction/authority.rs to the existing manual-line stage under the bridge guard. Include kde/native_document/tests.rs for its corresponding negative call. Restrict proof to the recorded line, same focus provider, unexpired dispatch and non-wrapping target. Preserve existing locks and deadlines. Do not retry A as a working candidate.

TD-272 B on the same actor (cb/). Accepted first undo on both widths. The second returned status 2 and take/missing without a restore event. The first changed frame remained on screen. Check whether the validated spelling pair, epoch or admission ceased to match after publish_tail_handoff. Limit new traces to flags, stage and rejection reason. Prior dispatch diagnostics reported missing row-level native traces. Supplement with the saved per-step event counters and frame differences. Synthetic evidence only.

TD-272 C. Same cc/ actor stopped after first undo. The isolated trace recorded live=true and epoch=false at pin_rejected. state.rs publishes the verified replacement, then layout_sync.rs can publish it again when automatic following is enabled. Both operate inside the same bridge. D binds the inverse to the actual new epoch and exact settled shared tail of this path and original token, as in the other terminal path. Test the enabled and disabled publication counts. Preserve ordinary layout synchronization, including shared layout_sync.rs unchanged.

TD-272 D, d9449db358e5 debug, g and h. Both widths now produced a changed first frame and a pixel-identical final frame with two released operations and a Cyrillic probe. Trial i returned ghbdn without engine events. Use the same binary and actors with a passive XIM selection-owner observation at launch and ready, and private WezTerm debug labels. Compare a first undo, a prefixed line, four turns on one line and ordinary layout/Tab controls. Keep the failed raw launch and distinguish initial XIM from edit authority. This continues the TD-175 launch question without changing desktop or startup settings.

TD-272 review B and verification plan. Corrected the new deadline fixture to use the owned active composition dispatch actually used by XIM. The focused run now passes 14 WezTerm checks, 2 correction-return checks and 4 Chrome native-document checks. Discovery found exactly four new tests and no replacement of old tests. Recorded them via write-manifest. active-word 14/14 after registration. Independent recheck found no remaining blocker. An active terminal resize between the two pane reads now rejects an ordinary WezTerm gesture when the column count changes. Keep this refusal since character width and wrap safety depend on that measurement. No route changes for GNOME. For final verification compare new release-profile artifacts across five Plasma clients including 0/1 and 0/2 on separate profiles. Also check the window control and each visible transition in the two browsers given the shared request parameter, the projection control and pending Tab. Preserve startup failures under TD-175 and any differing candidates under the existing TD for those.

### TD-272 · Plasma spelling and separate control findings

Mini, private Plasma X11 XRDP. Same 1.0.175 version label on separate binaries. Local evidence /home/ubu/.cache/lay/development/td272-20261220-RCce022w/proofs. Worker /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td272-RCce022w. The final and extra directories record the executable hashes, actor input digests, configuration and observed fields. Preserve raw/refresh-td272-*-tray.log alongside rows.json. Reports from the terminal actor warn about missing standard END and unknown full trace coverage. Use each bounded RESULT, actual Bash line, separate zero/one and zero/two counts, frames and event evidence. Do not extrapolate to a full window matrix.

Hypothesis for the auxiliary WezTerm checks. DS02, DS15 and DS16 on e34f10b97001 in weztermo-watch returned the correct text and next key, but the actor required a new engine for an active word. TD-172 distinguishes composition from committed text. Apply the existing browser_ime_kde_layout observer and xrdp_focus monitor on the same actor to match the actual plan, execution, reply, group and both InputMode publications to each gesture. Preserve original failures. Separately observe XIM creation and focus before a first omission. The server selection survived both failure and success. Context 1 versus 15 in weztermn-watch and weztermo-watch is a clue only. Test without editing launchers, service settings, runtime code or the window's input route.

A diagnostic cannot infer which word was refused if the counters include both rank and authorization. The earlier word in «мир првиет» can be skipped. Keep that evidence indeterminate and check the frames directly. A four-turn control is outside the standard 0/1/2 counters. Inspect all four states separately. After test discovery, recheck both manifest and known_failures bindings before the combined check. The initial gate caught a stale SHA after adding four tests. The exception set is empty and its historical observation is unchanged.

Mode observer refinement. In the first auxiliary run weztermr-mode the XIM connection created a context but no FocusIn was observed before typing. In weztermt-mode the active context and both English publications were present. The first trace read after 350 ms was incomplete. A later plan included ghjdghjd from two rows, so no independent direction result can follow that incomplete read. src/debug_log.rs batches active writes on a one-second interval. Reuse the actor and mode verifier with passive collection through the first completed RPC, unchanged key timing and sampling, and refuse a row without an XIM focus receipt. Keep the 5 BLOCKED and 1 FAIL as diagnostics. In wezterms-mode one omission reversal yielded «привт я». Its intermediate frame matched the first of two turns in weztermh-qual. Neither this control nor confirmed server availability cancels the startup failures.

TD-272 result, 20 December. On the old IME (first/td272-weztermb-pair.fields and -rel.fields), two gestures left «привет» without either undo. In first/td272-wezterma-ord.fields one gesture did nothing. In contrast, Kitty in first/td272-kittya-ord.fields first undid the correction, then the third line did not receive a new correction. Its two gestures had no confirmed correction to undo. Other terminal controls passed clean two-gesture comparisons without a change to learning. Do not equate history-dependent rejection with a lost second gesture.

The final release-profile IME SHA-256 e34f10b97001a66d738f7ddf67a632ba646d6f8b428f21f43f5ff49f5d76f9c6 and daemon feec6968e9e9dfeaff8a14db60985defbe567ae021b34d9c83608c8dc4713447 were staged in the worker only. DS04 transposition in WezTerm, Kitty, Konsole, GNOME Terminal and Ptyxis with Bash gave 10/10 independent 0/1 and 0/2 series. Initial «привет », then «првиет », then «привет ». Exact intermediate frame matched the single-turn case on every terminal and the typed probe yielded «я». GNOME Terminal's last frame differed only in the cursor region. See final72.json with final/*.fields and raw frames. Extra omission cases 1/2 in qual with ASCII on startup. The independent single-turn control also failed in weztermn-watch and passed in wezterms-mode with a matching first frame (omiss72.json). Keep both failures under TD-175. The prefix «мир » remained and four successive changes in one row each changed the expected pixels. See adjacent-frames.json. The actor tags that four-turn row s2, outside standard diagnostic counts.

WezTerm auxiliary controls in extra/*watch.fields gave 6 PASS and 4 FAIL out of 10 including the startup failure. DS05 and TAB01/02/03 passed. The three early engine-only mismatches were inconclusive. The first mode probe (mode/*.fields) gave 1 PASS, 1 FAIL, 5 BLOCKED out of 7 as explained above. With a focus receipt, fresh trace through RPC completion and the project's existing mode verifier, DS02/15/16 in forward and reverse order passed 6/6 in late/*.fields. Every one of the 18 gestures was active composition. The selected engine stayed lay-ime-ru. KDE group and Engine and Panel InputMode followed each actual direction, including English. Bash readback including the decoder key matched. Such retention is required only while composing. Keep old verdicts intact.

TD-283. In the single plain text field on Mini, Plasma Firefox and Chrome passed DS04, DS02 and TAB01, 6/6. GNOME Firefox and Chrome each passed DS02 and failed DS04 on the second gesture, 2/4. Both had corrected «првиет » to «привет » and returned «првиет » on the first gesture. Instead of the corrected spelling, Firefox kept the typo, Chrome produced «ghdbtn ». Both switched from double_shift_auto_undo to double_shift_defer_exact_ime_tail. The pre-change IME eab84327bea2 reproduced the same states, text, modes and delegation (extra/*gbase.fields versus final/*-web.fields). This narrows the next investigation to GNOME's confirmed return and second gesture. It does not establish a cause. No browser adapter was changed. Do not combine these controls with the full browser matrix.

The only newly authorized terminal case uses the existing spelling record and a fresh observation of that Bash line. A new request passes through the shared bridge and manual input path. No new input owner, executor or fallback. Resizing the WezTerm pane between reads can now refuse an ordinary turn. Independent review rejected A and found no remaining blocker in the revision. No interactive installation, hardware acceptance, performance claim, GNOME fix or public release. The later change to offline diagnostics and its generated graph has no changed input source. Preserve the stated executable hashes for the actual client results.

Final source evidence in the same private proofs directory. The old diagnostic failed both new subcases in mixed/red.log. After repair 15/15 passed in mixed/green.log. Replay of the prefixed line stayed indeterminate while the normal two-turn line kept its event evidence. Independent review of the diagnostic found no blocking issue. Active-word 14/14, WezTerm 14/14, correction return 2/2 and the Chrome native document controls 4/4. The architecture graph refresh completed. See mixed/refresh.log. The final development run complete/SUMMARY.json reports 3,702 correctness and 36 package passes, 3,738 executed, zero reused, zero failures, 499.303 seconds. complete/check.log has the check of library and binaries and 235 of 236 Python self-checks passed with one opt-in skipped. No recent actions were available for the separate replay.

TD-265. Compare gate2/SUMMARY.json (500.685 s, missing_record) to complete/SUMMARY.json. In the second run reuse_changes records scripts/native_diagnostics/xrdp.py and tests/test_xrdp_diagnostics.py as shared inputs. The change to generated evidence also affects consumers through their executable or source. Investigate these causes separately and preserve exact dependencies. No test selection rules changed. The new tests retain all previous cases and zero allowed failures. Keep the two source runs, auxiliary diagnostics, earlier images and publication checks separate.

### TD-283 · GNOME browser spelling return

Baseline `cc899075`, branch `codex/lay-model-repair-20261220`. Scope and protected
paths are fixed by [the GNOME decision](../architecture/decisions/2026-12-20-gnome-browser-spelling-return.json).
Private Mini run `/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td283-20261220-5FOaXXji/prior` reproduces both original and
shorter typos in Chrome and Firefox. All four first undos succeed. The next gesture
falls through to layout delegation with no inverse. All four ordinary layout
controls pass. Pre-edit active word passed 14/14. Firefox sometimes omits the
same-length callback. Check whether a field-bound observation can rearm the
existing undo slot. No new mutation route or change to KDE, admission policy,
verifier, ordinary typing, layout, services or installed files. Discard the private
candidate on cross-field writes, lost controls or incomplete evidence.

TD-283 first source attempt. The manifest initially refused discovery with
exactly three new tests. Registered all three, checked all previous rows in
order and retained zero allowed failures. Active word passed 14/14. The first
GNOME stale-receipt test hung while consuming the stored inverse. Its shared
validator called exact_replay_scope_pair under the same mutex. Terminated only
that private test process. Move the shared replay check to the unlocked probe.
See the Mini run above under `first`, `manifest/gnome.log` and `manifest/wait.txt`.

TD-283 early risk review. The first unlocked source passed active word and
three new tests. The neighboring source filters passed 2, 109, 44, 14 and
7 tests respectively, with overlap. Two stronger tests then failed in
`review-red/gnome.log`. A stale revision could delegate the same gesture and
a selection followed by matching text could rearm the inverse. Capture the
spelling-only disposition before deferral and require the very next observation.
Also check a delayed second gesture in Firefox. Probe the pinned document inside
the original observation deadline without extending it.

TD-283 B. Both strengthened regressions now pass with the roundtrip and
14 active-word checks. TD-285 came from the requested affected IME closure.
`b/affected.log` rejects test:autocorrect_failure_groups with zero executable
correctness/package rows. This target contains one ignored audit. Run the
entire executable closure including the 25 other integration targets. Keep
the normal full discovery and development gate.

TD-283 B2. The protected IME closure aborted during
`td121_repeated_closed_source_retains_scope_across_delayed_erasure_receipts`
with stack overflow in the real delayed handoff test. See
`b2/affected/logs/process/bin-lay-ibus-engine-926b545ffba8e461.log`.
Keep the undo future off the enclosing async stack. Do not adjust thread
limits, workload, test or runtime authority.

TD-283 C. With the recorded undo future boxed at both calls, the default-stack
delayed erasure case passes unchanged. The same candidate passed active word
14/14, the three regression tests including both review cases, and all 1,401
selected IME and integration checks in `c/affected` on Mini. These sets overlap.
No browser or physical acceptance inferred from source.

TD-283 C native verdict. In `cfirst` Chrome passed both typos and both
layout controls. Firefox passed the transposition and all three controls.
For the missing letter it sends an owner-matched Reset between dispatch
and the exact callback, so the existing manual entry correctly refuses
the unbound old token. After a two-second pause a same-length result can
reach the stale postcondition deadline. Remain within the existing decision
and file list. Bind at most one authenticated Firefox Reset to a staged
receipt before observation, with no change to KnownStart. Require the exact
field identity, text and caret before the recorded inverse. Recheck only
an in-flight result in Firefox under the one existing transport deadline.
No retry of any edit.

TD-283 D. `d/affected` passed 1,401/1,401. Active-word 14/14 and the three
expanded unit cases also passed. Synthetic reset coverage starts at the
owner-matched hook, with single, repeated and unrelated tokens. Private GNOME
Wayland browser run `dfirst` with development IME `7df771f34a1705cb18033179dc7236fecf852451349ea24aeb4d64126ae582e5`
passed 10/10 including the two previously failing second gestures. Preserve
these results separately from the optimized candidate and wider controls.

TD-283 D optimized and second review. On GNOME the text, original length
change, delayed return, four gestures, prefix, textarea and iframe runs
passed 28/28 including ordinary controls. Both extra Tab trials expected
«проверка » but already showed «проверить» before Tab. Keep these two FAIL
results intact in `webD` and check against the actual suggestion independently.
The second reviewer found native_selection_present returns before the snapshot
exists. The new negative control failed on D with the extracted result handler
in `selectionRed/gnome.log`. E retires the pin on every refused result except
a transport deadline. No additional timeout, input method or text route.

Map @cc899075 src/bin/lay_ibus_engine/committed_tail.rs → undo_recorded_ime_autocorrect → src/bin/lay_ibus_engine/gnome/correction_return.rs → src/bin/lay_ibus_engine/window_interaction/observation.rs → src/bin/lay_ibus_engine/tail_memory.rs → src/bin/lay_ibus_engine/shift.rs → src/bin/lay_ibus_engine/gnome/correction_return/tests.rs
The same undo slot survives only observation of the exact inverse in the original
field. No candidate generation, new write or change to the gesture detector.

TD-283 E. Final Mini source checks `gateE/SUMMARY.json` 3,741 executed and
passed, 0 reused, 0 failures, 500.21 s, including 3,705 correctness and
36 package checks. Missing previous record. All three strengthened tests pass.
Optimized IME `76ff021b5becc75879b0891800bfda0821950318c6c092a64871ca7357cef187`.
In GNOME Wayland `webE` the transposition, omission, 2.05 s delayed gesture,
four gestures, prefix, textarea and iframe-input all passed in Firefox and
Chrome. Across both, 14/14 correction rows and 14/14 ordinary DS02 controls.
`plasmaE` 5/6. Chrome refused DS04 before the changed code. Diagnostic
`bridge_admission` marker unsettled_callbacks with 18,453 μs left. The fixed
paired follow-up on the previous and current images passed 6/6 per image,
including the unchanged KDE Tab and DS02 controls. Keep the earlier refusal
as TD-286. TD-287 concerns the first gesture during a live suggestion, where
the projected text arrives with the desktop source and input mode disagreeing.

TD-283 separate hint controls. In each GNOME browser the fixed TAB01
expects «проверка» when «проверить» is offered. Keep FAIL. An independent
comparison against the actual first-word preedit confirmed the accepted
text, two inversions and next character. TAB03 passed in each. DS15
changed «пров» to `ghjd`, but CurrentLayout and IBus still showed
`lay-ime-ru` while the input mode showed US. DS16 and TAB02 remained
BLOCKED per browser because the preedit trace ended with clearing the
first word. Separate diagnostics in `witnessE` preserved these statuses.
All six diagnostic text sequences completed, with the mode discrepancy
also seen on the second word. Check TD-263, TD-273 and TD-287 separately.
These runs neither prove visual hint quality nor count towards DS04.

TD-283 ordinary switches. First fixture `normalE` admitted 12 rows and
blocked 68 at setup after odd bursts left the previous field and mode
active. Preserve this run. In `normalX` the fixture clears prior text and
verifies the starting RU state between independent cases. No change to a
gesture, assertion or runtime. First private Chrome attempt in `modesX`
produced zero rows before input. Chrome exported the command line as a
single string. The fresh `incogE` fixture checks whole tokens in that
representation as well as native argv, matching the foreground PID,
executable, private profile and exact `--incognito` argument.

TD-283 final private verdict on E. Each GNOME browser passed 40/40 normal,
40/40 private and 40/40 fullscreen DS controls. Ten fields, active or
Space-terminated text and two gestures or five per burst give 120 unique
rows per browser. All 180 decoder checks per browser also passed. Over
120 ordinary gesture intervals per browser the recorded median and p95
were 61.2 and 97.3 ms for Firefox, 88.1 and 108.3 ms for Chrome. The 300
burst intervals per browser gave 37.4 and 89.2 ms for Firefox, 79.4 and
89.3 ms for Chrome. These are fixture observations, not end-user timings.
No double counting of setup attempts, diagnostic retries or adaptive rows.

Accept one GNOME browser spelling-return fix for the batch. The same
four DS04 reproductions went from 0/4 to 4/4. The extended verification
covers 14/14 DS04 rows including those four. The implementation uses the
existing pending inverse after confirming the edit in the same field.
No new text writer, verifier authority, learning policy or desktop
dispatch. Private synthetic input in real applications on Mini, no
physical keyboard acceptance, working installation or public release.
Receipts on t480 in `/home/ubu/.cache/lay/development/td283-20261220-5FOaXXji/evidence` include
`summary-283.json`, `gateE/SUMMARY.json`, `optE/source.sha256`, `prior`,
`webE`, `plasmaE`, `paired`, `witnessE`, `normalE`, `normalX`, `modesX`
and `incogE`. The Mini fixture and binary hashes remain under
`/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td283-20261220-5FOaXXji`.

### TD-286 · Plasma late press before spelling undo

Integration d411ed1b, clean codex/lay-model-repair-20261220. For scope,
authorized files and protected owners see [the decision](../architecture/decisions/2026-12-20-kde-late-legacy-press.json).
Unchanged installed files recorded separately in `/home/ubu/.cache/lay/development/td286-20261220-A2HPdYeD/installed.sha`
and `/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td286-20261220-A2HPdYeD/installed.sha`. Private source preflight
`baseline/active.log` in that Mini directory passed 14/14.
The original Chrome XRDP capture at
`/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/refresh-td272-chrome-plasmaE-tray.log`
lines 348–357 and 445–460 shows serial 38 timed out, «е» appended to
«први», then observer ingress without a matching callback. Both Shift
releases settled. At the marker one possible mutation still blocks the
bridge with 18,453 μs left. The previous and candidate paired runs did
not hit that ordering. Waiting longer at the bridge cannot supply an
already completed callback. Revisit only on evidence of real pending
work. Hypothesis for a deterministic check is a late exact callback,
with an unknown word remaining unknown. Reject if a real pending press
is lost, a different field is touched or any input route is bypassed.
Discard the private candidate on failure. No installed change.

TD-286 red. Canonical discovery stopped for three additions. Register
only those three and retain zero known failures. The same active-word
controls passed 14/14. Mini `manifest/late.log` in the directory above
reproduces Denied after a literal press completed once and relinquished
its word. Observer-first and wrong-body controls both passed. The driver
holds observation until the actual callback returns. No synthetic sleep
or deadline change. A successful correction in isolation does not settle
this earlier key.

TD-286 candidate A. Kept the callback deadline at 1 ms. The KDE-only
record carries no edit token into the observer. It uses the existing
bounded completion store after a literal handled letter in revoked
scope. The hint on the store skips a second lookup on ordinary presses.
Only canonical ingress for the same connection, sender, serial, path,
member and key tuple can use the completion. No change to Shift detection,
bridge readiness, accepted release or atomic-output ownership.
`first/late.log` and `affected1/late.log` on Mini show three passes including
the red case. Active word 14/14 and affected source 1,404/1,404 overlap.
Independent review found no blocking issue. The hypothesized split inside
the synchronous observer assumes concurrent polling of one executor.
The actual single-threaded zbus dispatch does not have that schedule.
The wrong-body test varies the keyval. It does not simulate a press and a
release under one identical D-Bus header. Such inconsistent fixture input
can still trigger duplicate rejection, which stays fail-closed.

`gateA/SUMMARY.json` reports 3,744 fresh passes, 3,708 correctness and
36 package, 500.48 s with zero reuse. The optimized IME SHA-256 is
`92f5926f704b27ea86dbffd06396fe8055e1172debf315ebca69f42969b5ae8d`.
Initial private starts used the wrong D-Bus fixture root and a stale
test-script working directory. No input evidence. Retain the failed
setup logs before `kcheckC`. Restore the established root and bind the
six KDE matrix templates to the same validated fixture directory. Verify
unchanged Python driver bytes and each full input receipt. In `kcheckC`
Plasma Chrome and Firefox passed DS04, DS02 and TAB01, 6/6 in all.
`gcheckC` on GNOME passed both spelling variants and both DS02 controls
in each browser, 8/8. These native checks do not force the ordering of
serial 38. That claim rests on the red/green callback replay.

TD-286 closed on the private builds, 2026-12-21. The ten-field standard
exercised ordinary and five-gesture series on the current and completed
word in three window modes. Each row below passed 120/120 scenarios,
40 per mode, and 180 next-letter probes. No failures, blocked or missing
rows. The two Shift holds were 45 ms each with a 70 ms gap. Times in ms
are median / p95 / max over 120 ordinary responses, 300 burst responses
and 240 burst start intervals per row. These are fixture observations.

| Desktop | Browser | Ordinary | Burst | Gesture spacing |
|---|---|---|---|---|
| Plasma X11 | Firefox | 63.46 / 101.39 / 106.18 | 80.72 / 88.02 / 96.80 | 328.92 / 330.52 / 331.14 |
| Plasma X11 | Chrome | 47.65 / 65.99 / 83.97 | 22.48 / 49.39 / 63.26 | 329.17 / 330.50 / 331.03 |
| GNOME Wayland | Firefox | 61.04 / 92.45 / 109.73 | 37.77 / 87.96 / 92.49 | 325.93 / 332.47 / 345.52 |
| GNOME Wayland | Chrome | 89.35 / 109.02 / 137.76 | 78.46 / 88.85 / 97.72 | 325.47 / 331.31 / 335.37 |

Plasma Bash DS04 in Kitty, Konsole, WezTerm, GNOME Terminal and Ptyxis
passed all ten independent checks. Each client showed «првиет я» after
one undo and «привет я» after undo and redo with one and two matching
undo events respectively. This is separate from the 14 targeted browser
rows above. Of 711 retained Plasma keypress callbacks in the browser
traces, none timed out. The original #38 failed. The GNOME fixtures did
not export these events. No claim about the field incidence rate or
about physical input. The deterministic old/new result and the negative
controls establish the fix for the exact completed letter case.

Evidence on t480 in `/home/ubu/.cache/lay/development/td286-20261220-A2HPdYeD/evidence` includes
`acceptance-counts.json`, `coverage286.json`, `focused.json`, the raw
field receipts, `manifest/late.log`, `affected1/late.log`, `gateA/SUMMARY.json`
and `optA/built.sha256`. Scripts, setup attempts and logs on Mini are
under `/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td286-20261220-A2HPdYeD` and the existing private runner log directory.
No installation, release, real user fields or authority changes.

### TD-270 · Plasma direct editor recipients

21 December 2026, field integration for the requested 1.0.176 TD batch in
/home/ubu/projects/lay-model-repair-176-20261220 on 2c3bc05d85cce414e28f983429f5dd9a5a9e1747.
No initial diff. Tool-only TD-284/285 edited concurrently in disjoint paths.
The [recipient decision](../architecture/decisions/2026-12-21-plasma-editor-recipients.json)
limits the change to the recipient predicate. Installed checksums live in
installed.sha on each host. Keep the existing manual trigger, IBus V3
disposition and exact tail, suppression, both lease checks, freeze, verifier,
output, foreground, namespace, keystroke ordering and desktop split. No
installation or changes to a live user desktop.

Receipts in /home/ubu/.cache/lay/development/td270-20261221-MiNsxjm0/evidence and
/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td270-20261221-MiNsxjm0. Original daemon b5d825122ce4,
IME 92f5926f704b. Use the existing private Plasma X11 XRDP actors,
unchanged native GTK and Qt field probes and the Writer UNO cursor,
not an assertion against an IME buffer. The unknown trace rows warning in
the general analyzer means the aggregate cannot identify the cause.

The unmodified protocols under editorBase produced 25/40. The old GTK
DS01 used Right inside preedit. A Ctrl commit as in TD-182 proved both
layout-only turns, removal and the decoded next key. Keep original results.
The separate editorTrace group then had gedit and GNOME Text Editor at
4/8 each, Writer at 3/8 and Kate at 8/8. Text in the preedit frame alone
did not establish a document edit. Raw logs under the adjacent 1724
directory, refresh-td270-{edata,gdata,wdata,kdata}-t270trace-tray.log,
tie the delegated calls to kde_xrdp_unverified_window before deletion,
with no pending events. The same daemon refused some Writer calls even
earlier. In editorDelivery, actual gedit and Writer (GTK3 VCL) both
consumed a directed frame on the focused child during the same synchronous
core grab as Kate. All three kept 1 while two keys queued, then showed
“hi ”, “hi 23” and finally “hi 235” with exact caret and no selection.
GTK4 had failed this controlled protocol in TD-180. Never admit it on
GTK3 evidence.

red270 and green270 repeated the mandatory 14 active-word checks and
the recipient test. The latter went from an assertion failure on real
gedit metadata to PASS. Candidate optR daemon 80a9e5e47bf4, same IME.
editorR with the same observation as editorTrace gave gedit 8/8, Kate
8/8, GNOME Text Editor 4/8 and Writer 5/8. gedit now executes both
conversions during completion and after Tab with and without a prefix,
also preserving the subsequent decoded key. Writer executes both active
word cases, but its committed Tab receipt reports only 8 of 9 and 15 of
16 characters, where UNO sees the full text. Preserve that refusal.
No exception for the trailing space. Writer empty-field metadata and
GTK4 receipt qualification remain separate. No blanket GTK verdict.

### TD-284 and TD-285 · Test discovery and execution

Same checkout. [Decision](../architecture/decisions/2026-12-21-verified-test-discovery.json).
red284 reproduces a verification failure on a rewritten manifest.
green284 has 51/51 Python tests including rebinding the proved empty
ledger, protecting evidence and rollback on a caught second rename error.
The two file renames are not a single atomic transaction. A hard interruption
can still leave a mismatch. Readers must reject it.
red285 reproduces a focused run rejected for both an ignored-only
integration and a feature-gated empty harness. green285a identified that
real source includes in src/architecture_contract.rs force conservative
broad planning. Keep this rule. The explicit empty-target refusals must
still hold. The automatic runner is evaluated separately in green285b.
Independent review required checking the ledger binding before any omission
and again after execution. Added both and negative controls. No release
exemption, new allowed failures or change of runtime authority.


green285b on Mini passed 103 Python tests and 1,404/1,404 selected
tests in 26 of 28 registered target binaries. Only the automatic runner
skipped the ignored-only autocorrect_failure_groups and empty
lexical_phase_compiler harnesses after reconciliation. Both explicit
empty selections still failed. This was an actual targeted run, separate
from broad planning.

### TD-267 · Plasma editor suffix in the stock font

Before editing on 2c3bc05d plus the above changes. See the [complete
scope](../architecture/decisions/2026-12-21-plasma-editor-typography.json).
The current KDE publication reads focus and executable, and the renderer
receives only the suffix. Classify just the stock executables at this
boundary, keep the same activation and window, serialize optional style
with the owner frame, apply it in the tray. Reuse on same-frame geometry
updates, discard on clear or change. No persisted client name. Check
against stale focus, terminals, Firefox font metadata and anonymous
peers. A font or color change cannot grant delivery, claim input, change
the accepted text or justify a blocked edit. The opt-in Chrome setting
continues to skip Chrome accessibility calls. Revert the style if a
neighbor changes. Captures and measurements in editorBase and editorR.

Separate TD-271 diagnosis on optR, chromeEvents. A controlled Chrome
combobox expanded 700 ms after typing. A directed accessibility trace
reported StateChanged expanded=1, then 0 on the same accessible.
Tab did not reach the application. This is a wakeup, not current field
authority. No signal subscription added to Lay in this change.


Private evidence under /home/ubu/.cache/lay/development/td270-20261221-MiNsxjm0/evidence
and /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td270-20261221-MiNsxjm0.
On optT, editorT gave 8/8 each for Kate, KWrite and gedit, 4/8 for
GNOME Text Editor and 5/8 for Writer. Independent review identified a
late geometry update and a different desktop window with an old binding.
optU keeps style only on the originating activation. Its token is never
serialized. Geometry loss, different PID, empty text, terminal and Firefox
controls passed in green267B, along with 14 active-word checks.

In qtMeasureV the selected Qt font at 12 pixels measured 28.875 pixels
for the suffix, 13 pixels measured 31.25. With a 16 pixel caret the
second font has a 17 pixel rounded box. In editorU the second font was
one pixel low. In editorV the baseline aligned but automatic QLabel
indent clipped the final character, despite successful Tab. Explicit
zero indent for this style and default indent for other clients corrected
it. Offscreen checks in qt267D fail on the original renderer and pass
on the new one. The local frame files include both the projected and
accepted text. The display adjustment has no input authority.


Final editorW on 34161932c5ad with the qt267D renderer passed 8/8 each
in Kate and KWrite. TAB01 and TAB02 captures show a 31 pixel blue
suffix beginning at the reported caret, its baseline aligned with the
accepted word and the already typed prefix outside the fill. The first
and second gestures in both positions and the next decoded key passed.
This covers the stock font in this Plasma X11 fixture.

### TD-288 and TD-289 · Plasma Writer observation preflight, 2026-12-21

Checkout lay-model-repair-176-20261220, base 14938376ee7dd187186ee745ee453095c0e66c49. Installed t480 .176 engine 3ee9dd9b8f4c0809ff64da6537c5f4f44a5cf4a6c69fe97eabb0d2fe70f800aa. No work on installed files. Explicitly assigned field investigation within the twenty-TD series. Paths and C02–C10 scope in docs/architecture/decisions/2026-12-21-writer-document-observation.json. Baseline active-word 14/14. Mini 1.0.176 in the isolated Plasma XRDP lab. Source evidence at /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/baseline/refresh-td288-obsa-a177-tray.log, native/seq/td289-emptyrepa-b177.fields. The four physical Shift edges reach the one daemon. ManualToggleV3 delegates ImeCommittedTail. VisibleTailV4 refuses incomplete client text. UNO and independent focused paragraph both show 9/9 and 16/16, IBus observes 8/8 and 15/15. On a new document the focused collection can be empty, no proof exists to override that refusal. Keep the failures separate.

Use the current KDE observation boundary only. The experiment compares exact prefix, line end, cursor and trailing separator using the existing bounded AT-SPI read with PID and window checks. A mismatch or focus race preserves refusal. The ordinary snapshot consumer must invalidate old proofs as usual. No literal words, timers, workers, caches, new authority, retry of writes or changes to recognizer, correction, publishing, layout or delivery. Alternative branches rejected in the decision. One bounded read for the narrow gesture, no per-key lookup. Keep source validation, spend no new time in the typing path, record timing and memory limits separately from user-facing latency. Revert the bounded read if any ownership or safety invariant fails.

### TD-265 · replan after separate scope review

The initial two passes fixed forced broad CI, explicit batch-caller selection, and mixed diagnostic changes, with 99 tests passed and one explicit real-cgroup integration skip on Mini. Review 2 identified a separate committed-delta case. An all-target run may have an empty worktree and a diagnostic path only in review.changes after --since-pass. Its previous Rust partition cannot prove a Python test. Replan this subproblem within scripts/dev-check.py and tests/test_dev_check.py, base 14938376ee7d. Use the same validated paths for planning, execution and validation (current, committed review and prior). Verify absence of the diagnostic command is rejected in each case. Unknown comparisons keep the mandatory fresh route. Keep tests and all-target evidence strict. Earlier passing counts predate this finding.

### TD-288 · Writer, admission and field scope review

Candidate B, 14938376 plus native/b-boundary-20261221-YfeX7xct/latest.sha in the TD-288 evidence root. 14 active-word, one separator and all 3745 development checks passed on Mini. No native binary was built from B. Review 6/10, reject. An editable search entry in the same process would satisfy the generic query. A token can stay current after a queued key becomes a bridge barrier. The trace refresh-td288-chain-h177-tray.log shows real paragraphs of role 73 under document text 94, end carets 9 and 16, unlike an entry. Next revision in the same declared KDE scope plus context_admission/adapter/tests.rs strictly as a pending input fixture. Check roles and GTK3, field identity, bridge admission, deadlines and private flags. Native snapshots must not claim an IBus callback.

### TD-269 and TD-263/273 · separate observation failures, 2026-12-21

On 14938376 plus the earlier scoped edits. Three of six early reads on the fifth rapid reversal in td269-interleave-i177.fields could not establish a coherent value. All six straddled a transition. A second immediate read could still be early. Only a native count or DOM discrepancy with both endpoints focused can justify one new measurement at the regular sample point inside the original gap. Never consume a wrong coherent value, focus change, missing observation, second disagreement or late read as success. Keep original matched event, input schedule and all blocked outcomes. Compare the 6 fixed interleavings, untouched eight-gesture runs and negative fixtures. Keep GNOME checks independent. A discontinuity in a delayed trace must not certify a later Tab. Removing the two test helpers and their calls restores previous observations without affecting input.

### TD-260 · one pending observer during KWin cleanup, 2026-12-21

Scope on 14938376 plus the earlier independent decisions. Only src/bin/lay_daemon/kde/focus_observer.rs and its tests.rs change in this trial. Both the daemon and IME include that file. A successful flock allows cleanup and serialization, but provides no queue for nonblocking retries. In p177b a closed word could not obtain a new observation before the existing deadline. Test the hypothesis of reacquisition using one pending descriptor. Another bus must continue and cancellation must not leave the turn reserved. Keep Busy, peer ownership, error cleanup, deadline, key receipt and all document and mutation gates. The extra local operations could increase latency or cause refusal on an unsupported runtime. Reject if crossed, stale, late or head-of-line failures appear. Compare four baseline plus eight pressure cases, successful readings, time distribution and deadline violations. Revert the two files and regenerate test binding if rejected. No GNOME dispatch.

### TD-287 · GNOME manual preedit and unconsumed Tab preflight, 2026-12-21

Scope on 14938376 plus the previous independent work. The exact four Rust files for this task are gnome/manual_tab.rs, gnome/mod.rs, managed.rs and context_admission/adapter/tests/active_composition_space_receipt.rs under src/bin/lay_ibus_engine. The existing managed Tab arm returns false without the ordinary nonprintable commit. Direct Tab after one reversal in g177 Chrome moved to a stale decoder in all four cases. In g177d Firefox only delivered keyup and retained the word at the exact caret in all four cases. The control in g177c took End first and worked in both. The only new decision is eligibility for the existing plain commit before a rejected Tab passes to the client. A visible suggestion still owns Tab, a stale, selected or changed field cannot be committed, and the other desktop retains its original dispatch. A premature commit could duplicate text or accept a stale suffix. Run the exact negative controls, first and subsequent word, existing completion path, held modifiers and a KDE control. Reject on duplicate output or incorrect client focus. Removal is limited to this predicate and call. No keyboard owner, release or desktop installation changes.

### TD-248, TD-250, TD-251, TD-257 · Firefox Plasma verification, 2026-12-21

Private receipts in /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/seq/. Mini ran 1.0.176 (96f6bd05, published release 490874007, updater evidence in release-176-20261221-VB6tc9wm/acceptance.md lines 29–33). All field inputs here used the isolated XRDP keyboard. No production service or settings change.

- Original TD-257 clients on the published binaries. In td248-richa-a177, td251-delaya-a177, td248-doubla-a177 and td257-cyclea-b177 the four groups passed 6, 8, 4 and 4, respectively. All 22 passed with the post-review KWin observer. No diff to lay_daemon/kde/focus_observer.rs or its tests from b3c292d5 to 96f6bd05. The new GTK recipient checks in xrdp_browser.rs do not qualify Firefox. TD-260 stress remains a separate task.
- TD-251. In td251-delaya-a177.fields row 6, iframe-rich recorded «привет », «ghbdtn », «привет » at caret 7, with us → ru and corresponding physical decoder checks. Both the single word and the following word after Tab were included. This supersedes the scoped acceptance gap. It does not prove which earlier change fixed an intermittent refusal.
- TD-250. td250-geoa-a177 row 8 reproduced 11 PASS and one BLOCKED. The browser chrome changed mozInnerScreenY from 85 to 134 while the pointer was moving. The intended click at 550 was outside the updated field y=584..615. Use fresh Firefox geometry in both captures, retaining the containment, AT-SPI focus and 750 ms checks. No change to Chrome. Three automated controls and independent review 9/10. The matching td250-geob-c177 row 8 used 598 and passed. All 12 in the replay and 3 adjacent td250-fb-c177 cases passed.
- TD-248. The original 18 rows above, the 12-row geometry replay and 20/20 additional rich/iframe delayed replays in td248-delaya-d177.fields passed. No repeated loss on the daemon cancellation case. The first 18 overlap TD-257. Count test executions once. No new runtime fix credited for these confirmations.

### TD-291 · offline report source, 2026-12-21

Evidence under the same root in native/b-boundary-20261221-YfeX7xct/green1-diag. Instead of requiring XRDP on GNOME, use only confirmed private evdev evidence. Reject ambiguous/missing XRDP devices, crossed session markers, malformed rows and explicitly wrong modes. After tightening whitespace handling, all 50 offline tests and independent review (10/10) passed. Both auto and explicit GNOME checks matched all 248 recorded outcomes in 10 real logs, see compare.json. These were reprocessed records, not another 248 client trials. No new field authorization.

### TD-161 · original terminal and browser bursts, 2026-12-21

On the isolated .176 Plasma X11 desktop, td161-kraw-f177.fields ran stock Kitty with a raw PTY and no shell. For the active word and after Space, five rapid gestures gave all ten successive exact results ghbdtn → привет → ghbdtn → привет → ghbdtn with the correct separator and final z, including the zero-gesture control. Actual intervals between starts were 161.8–175.1 ms. Evidence is delivery into the PTY, not a cursor reconstruction from an IME log. Separate Kitty Bash controls td161-kbase-c177, prefixes of length 0 through 5 in both cases, passed 2/2. Firefox iframe-rich, private after Space and fullscreen while typing, td161-privatea-d177 and td161-fullscreena-d177 each passed four round trips and four five-gesture bursts. No changes to the terminals, decoder, ownership or deadlines. Physical RFB and the old installed binaries were not tested.

### TD-260 · competing KWin reads, 2026-12-21

The same private Plasma XRDP Chrome on .176 at display :71. Two isolated test executables issue 24 real reads per call under the provider's 250 ms budget. A separate GTK entry must receive «123» while the Chrome field retains the preceding text, separator and caret. The first attempt (p177) timed out in a Zenity dialog twice. Keep both as failed measurements. Replacing only the second witness with an owned GTK entry made all four controls pass without competing reads. In td260-duo-p177b the two active words still pass, but two closed words fail before the inverse or forward edit. Both refusals are closed_manual native_deadline. One gesture took 290 ms, compared with 160 ms in the control. With a 30 ms gap between blocks, td260-step-p177b gives 2/4, one refusal and one observer error (KWin refused foreground script load). No authority to edit follows from a slow read.

### TD-263, TD-273 and TD-287 · distinguish Tab acceptance, decoder and loss on focus change

GNOME private evdev, v1.0.176. In td263-{chromea,firefoxa}-e177 all 12 pre-key samples matched a fresh visible preedit, a trusted composition update, and the same focused unselected field with the typed cursor. Six required 126.8–315.8 ms beyond the early check, on the same inode. The sample before the trigger can precede a buffered trace flush. Four Tab checks accepted exactly «проверить » on the first or following word and passed both gestures. Keep the four deviations from the frozen «проверка» model expectation separate. The other four ordinary DS15/DS16 rows passed. Preserve the four failed odd-gesture rows, including contamination of a following trial after an early assertion.

Before changing any code, repeat each odd gesture with and without a same-field Z probe. In td287-chromeb-g177 on direct Tab, four next fields got «я» instead of «z». All four corresponding Firefox trials lacked the required clean transfer. In td287-{firefoxc,chromec}-g177c, End before Tab completed the owned preedit, actual desktop, engine and input mode all switched to us, and both clients passed 4/4 including the return. The next visible word «zoom» has the typed z at caret 1, remaining letters are unaccepted. Do not equate the selected engine with the live decoder during a composition.

### TD-265 · isolated tooling selection on Mini, 2026-12-21

At the 14938376 boundary with the gateC tree, a disposable Git clone changed only tests/test_lay_work.py. The real changed command ran the Python checks (265 in the tooling self-check, one environment skip), with no Rust target and no release credit. The text of mocked Rust commands in focused_test_target output is not an executed target. Including a generated graph retained tooling mode. Adding an IME source change selected all targets. In this series, the mixed-tree gateC actually ran 3,747 checks. Committed review changes remain in the selector even when absent from the dirty tree. Retain the full verification contract for release, explicit refresh, mixed and batch controls. Evidence under /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/b-boundary-20261221-YfeX7xct/ in td265-{python,graph,mixed}.json, td265-only.log and finish265.log. No runtime or installed component changed in this task.

### TD-260 · measured turn reservation on Mini, 2026-12-21

Candidate D binds the two readers to the same validated private inode. A Linux OFD turn reserves the next opportunity while the exclusive flock stays with the current observer through cleanup. This is not a FIFO guarantee across three or more contenders. There is no alternate identity or new deadline. The new private runtime test initially failed while removing two temporary lock files and now removes them after the descriptors close. Mini focusD2 ran active-word 14/14 and 18 focused KWin checks per executable. Each excluded one opt-in live test which the actual pressure fixtures then ran. Independent source review 9/10. The isolated optimized IME starts with 0de4aced. Full artifact and source identities in native/b-boundary-20261221-YfeX7xct/{focusDrelease,pressureDreal}/ under the TD-248 evidence directory's parent development run.

Private Chrome XRDP → GTK → Chrome. Original p177b was 4/4 alone and 2/4 under each pressure condition. In p177d it became 4/4 alone and 4/4 under each condition. Repeated both concurrent conditions in p177e, again 8/8. All 40 intermediate gesture transitions had observed text and layout including the actual decoder and return focus. Results in native/seq/td260-{control,duo,step}-p177d.fields and td260-{duo,step}-p177e.fields. For continuous reads the median rose from 4.0 to 8.6 and 8.8 ms, p95 fell from 33.8 to 12.0 and 12.2 ms and the maximum fell from 114.9 to 31.6 and 38.7 ms. Across the two stress modes 37/6624 baseline KWin calls took over 80 ms, compared to 0/13272 after the change. These are individual KWin reads. Whole gestures were slower, up to 280.28 ms under pressure. No assertion about production windows or a guarantee for future load.

### TD-269 · two measurement faults in projected email, 2026-12-21

Both sources must agree with the same gesture before a native trailing space can be credited. In j177 six early fifth-gesture measurements all encountered a transition and the one new measurement at the regular sample point restored 6/6 without waiting for the right text. Both separate eight-gesture cases captured all eight text transitions but failed their final layout assertions with a missing observations array. A synthetic test had supplied an empty array, making the final all() vacuous. Preserve both FAIL. Record a complete mode, caret, focus, exact native text and separator at every gesture in the original window and reject a short series, including zero observations. Require a real decoder check and a wrong fifth layout control.

### TD-263 and TD-273 · verified GNOME offers, 2026-12-21

On the isolated GNOME evdev fixtures with the same read-only td183/coherent package, both 263-{firefox,chrome}h actors in native/seq/ passed 6/6 in g177h. The initial stricter run g177e was 5/12, 7 blocked by focus/setup records buffered before the first letter. g177g was 10/12. For a subsequent word the h actor entered and proved the prefix and its actual Space in the IBus trace before taking the fresh marker, then typed the word once. Two same-field observations, a trusted composition update, unchanged cursor, no blur, reset or intervening input, and a unique anchor before the key are required. The four Z trials confirmed «zoom» at caret 1, then Backspace removed only the typed Z. The four Tab trials accepted exactly «проверить » on the first or second word, preserving the prefix and cursor. The four DS15/DS16 trials also passed. All four prior model expectations «проверка» still differ. The discrepancy was an assumption in the acceptance fixture. No change or improvement to prediction quality claimed. Verify using tests/manual/gnome_preedit.py and the saved h actors, including dispatch between snapshots. Additional trace lag after the first frame was 287.5 to 538.5 ms, not end-to-end typing latency. Independent review of the revised helper 10/10. No input changes in this decision.

### TD-269 · preserve proof through the last measurement

Preflight extending the private actor to its shell selector and contributor instructions only. In j177v the first mode read left 0.5–1 ms before the next gesture, insufficient for another focus verification. Schedule the first measurement like all other fields at +68 ms inside 120 ms. In j177w the 8-gesture subsection passed twice, five of six early probes passed, and the 28 ms injection read a consistent *previous* value which correctly failed without a retry. The full command also checks the wire stream. A review of verify_mode found it compared the DOM surface to the native field without projecting the trailing separator. Preserve the two surfaces and require the one exact trailing separator in the projected Firefox email control. Verify both ends and do not adjust the gesture schedule or default proof count.

### TD-269 · email observation accepted, 2026-12-21

On Mini, the isolated Plasma Firefox email check through the shipped manual runner (firefox-email-space) passed one case with 8/8 successive gestures in j177y, including native separator, projected DOM, focus, caret, layout readback and subsequent decoder. Completed measurements took 129.85 to 138.95 ms with successive gesture starts 156.08 to 156.18 ms apart. The earlier stale injection in j177w remains a negative result. No wait for expected text or change to runtime. 13/13 focused tests including fail-closed controls, independent review 10/10. Receipts under /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/b-boundary-20261221-YfeX7xct/ in mailFINAL.log and j177y/{actor.log,summary.json,inputs.sha256}. This certifies the observer for this field, not other clients.

### TD-287 · plain Tab after a manual reversal on GNOME, 2026-12-21

On Mini before this change the plain Tab cases were 0/8. In e287 Chrome and Firefox confirmed 4/4 each at first and second words, leaving the reversed word intact, moving to the next control and decoding z with caret 1 there. The change does not take Tab away from the client. The invariant suite passed 14/14 and the focused test in gateE5 passed with held modifiers, unchanged layout, non-GNOME, stale text and missing suppression controls. Independent review 9/10. On Plasma Kate retained 8/8 with the same engine in e287k. This is a private candidate only.

The adjacent GNOME controls in e287 passed 11/12. In Firefox TAB02 the second Double Shift left «привет ghjdthbnm » once. The additional observations e287b (Firefox 6/6) and e287c (5 passed, 1 blocked before the key due to insufficient anchor evidence) did not repeat the loss. Keep this under the Firefox repeat-after-Tab class of TD-219, without equating its cause with the earlier Plasma snapshot issue. No broad Firefox acceptance inferred. Evidence under /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/seq/ in td287-*-e287.fields, td263-*-e287*.fields, td287-repeat-e287c.fields and td288-kate-e287k.fields. Mini control logs gateE5/{gnome,active}.log.

### TD-262 · committed Enter in Plasma browser fields, 2026-12-21

Preflight. 14938376 with private tabE engine afedf08c6d461508f8dd43cdc42732ea004bbc1a270c0b9992772aa9094ad213. The td262-chromea and td262-firefoxa actors in e287k match b177 at 2/5 each. Mini reports diag-refresh-td262-*-e287k-tray.json contain UNKNOWN_TRACE_ROWS=2 each. Inspect raw native text and the key trace, not just counts. Both browsers left the six-letter prior word in the tail at enter_commit_passthrough. The real textarea had seven characters before r, both engines had seven local characters after r. Empty Enter closes the same tail. Compare the same sequence with a consumed Enter before any promotion. The independent ult failures with both previous lines belong to TD-243.

Scope on top of the existing candidate is src/bin/lay_ibus_engine/{managed.rs,kde/terminal.rs,kde/native_document.rs,kde/native_document/tests.rs}. Keep the existing plain commit, retire the tail only after it, retain the previous WezTerm and native-terminal decisions and at most one bounded KWin read. No new proof of KnownStart, no change to WordScope, settings, GNOME, admission, switching, verifier or output. Risk if an app swallows Enter is an invented word boundary. Reject the candidate on false correction there. Compare two five-row runs, a second unambiguous wrong-layout source, a swallowed-Enter control and unrelated clients, matching decoder and separators. Revert these deltas as one unit if controls fail. All work in the private session. No installation.

### TD-262 · rejected F and narrower evidence, 2026-12-21

F has 3751/3751 source checks but is REJECTED. Evidence under /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/ with b-boundary-20261221-YfeX7xct/{gateF2/changed.log,enterF/built.sha256}, seq/td262-*-{e287k,b262old,f262}.fields. The isolated Plasma X11 browser pair on Mini executed ten cases each. e287k and b262old Firefox 5 and Chrome 6. F da35547e9351 Firefox 8, Chrome 6. After a real newline rfr and ghbdtn are fixed in both clients. Firefox stopped changing a joined word. Chrome began changing both joined-word controls to Russian when JavaScript intercepted Enter. Four separate ult failures persist. The private analyser reports unknown trace rows for both browsers, status based on observed native/DOM text, caret and decoder. Independent review 8/10 found the current focus binding also needs verifying against the exact window.

G preflight. Same files as F plus kde/chrome/line_break.rs. No change to ordinary text delivery, observed Start authority, model, input state structure or terminal eligibility. On XRDP use the Firefox Enter cleanup only with the callback contract and a current binding if present. For Chrome do not clear on Enter. At the first managed letter following an inherited nonblank tail, use a single existing read-only native document observation. Retire only if the same known tail ends in an actual newline, no selection, caret at end, same window/field and shared epoch. No publication or installation of that snapshot. Guard unknown text, suffix, selection, ordinary mid-word language switches and stale focus. Ordinary in-word keys must not incur repeated AT-SPI reads. Rerun the same denominators and check a neighboring terminal and editor. Revert on additional false correction. No promotion of F.

### TD-271 · lifecycle of a competing search list, 2026-12-21

Preflight on 14938376 plus accepted private changes only. On the isolated Plasma Chrome page in ed177x (tabE afedf08c6d46), td268-lated and td271-evtd both show a Lay suffix, then both offers. The application receives zero Tabs. In the latter probe the registered AT-SPI bridge emits StateChanged expanded=1 at 1797863559.709683 and expanded=0 at 1797863560.406869 on the exact controlled accessible 13. The signal is a reason for a fresh read, never an edit grant. New proof must also work without the independent listener.

Limit changes to src/bin/lay_ibus_engine/{kde/chrome/completion_list.rs,kde/chrome/late_list.rs,kde/native_document/bus.rs,hint_view.rs,preedit.rs}, generated bindings and manifest. One cancellable observer per live eligible frame. Require the original token, window, focus, process, field, layout, active frame and positive expanded state before withdrawing only the suffix. Prevent acceptance of a hidden offer. Do not retain text, query foreign windows, poll, change Tab delivery, touch the terminal adapters or enable new desktop settings. Risks are stale veto, unexpected latency or task retention. Compare two late default cases including the uninstrumented launcher, opt-in and early controls, GNOME and terminal neighbors. Reject these deltas together on any stale-field change or regression. Private evidence root /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct, original traces in baseline/refresh-td{268-lated,271-evtd}-ed177x-tray.log.

### TD-262 and TD-271 · first field results of G, 2026-12-21

On Mini the development candidate based on 14938376 (engine 29d5bf188ed097d807adbe7a1c57f5a1766b853f8c6336de2226cf1a1badd758) passed 3753 source checks. Evidence in /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/b-boundary-20261221-YfeX7xct/{gateG3/changed.log,searchG/built.sha256,diag-*-gLive-tray.json}, sibling seq/td*-{gLive,gFocus}.fields and the original Mini refresh-td* logs. The reports have unknown trace rows, so use the paired client samples separately. Chrome 6/10, Firefox 5/10 in the two Enter actors each, counting the four TD-243 controls as failures. G did not transfer to clients. On the nonempty page-owned Enter Chrome kept both joined spellings, whereas Firefox changed the short joined input. When Firefox dispatched the committed Enter it had capability 41 without a snapshot. The callback arrived between Return and the next letter. After a real Enter, Chrome exposed the DOM with six characters and caret 6, but the same AT-SPI field reported seven, caret 6, with a second LF. With a consumed Enter it reported the same six letters, no LF, as the DOM. No guess from the Return event in Chrome.

G had 5/5 for each of the initial default and opt-in list controls. After a late expansion, revision 29 of the original offer remained in place, the original and stricter controls both failed. Opt-in and focus controls passed. The reopen case still retained the offer. A CSS move did not prove a changed frame and is blocked. Review found three independent risks. The known binding should constrain access before GetText. Geometry alone should not cancel a listener. A closed list between two reads must not stop all future notification.

Preflight H within the G declarations, same owner and checkout. Limit edits to src/bin/lay_ibus_engine/{kde/native_document.rs,kde/native_document/tests.rs,kde/native_document/bus.rs,kde/chrome/line_break.rs,kde/chrome/completion_list.rs,kde/chrome/late_list.rs,hint_view.rs}. No new global state or gesture interpretation. Use the existing trace only for metadata, no field contents. Use a short development cycle before repeating the changed gate. No runtime promotion.

### TD-262 · receipt at the real newline

Private Mini, Plasma X11 XRDP. H uses source 14938376 plus the changes in the private evidence directory /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/b-boundary-20261221-YfeX7xct/searchH/{source.sha256,built.sha256}. The engine is 2ecc72d25b586dd0608cc8f6b19a55ba16066b499b1abc51e161f13082f5a6b1. Active-word 14/14 and 12 focused checks in gateH0, graph and C07 scope in gateH1. The checks were followed by a documentation whitespace repair. Review H, 9/10 for each of the two browser scopes, no remaining P1/P2. This is separate from application evidence.

The unfiltered actors td262-{chromea,chromeb,firefoxa,firefoxb}-hLive.fields under the adjacent native/seq directory show 8/10 per browser. In e287k plus b262old it was 6/10 in Chrome and 5/10 in Firefox. On H, both browsers preserved the intercepted joins and the neutral English control. Both browsers corrected the short and long wrong-layout forms at a real new line after an empty and nonempty line. That is 16/16 relevant controls, with four remaining failures for the separate TD-243 class (ult with either previous line). AT-SPI read in the linked chromeobs-gFocus recorded exactly one extra LF behind the caret in Chrome. No arbitrary suffix trimming. Rejected F stays out. Confirmed in private fields only, no user session change.

### TD-289 · Writer metadata before the first layout gesture

Private preflight, explicit field integration on KDE Plasma/X11 XRDP for Writer GTK3, checkout /home/ubu/projects/lay-model-repair-176-20261220 at 14938376 plus H. Baseline 2ecc72d25b586dd0608cc8f6b19a55ba16066b499b1abc51e161f13082f5a6b1. Scope src/bin/lay_ibus_engine/kde/empty_layout.rs, src/bin/lay_ibus_engine/kde/native_document.rs, src/bin/lay_ibus_engine/kde/native_document/bus.rs, src/bin/lay_ibus_engine/kde/native_document/writer.rs, src/bin/lay_ibus_engine/kde/native_document/bus/empty_layout.rs, src/bin/lay_ibus_engine/window_interaction/authority.rs. Shared authority only forwards the existing initial observation restriction. Keep the same blank-control check, single deadline, matching token and source owner after the read, physical trigger, exact spelling, terminal paths, GNOME, focus and delivery unchanged.

Raw private evidence in /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/baseline/refresh-td289-{doc-gLive,delay-gLive,metadata-hPreserve}-tray.log with adjacent native/seq fields. Repeated private actor labels are not aggregate diagnostic proof, compare actual observations per occurrence. On cold start the document role search returned one object and the paragraph was initially editable but unfocused. After 45 ms without the metadata read, focused count remained zero. GetState also left zero. CaretOffset exposed exactly one focused control. The subsequent controlled version used no GetText and one final focus query. The cold gesture passed, but both repetitions after erasure failed. In those two rows callback=true, snapshot=false, suffix=0, fresh=false. The probe never began. This is eligibility to request independent blank evidence only.

### TD-288 · Writer separator isolation

In native/seq, 288-peer-gLive still had the IME decoding the Latin keys. In 288-simple-gPeer a private, process-only GTK simple control recorded ghjdthrf and example before Space, then Ghjdthrf and Example after Space. The separate 288-shift-hPreserve experiment also capitalized both first words with Shift held for Space, preserving both noninitial words. In 288-inside-hPreserve keeping the existing space and moving the caret around it preserved case, the separator and caret in all four controls. That last experiment is not an authorized product edit. The current exact replay lease covers a contiguous deletion and reinsertion with a verified backspace count. Do not insert cursor commands into its key stream or redefine that lease as a presentation change.

### TD-268 and TD-271 · Chrome search on H

Mini 2ecc72d2, same manifest as the preceding Enter check. Baseline correction for G above. The opt-in controller in both G and H recorded the expected accepted text, then sent Escape to Chrome search and incorrectly expected the accepted text again. The original controller verdict remains FAIL, including the later Escape. The first separated check hOpt exposed another problem in the controller. After Tab the page contained the full accepted word and a separator but the accessible text still reported the earlier prefix. Do not relax the text comparison. In hChrome/268-hit the read is bound by the existing TD-221 center hit on the exact search object. The two independent DOM samples agree with the resulting native text, count and caret. Escape is a separate assertion and cleared the field. No client or production settings changed for that test.

Evidence in /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/seq/td268-*-{hLive,hOpt,hPreserve,hChrome}.fields. The initial setting matrix in hPreserve was 5/5 + 5/5. In hLive both the original and checked delayed case passed, a reopening passed, the private focus control passed and the old opt-in observer failed as described above. The repeated delay passed in hPreserve. In hChrome the bound opt-in, reopen, focus and address bar checks passed 4/4. The old address observation is still BLOCKED because Chrome reported both a document entry and its own entry. The separate chromeui run on a private page bound the sole non-page entry to the expected local origin, the same Chrome process and region above the unfocused page. It found the typed prefix and no Lay suffix there. It does not claim Google network access or observed Google completions. A CSS translate did not prove movement and remains blocked in gFocus. Verify a revision handoff separately with the geometry-only source test. No global prompt disable or terminal dispatch change. GNOME private hGNOME, existing 287-{firefox,chrome}d and 263-{firefox,chrome}h, 20/20. Review of raw actor results is necessary, diagnostic summaries alone do not prove every transition. Count late disclosure as one defect under the parent.

### TD-289 · Same document and sole paragraph on final check

Candidate I passed three cold, typed and erased Writer trials in the private iLive session. Independent review identified a stale observation when another paragraph appears after lookup. Candidate J uses the existing Writer-only contract, branch and ADR under 14938376. Only kde/native_document/bus.rs and bus/empty_layout.rs may change. Carry the original document identity through confirmation. Bound both child lookups and require the same child after checking caret, state and selection. Check ambiguous, reordered and foreign peers, repeated empty Writer, nonempty Writer and neighboring editors. Preserve the empty-control timeout, text, delivery, GNOME and the installed sessions. The detailed preflight is /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/289j-now.json.

### TD-292 and TD-186 · Early Space, 21 December 2026

One complaint class, SPC03. The final letter of the first word begins the next word. The corrected report is `одно йучёткой`. Keep the initial `Ищи все вариант ысотрудничества` and the separate damaged-remainder probe. This is a queued investigation outside the twenty-task series. No correction rule, verifier, client or installed settings changed for TD-292.

Mini private Plasma X11 XRDP. Release 1.0.176 at 96f6bd05, frozen assets /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/td270-20261221-MiNsxjm0/release/{artifacts,built.sha256}. Launcher /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/seq/launch with checked 292-{firefox,chrome,capfirefox,capchrome}.origin, isolated learning, same text field. Retained source, CLI and field evidence in /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/{b-boundary-20261221-YfeX7xct/td292,seq}. Compare native/seq/td292-*-{pair292,case292}.fields, raw baseline/refresh-td292-*-*292-tray.log, validate292.py and td292-verified.json. The two trials with initial lowercase and physical Shift on the first letter are distinct. These are ten rows per browser, not ten independent words.

After 320 ms plus normal key spacing, the Firefox text field corrected 5/7 pairs and kept all 3 controls. Chrome corrected 0/7 and kept all 3 controls. Each positive correction includes original → corrected → original → corrected → original, the same prefix and final space, RU layout and caret. The Firefox fixture labels both last steps redo. Validate text by ordinal, including the second undo, instead of trusting duplicate labels. Both clients left `одно йучёткой` and `с одно йучёткой` unchanged. The two 1.0.176 CLI probes retained the right candidate but ended at SuggestOnly/edit_transition_not_verified. In src/typing_transition/verifier.rs the verifier requires independent lexical evidence for both output tokens after proving the surface shift. No per-token predicate was traced. CLI case 3 selected the false `однойу чёткой` on clean input. Both actual browser controls preserved the clean pair. The candidate builder in src/correction_core/candidate_sources.rs takes a proposal even where the direct rule in src/phrase_reader/moved_prefix.rs declines it. Do not equate proposal and permission or impose an unmeasured threshold. Case 4 is eligible with zero mass gain. Retain the unchanged known pair, a separate positive control, the malformed residual and repeated reversals. These measurements do not establish protection or restoration rates beyond this sample.

For TD-186, the original decisions remain authoritative. Diagnostic warnings in pair292 include UNKNOWN_TRACE_ROWS on five Firefox rows and two Chrome rows. Chrome reported pair_scope_missing in both trials. The trace count is not a count of failed words. During the first letter of an owned composition no client surrounding snapshot was available. Compare the same native field with its DOM for four moments in a separate read-only probe, including correct controls. Check the original predecessor, first character, complete preedit and ordinary committed space. A DOM or AT-SPI read by the fixture alone cannot grant an engine authority. No new mutation or callback flag. Probe 186-comparej under seq, J as identified below.

### TD-289 and TD-272 · Validate private XRDP provenance

J at 14938376 on the same Mini, engine e6481a528cd3b97d17e9a8e5534bf937ce9502efa50e3361a1e92aa56e78f299. Frozen manifest /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/candidateJ.sha and native/b-boundary-20261221-YfeX7xct/writerJ/{built.sha256,source.sha256}. The original launcher, stage and private configuration remain bound by seq/launch and each .origin. The J editor and terminal scripts print the GNOME FINISHED marker on XRDP. The report rejects conflicting transports. Preserve the originals, leave the checker strict and repair only the private actor emitters. For editors remove the duplicate marker, retaining the X11 held-key check. For terminals use the existing final held-key check and planned/actual count. The old editor rows in jLive are observations, not accepted reports.

In jTerms a combined terminal run uses 0, 1 and 2 gestures on the same profile. After one undo, the next retype may be declined at rank. The Kitty trace shows full_no_apply before gesture one of the last row. Compare independent 0/1 and 0/2 runs with the isolated DS04 baseline, including the actual undo event, prefix, layout and following probe key. Keep the failed combined trial as evidence about retyping, separate from a genuine redo after a confirmed correction. Do not reset the profile within the combined trial, weaken its expected result, or infer the cause of the rank decision from final text alone.

### TD-289 · Writer J and editor controls

The first review found a parent/child race in I. J retains the original Writer document, checks the same focus and parent, and checks ChildCount and GetChildAtIndex(0) again after confirming empty metadata. No document text read, added focus operation or change to field mutation. Source controls reject a changed child, a foreign peer, the null path and an invalid count. The second independent review found no remaining P1 or P2. Mini gateJ0 includes 14 active-word checks and targeted Writer, layout, Enter and list controls. GateJ1 checks the same scope and graph. The original source and actual engine hashes are above.

The jProof scripts emit the XRDP footer only, without modifying result rows or earlier logs. The reports recognize all planned rows. The editor actors have no standard per-row QA trace, so retain UNKNOWN_TRACE_ROWS and use the explicit editor observations for behavior. Evidence at /home/ubu/.cache/lay/development/boundary-20261221-YfeX7xct/native/seq/td{289-emptyrepaj,289-noresetj,288-wrfirstj,288-katej,267-kwritecgj,267-gnomecgj}-jProof.{fields,json}. DS01 in Writer passed 3/3 including deletion, 4/4 interleaved with Tab and 1/1 in the general field run. Each row recorded actual z and я, layout, caret and erasure. The 4 and 1 are part of the 5/6 interleaved and 7/8 general results. Do not double-count them. Kate 8/8 and KWrite 8/8. GNOME browser controls in td{287-chromed,287-firefoxd,263-chromeh,263-firefoxh}-jGNOME.fields passed 4 + 4 + 6 + 6.

TD-288 is partial. Both Writer TAB02 trials record the correct second word through both reversals and the next typed letter. In TAB01 the expected lower-case initial still becomes upper-case after replaying the separator. The process-local GTK simple experiment above isolates the Writer behavior. Preserving an existing separator across erasure would need separate authorization, including the caret changes and cancellation tests. No cursor commands were added to the existing validated deletion and replacement in src/bin/lay_daemon/exact_ime_tail_replay.rs.

### TD-180 and TD-182 · GTK4 recipient on J

GNOME Text Editor in the same Plasma session passed TAB03, HELD and SPACE, with 5/8 failures. DS01 and DS15 have no text at the assertion. DS16, TAB01 and TAB02 retain the wrong form. The original Qt control accepted the key probe. The independent source comparison on 14938376 confirms the distinction already recorded for GTK4. XID and PID validation and an X11 server acknowledgement in src/bin/lay_daemon/kde/xrdp_browser.rs do not prove receipt by a GTK4 field. The controlled queued sequence 1 → 123 → 1235 showed preservation of queued input but no intended GTK4 replacement. Keep the refusal before deletion in native_input/x11.rs and the XRDP-01 constraints. A real GTK4 recipient needs a verified operation and postcondition before widening the supported set. No blanket interpreter allowlist, unfreezing, alternate input source or blind Delete followed by CommitText.

### TD-186 · Chrome capability 9 on J

The private browser probe td186-comparej-jProof.fields and adjacent .json in the same native/seq directory recorded all six rows. Two unchanged cases passed and four correction cases failed on Space. The report retains two unknown trace rows. For each of six cases, the initial separator, first glyph of the second word, full preedit and ordinary committed Space agreed in DOM and the same focused native field, 24/24 read comparisons. Audited CharacterCount, CaretOffset and GetNSelections before and after each text read. The visible string agreed even in the failures. These are measurements of availability, not authorizations. The raw refresh-td186-comparej-jProof-tray.log reports pair_scope_missing. Multiple probes can correspond to one key.

At src/bin/lay_ibus_engine/managed.rs the managed owner captures the preedit start. In window_interaction/observation.rs both the original snapshot and the owned boundary demand client surrounding-text support. Chrome has caps 9 and does not provide it. With no witness, capture_space_boundary_pair_scope declines. src/ime_correction.rs refuses the change to the preceding word. The later observation in kde/native_document.rs cannot retroactively attest the start. Proposed separate scope for a later integration decision: KDE Chrome predecessor observations and an exact same-field postcommit receipt, with dispatch limited to the current pair workflow in managed.rs and window_interaction/observation.rs. Require a live admission token at both ends, unchanged prefix and separator, selection and focus checks and cancellation on a new key. Keep the current committed_tail.rs verifier and executor. Do not fake the surrounding capability, reuse a manual-only observation as automatic authority or issue a second edit.

### TD-272 · Validate terminal counts before accepting the source probe

The first XRDP-only terminal footer in jRedo truthfully reported zero stored rows for one printed RESULT. The historical terminal driver printed each result, but never appended it to rows. The strict reader rejected it. Preserve all those reports. In private seq/272-*{b,d}k append once on the normal result publication line before printing it. Retain the same planned counts, held-key checks, setup, separate profiles, words and expectations. A failure to acquire RU before the first letter remains a separate setup failure even if layout had been selected earlier. Compare terminal mode, first raw key and evidence of the original replacement before classifying a gesture. Use the existing J artifacts and launcher only.

### TD-293 · Ptyxis readiness before a second Space

Retain jAccepted for candidate J. Isolated 0/1 and 0/2 results for five terminals are 9/10. The missing result is the two-gesture row in Ptyxis. In baseline/refresh-td272-ptybk-jAccepted-tray.log S0 applied. In the next line the engine recorded prefetch_not_ready at epoch 18 with a 3439 µs lookup wait and no original correction. Both later gestures reported no undo record. The separate one-gesture row passed. These are isolated results. Keep earlier mixed-profile results separately. The offline report has one unknown generic trace row per actor, so compare raw START272 with the emitted lease event and observed text. The earlier unqualified WezTerm jRedo launch recorded no IME event and Latin text before any gesture. Retain the TD-175 cold-launch check.

Compare the exact same actor on 1.0.176 and J with the original 240 ms and a diagnostic 720 ms interval after the word. Record timestamps and prior correction events before either gesture. Use independent profiles with the same private configuration and XRDP launcher. Keep the failing score, do not increase the runtime Space wait or change input. Test only whether the initial replacement becomes ready.

The 293-ptynormal and 293-ptylong actors recorded observed 240.1–240.3 ms and 720.0–720.3 ms delays on both releases of the isolated fixture. Raw rows under native/seq/td293-pty*-p293{basea,j}.fields. The four final field checks passed. Three of the eight per-line immediate trace slices lacked the authorization event, so do not claim eight confirmed transitions. The earlier failed lease remains recorded. Neither a fixed time threshold nor a new regression in J is established. Use the same lease generation, tail epoch and publish/lookup timestamps to separate missed or invalidated work from slow evaluation. No timing change in Lay.

### TD-292 and TD-186 · Adjacent words at the caret, 21 December 2026

Preflight on clean ad5ab385d43070ba7290186211a4ded57689eb74 in /home/ubu/projects/lay-model-repair-176-20261220. See [declared paths and rollback](../architecture/decisions/2026-12-21-adjacent-word-context.json). Private evidence in /home/ubu/.cache/lay/development/pair-context-20261221-05Tix8zx. Mini clone /home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/pair-context-20261221-05Tix8zx/src (20 jobs), isolated active-word baseline 14/14. T480 installed IME 3ee9dd9b8f4c0809ff64da6537c5f4f44a5cf4a6c69fe97eabb0d2fe70f800aa and CLI b20d1135ed983950ac6d6ee635d6bd12f788a3b53fee3533357da874c44e5059 stay unchanged.

1. TD-292 correction-only. Evidence above on 1.0.176 suggests a disagreement between lexical sources. Observe original left and right plus both proposed forms under IME and CLI policy before changing any decision. Check positive, equivalent spelling, intact, damaged remainder and untrusted controls. No change to SafetyGate, execution, decoding, timers or surface representation.
2. TD-186 shared observation, explicitly requested for neighboring words anywhere on the same line across applications. Use the existing managed, preedit and observed terminal proofs, and keep KDE-specific document observations inside the KDE adapter. Determine whether each actor lacks a start, pending evidence or a current dispatch snapshot. Compare the archived pair292 and jProof observations above, including the unknown trace rows, then replay fixed actors in isolation. Preserve A → B → A, selection, cursor, sensitive fields, terminal boundaries, Tab, normal typing, Space and Double Shift. No new mutation path. Remove the affected experimental files if bounds or ownership are lost. No install or release.

#### Consequences and comparison before implementation

TD-292. The temporary per-token test on the isolated Mini (probe1.log) found four V13 readings of the left target and zero for the right in either spelling. Even the lemma has zero. The decoder admits a phase-compatible form for all of the damaged input, plausible target and damaged remainder, so accepting mere phase convergence would also promote nonsense. In full-reference mode the reverse error can pass a productive suffix test despite a missing exact left form. A newly trained V13 would change unrelated channels. Instead freeze exact singular inflections from complete inanimate computing noun paradigms in the existing lexical data layer. The extraction probe found 912 distinct surfaces from 183 lemmas. Use only at the last adjacent pair. A valid original right surface vetoes competing movement. A supplemental target still requires the ordinary independent lookup, one actual transferred character, both known words, unaltered separator and prefix, plus the usual verifier and physical scope. The one-word path, models, L1.1 retention, competing ranks, decision owner and SafetyGate stay unchanged. Risk is a rare term becoming mistaken evidence. Reject speculative forms, incomplete/overflowed or cold lookups. Preserve all seven existing semantic contracts, the seven correction and three clean rows per browser and controls for malformed residuals and a false reverse. A compact, immutable, sorted vocabulary in src/lexicon.rs has one bounded vector of references per process and logarithmic membership, no network on keypress, no learned cache or per-field state. Versioned with the binary and independent of dynamic package generation. Rebuild only from a new documented source and review the delta. Remove the supplement if the main package covers this class or a clean class regresses. Track receipt identities at the original call sites in both IME and daemon.

TD-186. Calling the desktop on every letter would alter latency and ordinary input. A tail-only guess could erase unrelated text. Keep the existing observation and executor types. For a qualified legacy preedit lacking IBus surrounding data, sample a real adjacent left boundary once before the second word, retaining only an inert field identity with the existing witness. Require the exact same field at commit and a fresh observed result under the same authorization before continuing. Use the existing bounded native read, observation subscription and fixed lifetime, no timer or fallback. Reuse managed IBus and terminal proofs on all other routes. Abort on owner, selection, cursor, revision, line, field or focus disagreement. Never authorize from a desktop name or a signal alone. No extra learned or persistent data. Bound storage to one existing preedit witness, no new cache or parallel mutable owner. The new path must expire with the owning word. Check existing actual preedit and terminal contracts, initial and noninitial pair, suffix, selection, changed prefix and plain controls. Do not retain any late-result or terminal shortcut. Revert the adapter independently if actual field checks fail.

#### TD-186 · Observed pair return, scope B before edit

Private A on ad5ab385, Mini, 21 December. In Plasma Firefox seven shifted cases plus three controls passed the entire series. In Chrome every expected first correction arrived but all seven first returns failed. Chrome traces include pair_commit observed, stored undo, observer owner_changed and manual context_authority. The independent reviewer also found that the pending worker could survive a contrary observation, or be consumed by refresh before cancellation on another key. In Kate, GNOME Text Editor in Plasma, Kitty and Konsole the three changes arrived, but the second gesture failed. The only redo selector requires Firefox even when the existing terminal receipt is exact. See pair-context-20261221-05Tix8zx/proof, series pairAdec and crossAdec. Separate automatic replacement from undo/redo counts.

Extend the declared scope only to committed_tail.rs (check native ownership in asynchronous completion and select the existing sealed pair action), kde/correction_return.rs and kde/firefox/boundary_return.rs (use the current field receipt for repeat). Use the existing lifetime, denial on mismatch, fresh active client observation and the existing inverse and forward plan, without alternate executors or capability flags. A contradictory snapshot, earlier key, expired receipt, different owner or selection must never be treated like an echo. Preserve the existing Firefox reset proof and ordinary gesture behavior. No alternative authority for text stored in the application before the current input. Bounded exact е lookups may use an attested ё spelling only after a successful zero-reading response. Never introduce ё into the user's text. The main spelling and other layout paths are out of scope.

#### TD-186 · C, same-field proof before restoring the pair

B repaired the first return in Chrome (5/5 changes). The second gesture still selected the right token in isolation. The existing dispatch guard excludes terminal and native receipts unconditionally. For a sealed pair only, dispatch back to the existing current terminal receipt or to a current native pair, leaving single-word inverses alone. A repeated edit must still be exactly one of the recorded pair's two actions. Chrome must confirm the complete post-edit document and caret. Terminal line identity is mandatory. A trial in Kate, KWrite and GNOME Text Editor in Plasma exposed the same missing repeat; the existing pin looked exclusively for Firefox. Allow only the same verified editor identities already supported in the KDE accessibility reader, only for this pair. Use the existing per-process focused field lookup and validation. No Global GetAll, new application probe on ordinary keys, writes over AT-SPI or retry. Files for this last distinction are kde/firefox/spelling_return.rs and kde/native_document/bus.rs. Recheck Firefox and controls. Separate task for XIM terminal text arriving in the wrong layout or Writer losing a preceding space before the first turn.

#### TD-186 · C follow-up at an interior caret and GNOME owner

B on the real Chrome field exposed a precise stale range. Commit of the 6-character suffix on Home left 6 old characters in committed_tail. The next 4 letters and Space therefore produced an 11-character left context at physical caret 5. The old comparison correctly rejected it. Invoke the existing tail closer after an ordinary client Home/End, whether the old composition was active or not. Only the two navigation symbols in protocol/keys.rs and the already scoped managed.rs are needed. Do not copy previous text from the field into owned input. Check mid-line with exact untouched suffix and contiguous fresh typing on the two desktops.

GNOME Firefox and Chrome also applied the correction and first undo, then missed redo (3/3 each, clean preserved). Reuse gnome/correction_return.rs and its tests only for a sealed two-word change. Keep the desktop's own window and field checks, observe the exact change before staging a new return, use a single recorded action planner outside the platform modules. No pin can cross desktop, focus, epochs or clients. No changes to the first gesture or ordinary words. Read-only integration. Raw observations under liveBdec on the Mini.

#### TD-186 · D, restrict the second gesture to an observed replacement

C. Plasma real Chrome Space and first undo worked on all 5/5 changes and on 2/2 changes with text to the right of the caret. Kitty Bash passed 4/4. Both GNOME browsers lost the second gesture, as did Plasma Chrome, Kate and two Firefox interior trials. The observed-literal-Space continuation keeps recorded_boundary_precondition after the actual corrected field arrives. This is a fallback for missing observations, explicitly excluded by both repeat owners. Retire that fallback on the detached, already validated undo *only* for the sealed pair when the entire current snapshot equals the previous snapshot with precisely that correction. state.rs is in scope solely to expose its existing pure surrounding_replacement_final_snapshot to the sibling module. No executor, fallback behavior without an observed field or key binding changes. Preserve all text outside the adjacent pair on manual repeats.

#### TD-186 · E, no synthetic Firefox interior acknowledgement

D is rejected. Two separate Plasma Firefox fixtures (160 and 700 ms stability) showed the same incorrect replacement to the right of the caret after the *second* shift pair. No IBus caret callback followed the first manual result. AT-SPI reported 16/22, the next relative edit landed at 22/22. Do not admit an interior repeat using accessibility alone, including after a delay. Keep the full exact IBus result requirement. Chrome's distinct exact-range path passed 3/3 interior cases and GNOME Chrome passed 4/4. Kate sends a distinct 8 → 32 deletion/result sequence immediately after the first undo, with no reset. Bind this narrowly to an observed editor identity.

#### TD-294 · Writer safety, and TD-186 review

An existing Plasma Writer GTK3 defect affects these actual pairs. Original J and D in the same private session reported 31/31 through IBus. AT-SPI supplied 32/32, but relative deletion in Writer still consumed the previous separator in a longer line. Keep the Writer observer's existing single-word behavior, and refuse a relative pair turn if a missing separator would have to be synthesized from a different transport. No alternate delivery. Also require a fresh matching field for an already pinned KDE repeat, bind a pre-existing prefix and suffix to the exact callback, and require a real IBus result for interior relative edits on both desktops. No setting, shortcut, model, infrastructure or service change.

#### TD-292 and TD-186 · Pair results on F

On 21 December 2026 the isolated Mini ran candidate F from ad5ab385 plus the declared patch. IME SHA-256 `1ff9c6a24cb08d9e652eca9821c756ab1aa9278af54f07e859a1df8d67454bea`. The binaries carry the unreleased working tree's 1.0.176 package number. Preserve the hash when comparing with the public tag. Neither workstation was updated.

TD-292. The right remainder of «одно йучёткой» had no reading in the frozen package. The proposal and the transition verifier now use the same test for an independently attested target. In the boundary path only, a completed empty warm lookup can use an exact singular form from [the reproducible lexicon](../../data/lexicon/README.md#exact-technical-forms-at-a-word-boundary) or a bounded lookup of an omitted diaeresis. Original spelling stays intact. A cold provider, a clean right-hand word or an unconfirmed second correction cannot authorize a move. The 918 recorded forms are data, with no change to the installed model. Small and full V13 boundary tests passed 7/7 each. The same seven tests are reported separately for the two inputs. The controls include «одной учёткой», «план урока» and a remaining transposition in «вариант ысотрудничетсва». The latter must not trigger a speculative two-edit rewrite.

TD-186. Observe the word immediately before the caret within the same line and require a contiguous owned pair. For a client missing surrounding text, the Plasma reader can corroborate an observed start and the exact preedit projection. The existing verifier and executor own all mutations. Do not write through AT-SPI. Moving Home/End revokes a stale tail. The second review tightened the field binding, exact neighbors and the receipt for an interior relative deletion. No synthetic Firefox acknowledgement for a suffix. The focused pair suite and active-word each passed 14/14. D was discarded after the suffix failure above. Do not install the investigation binaries.

Private application checks use separate temporary profiles, display, bus and input namespaces. Each row counts one scenario once, regardless of the number of gestures. Verify exact text, caret and selection in editors and browsers. In Bash read back the submitted line and check the layout probe after the requested number of turns. Terminal checks for a single and a double turn use separate lines. They do not prove an unobserved intermediate screen.

| Environment and operation | PASS | FAIL | First observed discrepancy |
|---|---:|---:|---|
| Plasma X11 XRDP Chrome, end of line | 10 | 0 | All seven corrections followed by undo, redo, undo. Three intact controls. |
| Plasma X11 XRDP Firefox, end of line | 10 | 0 | Same actions and controls. |
| Chrome, before an existing suffix | 3 | 0 | Two changes and a control, including undo and redo. |
| Firefox, before an existing suffix | 1 | 2 | Both changes and undos correct. Redo refused with suffix retained, TD-224. |
| Chrome and Firefox, between existing prefix and suffix | 6 | 0 | Three per browser. Space only. The new and existing separators both remain. |
| Kate and KWrite in Plasma | 8 | 0 | Three corrections with undo and redo plus a control per editor. |
| Writer GTK3 in Plasma | 1 | 3 | All changes correct. Unsafe relative undo declined, TD-294. |
| GNOME Text Editor GTK4 in Plasma | 1 | 3 | Changes and first undo correct. Redo did not apply, TD-182. |
| Konsole, GNOME Terminal and Ptyxis in Plasma, Bash | 24 | 0 | Eight checks per terminal including controls. |
| Kitty in Plasma, Bash | 7 | 1 | No stored undo on the long phrase in the single-turn case. Prefetch missed on this line. See TD-293. |
| WezTerm in Plasma, Bash | 1 | 3 | Cyrillic reached Bash unchanged. Legacy preedit present. Missing pair scope in XIM, see the final TD-186 diagnosis below. |
| Separate Mutter Wayland Chrome | 4 | 0 | Three corrections with undo and redo plus a control. |
| Separate Mutter Wayland Firefox | 3 | 1 | First undo failed. The remaining two and the control passed. See TD-295. |

The primary set totals 79/92 including 13 failures. Space was directly checked on 55 damaged lines with 52 successes. All 25 clean lines stayed intact. The other 12 damaged lines observe a single terminal gesture without an intermediate text read. The separate order check in GNOME Firefox gave 3/4 again. Changing which pair appeared first moved the failure from «одно йучёткой» to «должн ыбыть». This repeat is excluded from 79/92. Both Firefox runs recorded 20 Shift press/release events observed by the daemon owner for five requested gestures and four automatic undos. The first stored record gets deferred and then cleared on the next key without a take. The later records show take and restore. Chrome recorded 24 such events and six undos for six requested gestures. See `gn-order.json` next to the focused logs. Check delivery of the first command and the postcondition separately. No root cause for that order dependence is established. The XRDP diagnostic reader rejects the Mutter device. GNOME results use the actual actor field records only and carry no XRDP diagnosis. Physical keyboard, installed sessions, Plasma Wayland and other field types remain unverified. No claim of broad correction quality or release acceptance.

Evidence under `/home/ubu/.cache/lay/development/pair-context-20261221-05Tix8zx` includes `results.py`, `summary.json`, `proof/seq/*-{liveFdec,extraFdec}.fields` plus their diagnostic JSON and `proof/pair-context-20261221-05Tix8zx/` with actor order, manifest, hash and focused logs. Raw private traces remain on Mini under `/home/e/projects/lay-development-runner/session-recovery-171-q03VFoUP/1724/tools-1219/seq`. For the separate issue triage, `public-coverage.json` records seven open issues matched to the register once each and the read-back of labels on #83, #84 and #85. No issue was closed.

#### TD-113 · Explicit replan for the boundary verifier proof

The first changed-source gate for F rejected the single call substitution in the transition verifier on the V4 byte pin. Preserve that rejection as evidence. Stop runtime edits after the two reviews. This separate check concerns only `tests/td113_hybrid_source_contract.rs` and the [pinned successor decision](../architecture/decisions/2026-12-21-td113-boundary-verifier-successor.json) on ad5ab385. Do not edit the historical manifest. Keep every other protected artifact and the mode check. The new comparison must authenticate both sides of the exact call change and reject any unrelated bytes. Expanding general phrase recognition would affect unrelated typo and split rules and is excluded. Roll back the guard and runtime call together if the decision is withdrawn. No authority, installation, model or release change.

#### TD-263 · First-word trace evidence in the pair regression controls

Same Mini, F binaries and isolated actors. The independent focusFdec controls under `controls/seq` yielded 34 PASS, 0 FAIL, 2 BLOCKED. Plasma X11 XRDP Chrome and Firefox each passed DS04, DS02 and TAB01. Kate and KWrite each passed DS01, DS15, DS16, TAB01–03, held Shift and ordinary Space. Kitty and Konsole passed DS04. GNOME Chrome and Firefox passed TAB01/02, DS15/16 and the second-word z control in both actors. Each first z showed «zoom» twice but the 12-line marker did not prove continuity. The XRDP-only diagnostic parser cannot certify the Mutter session. Preserve both blocked records. The proposed follow-up would run the same first- and second-word controls without the preceding four gestures, counting exact occurrences of the original pre-key trace anchor before and after the key. Keep the existing 12-line uniqueness, focus, trusted event, caret, visible offer and Backspace checks. A short run cannot certify the long one. No runtime edits.

#### TD-113 · Guard-only verification

The immutable V4 manifest pins `transition-verifier` to the 20,636-byte predecessor. The new check also pins the complete 20,632-byte successor plus both decisions, tests the single substitution in reverse against the original digest, and keeps the original executable/special mode check. No runtime source changed after F. The first run's 1/3,765 failure in TD-113 is retained as `proof/pair-context-20261221-05Tix8zx/first-F/SUMMARY.json`. It supplied no successful reuse receipt. Focused 7/7. Six negative controls using read-only file overlays all failed the intended test. They covered restoring the old call inside the new decision, a second byte edit, executable bit, preflight manifest, successor decision and source decision. See `controls/pair-context-20261221-05Tix8zx/successorG.log` and `refusal-*.log`. The independent review of the guard change verified the reconstructed original bytes and the other seven protected artifacts. No P1/P2 findings for this check.

#### TD-186 and TD-292 · Final acceptance before pause

Limit the remaining work to the two requested TDs. The recovered TD-186 cases include «н еработает» and an existing multiword prefix that were absent from the ten-row early Space series. Use the same frozen F binaries and the same private Plasma browser actors in new sessions. Add only the missing variants, a distinct technical noun, two intact originals and a transposition still present after moving the first letter. Require each attested pair to alternate through three gestures at the exact caret. The damaged remainder should retain the entered text. Keep the primary results and all adjacent failures separate. No publication or installation.

For the final TD-186 refusal checks use the same release-profile IME and the same keyboard. In a separate profile interrupt after the left word via a verified transition between text → search → text, Home/End, or a selection followed by collapse. The previous left word must survive. Do not join that word to input in the other field. A fresh contiguous pair should still have its ordinary undo and redo. Compare the earlier WezTerm missing events and the Kitty single turn with a verified trip away from and back to the same terminal before entering a new pair. Record results for that state separately from a cold launch. No settings changes or delivery retries.

Correction to the initial WezTerm diagnosis. The terminal fixture exports per-step `events` and filtered `TRACE183` records. An empty XKB mode array for the Space-only step does not measure IBus delivery. Both runs contain legacy preedit key events and full_no_apply. To isolate the TD-186 boundary, retain only the type, stage and refusal reason of the existing native document and Space trace events for the same cases. Compare with the Kitty terminal path. Do not change any route to obtain a pass.

#### TD-292 and TD-186 · Acceptance and pause on 21 December

The final changed-source check on Mini accepted 3,765/3,765 (3,729 correctness, 36 package). All executed, none reused. The evidence store reported `missing_record` after the failed V4 check. Architecture, registered test list, formatting, Cargo check for library and bins, and field scope passed. The optional action replay had no recent_actions.jsonl. Performance and physical release qualification were not run. The guard-only follow-up changed no product source or client binaries. The evidence of the client trials belongs to F.

TD-292. In both Plasma X11 XRDP browser input fields (Chrome and Firefox), seven original trials, three case and clean controls, and seven additional trials form 17 distinct inputs. Eleven changes and six preserved controls passed per client. For every change compare all four actual states after Space, undo, redo and undo again, with exact caret, spaces, and RU mode. There are 50 successful observations per browser. The older Firefox actor labels the third gesture `redo`, but alternates the actual expected string by position. The independent recheck in `accept/check-steps.py` compares the strings, cursor and mode by position. It includes «н еработает», «сейчас н еработает», «одно йучёткой», «Ищи все вариант ысотрудничества» and the intact controls. The right remainder with an unresolved transposition was preserved as specified in the preflight. This verifies the single-transfer change on that input class. No release or update check.

TD-186. In both browsers, 4/4 additional field checks passed. After text → search → text the other field kept its own text. Home/End and a selection followed by collapse also invalidated the previous ownership. A fresh contiguous pair was corrected and reversible. With existing text on both sides, the three prior Space checks passed per browser. With a suffix only, the second manual gesture remains unconfirmed in Firefox as recorded for TD-224. All scenarios together per Plasma browser are Chrome 27/27 and Firefox 25/27 (17 end, 4 interruption, 3 interior Space, 3 suffix with turns). These include the prior rows and cannot be added to them again.

The same-field return test in Kitty with Bash passed 4/4 including the single turn. The earlier failed attempt remains in TD-293. In WezTerm the result was 1/4 at launch and 1/4 on return. A separate Space-only diagnostic reproduced 1/4 in WezTerm and 4/4 in Kitty. WezTerm received legacy IBus preedit. At the second word the native observer in `kde/native_document.rs` returns `native_not_chrome`. Projection is refused with `pair_scope_missing` and `replacement_changes_uneditable_prefix`. The two-word change must remain denied without a certified line. The WezTerm XIM spelling proof in `kde/native_document/wezterm.rs` only authorizes manual toggle and its recorded spelling inverse. An automatic edit needs an independently approved field integration decision under the frozen scope, a fresh pane, shell, prompt, caret and separator proof on the same line and a verified inverse. Preserve the existing executor and all exclusions. Do not remove the Chrome guard, reinterpret the manual receipt or use a terminal mirror as permission. TD-186 remains partial.

Private records in `/home/ubu/.cache/lay/development/pair-context-20261221-05Tix8zx` include `accept/seq/*-{pairAcceptF,pairEdgesF,pairReasonF}.fields`, `accept/{chrome,firefox}-17.json`, `controls/seq/*-focusFdec.fields`, and `proof/pair-context-20261221-05Tix8zx/{changed-G.log,confirmed-G.json,graph-G.log,scope-post-G.json}`. The two standalone GNOME z controls are still blocked. No investigation of another TD started after the pause request. Only the obsolete isolated executable copies for A–E were removed (279,695,360 bytes). The source, hashes, diagnostics, current F binaries and shared build cache were retained. No release, installed files, services or personal sessions were changed.

#### TD-186 · WezTerm pair preflight on 22 December

Owner `/home/ubu/projects/lay-model-repair-176-20261220`, source 1.0.176 at `76a20b30`. Resume after the 21 December pause. On Plasma X11 the first failed transition is legacy preedit → KDE document observation (`native_not_chrome`) → no adjacent pair → no boundary correction. Baseline Bash 1/4, Kitty 4/4. The isolated active-word baseline again passed 14/14. This is separate field integration, C02/C03/C05/C07/C10. The [exact decision](../architecture/decisions/2026-12-22-wezterm-observed-space-pair.json) lists the only eligible source and test paths. The change record also covers the active scope, handoff, this journal, debt row and generated source binding. No runtime installation or release. The declined alternative of inferring an editable terminal range from a local suffix cannot prove foreground Bash, prompt, pane or caret. Revisit only with independently observed input evidence.

#### TD-186 · WezTerm verified input on 22 December

The private Plasma X11 fixture used the installed WezTerm executable, a fresh Bash with Readline, the existing XRDP keyboard driver and instrumented Lay binaries. The first loss was the absent observation of the word left of the separator in a legacy XIM preedit. At baseline `76a20b30`, Bash preserved the clean pair and missed all four required changes (1/5 in `spaceXimBase`). The earlier four-case series omitted the short pair.

After the KDE native reader rules out Chrome, the WezTerm reader can now supply an observed prefix for the existing Space continuation. It requires the foreground Bash, single pane, current caret, one-line cells, same prompt identity, settled admission and fresh material. The final row is read again before erasure. The executor accepts a sealed action for a separator moving one letter with identical letters, case and trailing space. It refuses selections, stale evidence, another window or shell, unsupported cells and ambiguous rows. A manual turn must prove the same field again. No additional input owner, timer, IBus capability, general shell editing, model change or GNOME adapter change.

Three rejected approaches remain in the private record. A required the original pre-Space admission after the word had closed. B allowed the exact successor but at normal speed the release could still be pending. Holding Space for 185 ms changed that result. C listened only to the slower release branch. Revisit these designs only if word closure, the client's presentation guarantee or the two release paths change. D required both the decision and the actual release in either order. E also propagates output errors through the regular callback cleanup. The independent reviewer rechecked the cleanup in source. No injected transport fault was used for that review.

On E (IME SHA-256 `c597a1fe2d2d1550b97c9134f44f14389a09f6608d6335f9357ef5355f22ebdf`), each verified XIM session passed 5/5, one with initial focus and one after a round trip to another window. For `одно йучёткой`, `должн ыбыть`, `ищи все вариант ысотрудничества` and `н еработает`, check the row and caret after Space, undo, repeat and undo again. Keep `план урока` unchanged. The two series checked 34 rows, the Russian layout after each gesture, the decoded next key and Bash's actual submitted input. Six separate checks covered 6, 32 and 185 ms Space holds. Two next-letter interruptions left both words and the following letter intact. Focused source checks passed 36/36 and active-word 14/14.

On D, starting the same typo again on a different line after an undo sometimes produced no new correction before the first gesture. That sequence cannot prove a failed repeat on the original line. Retain the raw `spaceXimD` result, and require the intermediate text before each repeat. A separate family of fresh terminal launches produced literal Latin keys with no IME trace. The failed launches remain in TD-175 and are excluded from claims about active XIM. No stable cold-start, physical keyboard, installed runtime, updater or release acceptance follows from this experiment.

In `td186-wzhistory-spaceFieldE.fields` the XIM session first restored and repeated the single-word correction `првиет → привет`. For `одно йучёткой` it then showed a correction and a manual undo. Retyping it on the next line produced `rank/full_no_apply` before any gesture. This reproduces the history-sensitive precondition without assuming that a second gesture failed. The private checks assert real text independently of events. Original traces were preserved.

Evidence root `/home/ubu/.cache/lay/development/wezterm-pair-20261222-bpfnAqho/`. In `proof/` see `check-rows.py`, `seq/td186-wz*-space*.fields` and `wezterm-pair-20261222-bpfnAqho/` for the event index, candidate hashes, focused and changed checks. The read-only review and discarded alternatives are recorded in `plan-final.json`. These checks used private sessions only. Runtime authority on both workstations stays unchanged.

#### TD-186 and TD-292 · Field results on E

In Plasma each browser produced the right text and caret at Space in all 17 distinct cases. Eleven involved a correction and six preserved the original. Each changed pair also passed undo and redo. Firefox passed 17/17 scenarios, including three gestures on each of the 11 corrections. In Chrome, 16/17 completed the full scenario. On `план ыаккаунта`, the third Double Shift produced `планы frrfeynf ` once. The field observation confirmed the previous edit but the expected restore event was absent. The next gesture found no saved undo and took the regular word path. The identical seven-case subset then passed 7/7 on the previous F binary and 7/7 on E. Keep the intermittent third-turn defect separately as TD-296. The repeat does not supersede the failure. No cause has been attributed to XIM or to this diff. Neither Chrome's transport nor its field receipt policy was changed.

Other controls covered normal typing, held Shift, completion, Tab, repeated gestures and layout. The initial result was 35/36 with the GNOME Firefox `z2` trace anchor unconfirmed. Both Firefox anchor probes passed in an isolated repeat. Kate and KWrite passed 8/8 each. WezTerm with XIM passed all five additional Tab and active-composition controls. Across 12 isolated WezTerm launches on E, five failed before a Space decision could be observed. They entered Latin keys with no matching correction trace. Count these as launch failures in TD-175, never as passing inputs. The 12 runs used different probes and are not an estimate of field reliability.

See `proof/compare-browser.py`, `proof/browser-turns.json`, `proof/check-index.py`, `proof/verification.json` and `proof/wezterm-pair-20261222-bpfnAqho/closechrome-turn.json` under the evidence root. The input driver checked exact field values at every transition. Binary digests were verified per run. No other task was started.

#### TD-186 · Default stack check

The full changed check on E aborted in the existing TD-121 delayed erasure scenario before its last assertion. The regular harness reported a missing status. The isolated log (`stack-E.log`) showed a stack overflow. Under GDB the private test failed during ordinary committed typing in a nested handoff. The debug test frames used 914,992 and 526,448 bytes. The affected `process_pressed_key` frame occupied 174,256 bytes. On the same base and within the approved `managed.rs` scope, isolate construction of the rare native word-boundary observation from the enclosing future, following the TD-283 approach. Preserve the thread budget, fixture, key sequence, checks and decisions. Retest the original exact regression and the affected closure.

F boxed only the conditional lookup and reduced the debug key frame by 1,360 bytes to 172,896 bytes. The exact test still overflowed, so the change was discarded. Do not retry it without new stack measurements. For the existing regression check only, extend the TD-186 verification scope to `src/bin/lay_ibus_engine/context_admission/adapter/tests/residuals.rs` under cfg(test). Use the existing boxed fixture convention for the handoff that retains complete engine states. No changes to the reducer, workload, limits, timeout, assertions, coverage or E runtime. Verify the default stack and compare the engine bytes.

G keeps E's runtime sources and boxes the two existing calls that build and hand off the TD-121 source fixture. The delayed-erasure check and the ordinary key-frame budget check passed 2/2 on the original thread stack (`stackG.log`). Timing limits and assertions are identical. The reviewer request covers the fixture diff and the ordinary field path.

Final verification. The reviewer confirmed that the two boxed operations are inside the test module, with identical arguments, assertions, order and timeouts. All 13 prior IME source files match E. The G rebuild of lay-ibus-engine is byte-identical to E. The client observations therefore cover the same binary. The mandatory changed-source run passed 3773/3773 with 3773 executed and 0 reused. The focused subsets overlap this count. Gate evidence is in `proof/wezterm-pair-20261222-bpfnAqho/` under the same evidence root, especially `gateG.log`, `changed-G.log`, `confirmed-G.json`, `graph-G.log`, `scope-post-G.json`, `stackG.log`, and `wG/built.sha256`. No release or installation.
