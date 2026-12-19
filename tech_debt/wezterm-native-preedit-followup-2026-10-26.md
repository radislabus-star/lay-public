# WezTerm: native lifecycle and absent visible continuation

Status: OPEN_NATIVE. Priority: P1. Owner: existing WindowInteraction and KDE
presentation adapter; no new input owner or delivery route. Follow-up from
the original shared-native release group, not closed by publication100.

## Measured facts

Source100 closure9e1486e38397f45e824ffc4471649ce8e90f1b8fbc09abc0bf45f2347f1a426e;
loaded engine2662296 SHA443576475a38806da3c7e3e433f91869a57ffe3855374a20fc80f27b844c3811.
First fresh terminal sequence Kitty5PASS,Konsole5PASS,WezTerm5FAIL. Ordinary
WezTerm text reaches the raw PTY, Double Shift leaves it unchanged, Tab inserts
literal tab. Raw CROOT/release100b2-terminal-controls/wezterm-{basic,five}/result.json.

One bounded hint-only diagnostic with logging later passes functional Tab;
this does not replace the five original failures. Its actual IME update emits
only4characters, typed prefix, cursor4, and the saved hint frame shows a green
typed prefix without continuation. Tab acceptance is not visual acceptance.
Raw CROOT/release100b2-wezterm-hint-diagnostic/{engine-trace.jsonl,terminal/result.json,terminal/hint.png}.

WezTerm20240203-110809-5046fc22 runs on X11 with XMODIFIERS=@im=ibus. No user
WezTerm config exists in the examined home/private XDG config paths. The actual
protected IBus has --xim; the existing ibus-x11 helper is on display71 and the
same session bus. Permanent missing-XIM and disabled-user-config explanations
are not supported. Official protocol description:
[WezTerm use_ime](https://wezterm.org/config/lua/config/use_ime.html).

## Next bounded work

Separate intermittent lifecycle/input readiness from deterministic presentation.
For the former retain the first failing received-callback/admission transition;
do not attribute the entire five-case final symptom to a guessed cause. For
the latter locate the existing preview policy that emitted only the typed
prefix despite an available completion. Reuse neighbouring KDE terminal
adapters and the common owned-word contract; preserve GNOME and Kitty/Konsole.

Acceptance requires fresh real client input, repeat/negative schedules, visible
continuation with ordinary typed letters, exact Tab result, loaded bytes and
latency coverage. Do not force a test-only IM module, add sleeps or weaken
source/owner/verifier guards to make the existing row PASS. Keep original
raw verdicts and distinguish whole grid, short controls and diagnostics.

## 2026-12-19 · TD-175 and independent TD-216

Base 5e662211. Fresh, network-isolated Plasma X11, private XRDP keyboard,
WezTerm 20240203-110809-5046fc22 and Bash Readline. Standard desktop
entry launched through GIO with a clean private home. The shell reads
only the synthetic test input. The first three red stderr lines on the
screenshots originate in the test session and precede the prompt.
Loaded IME 4a6371521368587972c2607336b96eec6a1b12a9e2edeaf07f05e6b6836b8d44.

- menu1 and fresh1 have an XIM input context and real key delivery.
  TAB01, DS05 and TAB02 each passed, including three separate lines per
  case (initial, one gesture, two gestures), a next-letter probe, KDE
  and IBus. Each run has seven nonempty previews with no rectangle.
  The first and fourth typed letters remain inside green preedit.
- At cursor (5,3), the mux reports 800 by 528 px for 80 by 24 cells.
  The XIM spot is (162,238,0,0). Pixels show the prefix starting at
  (162,216), the expected suffix begins at (172,216) or (202,216).
  The second word has a different spot. No guessed panel padding is needed.
- diag, diag2, focus1 and ww1 had no XIM_CREATE_IC_REPLY **before**
  sending a key. Refocusing and a second window did not establish it.
  These are blocked setups. The actor never tried the first letter.
  The [client library](https://github.com/wez/xcb-imdkit-rs/blob/215ce4b08ac9c4822e541efd4f4ffb1062806051/src/lib.rs#L446-L464)
  may attempt to connect on the key itself. Check receipt of that key
  and the resulting text before attributing the entire failure to Lay.
- TD-216 is separate. xw4 did not establish an X11 active window on a
  nested Wayland desktop. xw5 explicitly selected XWayland for the private
  terminal only. Tab succeeded but first Double Shift left both words in
  RU, and DS05 setup could not establish the matching factory. This is
  a nested KWin fixture without a kernel keyboard. Neither native Wayland
  nor physical keyboard compatibility follows from it.

The generic diagnostic parser does not know the terminal actor's FINISHED
marker or all wire rows. Original RESULT records, FINISHED count, raw
PTY lines, input hashes, loaded PID hash and pixel frames are retained
separately. Local records are under ~/.cache/lay/development/td175-20261219,
with source paths in the individual observation files. No live install.

### Separate first key and suffix experiments

Engine bca9a9f2, private X11. In e1-verify and fast-speed the XIM
negotiation repeated even *after* input. XKB groups 1/1/1 and both
RU selectors agreed. Four intended letters followed by Tab resulted in
literal ghjd with zero engine callbacks. In e2-menu and e2-direct the
same engine observed the input and both positions gained the suffix.
Their timing parser failed after FINISHED, so use them as diagnostics.
Fast-compare measured 15.815 to 29.807 ms from the last engine press
to the final nonempty preview signal, seven observations. This measures
publication, not compositor paint. The screenshot after opening another
dialog still showed the suffix. Recheck that separately with an X11
focus/structure subscription scoped to the current hint revision.
The typed prefix still used the client inverse preedit style.

Upstream [issue 5125](https://github.com/wezterm/wezterm/issues/5125)
covers X11 input initialization. Compare the [old dependency](https://github.com/wezterm/xcb-imdkit-rs/blob/215ce4b08ac9c4822e541efd4f4ffb1062806051/src/lib.rs#L420-L426)
with the [initialization guard](https://github.com/wezterm/xcb-imdkit-rs/blob/212330f7c6c37794d78061a773e8f4f9e4785bbb/src/lib.rs#L425-L444)
selected by [the newer client](https://github.com/wezterm/wezterm/blob/e832d45d/Cargo.lock#L7753-L7755).
Test three fresh GIO sessions per version. First use the full functional
and visual actor, then two short first-letter samples per version. This
comparison changes the client binary, so it cannot isolate the upstream
commit itself. The test only binds the two extracted executables inside
an unshared private mount namespace. Package 20261218-131945-e832d45d,
SHA256 eda5b868cdb7575f97efbd579ae2f28aec3369f98d044a618c0c124d24c1b08b.
Keep the installed 20240203 results independent from the newer client.

### Second review and client split

F on 0d18fc8aaf2e6ce20cb62a5fb2627dbe1e28fd6fb882c58188e89473dcb31ed4.
Mini, GIO menu, Plasma X11, XRDP. WezTerm 20240203 passed TAB01, DS05
and TAB02. Seven of seven functional images show the intended white
background and dark glyphs. In eight more images the continuation was
visible after the first or third letter of the first or second word.
The prefix remained inverse in all eight, so VIS01 failed. Tab yielded
“привет ”, Space “привет при ” and Backspace “пр”. Switching to a
dialog cleared the hint, confirmed by geometry and the pixels of the
old window. On the newer client the same display checks apply to six
functional and eight visual images. Moving the window changed the rect
from [202,216,10,22] to [106,146,10,22] before Tab produced “проверка ”.

Only two of three fresh launches established XIM in the installed
version. In the third, neither the first letter nor the rest reached
the engine and Bash received “ghjd”. All three newer launches obtained
XIM. This small sample does not establish a startup success rate.
On the newer client the first gesture after TAB01 and the second
gesture in DS05 failed, with TAB02 passing. Keep these separate in
TD-217. Kitty and Konsole passed the TAB01 text control. No global
changes, terminal config edits or installation.

F review 8/10. G keeps the same scope. An old lookup could finish
after the point was withdrawn with the same pending frame. Retire
the task on withdrawal, serialize the blocking window reads with the
original deadline and discard abandoned jobs. Reject a mismatch of
one column or row. The visual adapter accepts only an unambiguous
centered grid and cannot grant mutation authority. This deliberately
excludes ambiguous custom padding. Do not mask prefix styling by
printing text prematurely or painting over the client's glyphs.
Evidence in ~/.cache/lay/development/td175-20261219/f1-verified.json
includes per-client keys, exact text, image counts and raw log digests.

### Candidate G and control, December 19

Engine 31e66ae3d26e68eb39be07a2c217db43a0071fd28e1c998262514237866c3d64,
from 5e662211. Architecture, scope, source binding, active-word 14/14,
two named geometry tests and 3723/3723 correctness and package cases
passed on Mini. Review findings from F addressed within the same
display scope. This build was neither installed nor published.

In g1-stable all three text cases passed. Seven functional frames and
eight VIS01 frames show the suffix fitted to the grid. The median for
seven key-press to hint signals was 22.326 ms and the maximum was
28.860 ms. These are signal timings, not screen latency. Eight inverse
prefix findings keep VIS01 open. Screenshots also show three unrelated
stream FD warnings at the private Bash prompt. Confirmed focus clearing,
move in g1-move, text controls in Kitty and Konsole. Color/appearance
of the other terminals is outside that text control.

b0-nightly on unchanged 4a637152 and g1-nightly on 31e66ae3 both
failed all three text cases. The gesture failing first varies across
trials. Before, eight VIS01 frames lacked a suffix. After, eight VIS01
frames and all five available functional frames showed it. All eight
typed prefixes still appeared inverse. Keep TD-217 for the gesture and
TD-160 for the prefix, plus this task's intermittent XIM startup issue.
Cold launches with no callback cannot be repaired at hint publication.
Do not count this task as a completed release fix.
See ~/.cache/lay/development/td175-20261219/{b0,f1,g1}-verified.json,
g1-stable-TAB01-s0hint.png, steps, g/{source,built}.sha256.
