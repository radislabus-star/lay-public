# KDE daemon policy

`focus_policy.rs` owns KDE foreground-policy conversion and its single
unavailable-state flag. The existing `focus_guard` facade selects it only for
the resolved KDE backend; GNOME logic stays outside here. Rust helper names
for current callers/tests are preserved through re-exports.

[focus_observer.rs](focus_observer.rs) implements the authenticated transport.
The daemon and IME both import it as `kde_focus`. Observing focus does not
authorize an edit or change keyboard capture and output.
