//! Hot runtime field contract.
//!
//! The hot input path must read compact field state and tiny renderer metadata.
//! Full dictionaries, generated forms and full NANDA traces are cold/reference
//! authority. They may build or verify the field, but they must not become the
//! live daemon's default memory object.

use crate::text_backend::TextBackendPreference;
#[cfg(test)]
use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

const ROUTE_DAEMON: u8 = 0;
const ROUTE_IME: u8 = 1;
#[cfg(not(test))]
const AUTHORITY_FIELD_SNAPSHOT_ONLY: u8 = 0;
const AUTHORITY_FULL_REFERENCE_ALLOWED: u8 = 1;

static PROCESS_ROUTE: AtomicU8 = AtomicU8::new(ROUTE_DAEMON);
static PROCESS_AUTHORITY: AtomicU8 = AtomicU8::new(AUTHORITY_FULL_REFERENCE_ALLOWED);

/// Bounds glibc's per-thread allocator arenas before hot runtime workers start.
///
/// systemd supplies the same policy to lay-daemon through MALLOC_ARENA_MAX, but
/// IBus launches its engine outside that unit. Applying mallopt in both entry
/// points keeps allocator retention independent of the parent process.
pub fn constrain_runtime_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        // glibc malloc.h: M_ARENA_MAX = -8.
        let _ = libc::mallopt(-8, 2);
    }
}

#[cfg(test)]
thread_local! {
    // Tests exercise IME and daemon authority in parallel. Their temporary
    // policies must not leak into unrelated correction routes in another
    // test worker; the production process still uses the atomics above.
    static TEST_PROCESS_POLICY: Cell<Option<HotFieldPolicy>> = const { Cell::new(None) };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotRuntimeRoute {
    Daemon,
    Ime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotAuthority {
    FieldSnapshotOnly,
    FullReferenceAllowed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotFieldPolicy {
    route: HotRuntimeRoute,
    authority: HotAuthority,
}

impl HotFieldPolicy {
    pub fn daemon_for_text_backend(backend: TextBackendPreference) -> Self {
        let authority = if backend.should_try_ime() {
            HotAuthority::FieldSnapshotOnly
        } else {
            HotAuthority::FullReferenceAllowed
        };
        Self {
            route: HotRuntimeRoute::Daemon,
            authority,
        }
    }

    pub const fn ime() -> Self {
        Self {
            route: HotRuntimeRoute::Ime,
            authority: HotAuthority::FieldSnapshotOnly,
        }
    }

    pub const fn route(self) -> HotRuntimeRoute {
        self.route
    }

    pub const fn authority(self) -> HotAuthority {
        self.authority
    }

    pub const fn allows_full_reference_authority(self) -> bool {
        matches!(self.authority, HotAuthority::FullReferenceAllowed)
    }

    pub const fn allows_full_nanda_authority(self) -> bool {
        self.allows_full_reference_authority()
    }
}

pub fn set_process_policy(policy: HotFieldPolicy) {
    #[cfg(test)]
    {
        TEST_PROCESS_POLICY.with(|slot| slot.set(Some(policy)));
    }

    #[cfg(not(test))]
    {
        PROCESS_ROUTE.store(encode_route(policy.route), Ordering::Relaxed);
        PROCESS_AUTHORITY.store(encode_authority(policy.authority), Ordering::Relaxed);
    }
}

pub fn process_policy() -> HotFieldPolicy {
    #[cfg(test)]
    if let Some(policy) = TEST_PROCESS_POLICY.with(Cell::get) {
        return policy;
    }

    HotFieldPolicy {
        route: decode_route(PROCESS_ROUTE.load(Ordering::Relaxed)),
        authority: decode_authority(PROCESS_AUTHORITY.load(Ordering::Relaxed)),
    }
}

pub fn process_allows_full_reference_authority() -> bool {
    process_policy().allows_full_reference_authority()
}

#[cfg(not(test))]
const fn encode_route(route: HotRuntimeRoute) -> u8 {
    match route {
        HotRuntimeRoute::Daemon => ROUTE_DAEMON,
        HotRuntimeRoute::Ime => ROUTE_IME,
    }
}

const fn decode_route(value: u8) -> HotRuntimeRoute {
    match value {
        ROUTE_IME => HotRuntimeRoute::Ime,
        _ => HotRuntimeRoute::Daemon,
    }
}

#[cfg(not(test))]
const fn encode_authority(authority: HotAuthority) -> u8 {
    match authority {
        HotAuthority::FieldSnapshotOnly => AUTHORITY_FIELD_SNAPSHOT_ONLY,
        HotAuthority::FullReferenceAllowed => AUTHORITY_FULL_REFERENCE_ALLOWED,
    }
}

const fn decode_authority(value: u8) -> HotAuthority {
    match value {
        AUTHORITY_FULL_REFERENCE_ALLOWED => HotAuthority::FullReferenceAllowed,
        _ => HotAuthority::FieldSnapshotOnly,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotWordAuthority {
    Unknown,
    CommonSurface,
    L2SurfaceCenter,
    L2FormCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotWordReadout {
    pub authority: HotWordAuthority,
}

impl HotWordReadout {
    pub const fn is_known(self) -> bool {
        !matches!(self.authority, HotWordAuthority::Unknown)
    }

    /// A compact lexical center that may participate in a state transition.
    /// This deliberately excludes decoder-only forms: those may generate a
    /// candidate, but cannot by themselves authorize a live projection.
    pub(crate) const fn has_phase_authority(self) -> bool {
        matches!(
            self.authority,
            HotWordAuthority::CommonSurface | HotWordAuthority::L2SurfaceCenter
        )
    }

    pub(crate) const fn has_structural_center(self) -> bool {
        matches!(
            self.authority,
            HotWordAuthority::CommonSurface
                | HotWordAuthority::L2SurfaceCenter
                | HotWordAuthority::L2FormCenter
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HotSurfacePhaseReadout {
    pub(crate) exact_center: bool,
    pub(crate) l1_refs: usize,
    pub(crate) motif_refs: usize,
    pub(crate) covered_l1_refs: usize,
    pub(crate) residual_l1_refs: usize,
    pub(crate) coherence_milli: u32,
}

impl HotSurfacePhaseReadout {
    const MIN_FORM_L1_REFS: usize = 8;
    const MIN_FORM_MOTIFS: usize = 2;
    const MIN_FORM_COHERENCE_MILLI: u32 = 620;

    pub(crate) const fn settles_as_form(self) -> bool {
        self.exact_center
            || (self.l1_refs >= Self::MIN_FORM_L1_REFS
                && self.motif_refs >= Self::MIN_FORM_MOTIFS
                && self.coherence_milli >= Self::MIN_FORM_COHERENCE_MILLI)
    }

    pub(crate) const fn transition_mass(self) -> u32 {
        self.coherence_milli
            .saturating_add((self.motif_refs as u32).saturating_mul(40))
            .saturating_add(if self.exact_center { 240 } else { 0 })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HotBoundaryShiftReadout {
    original_left_chars: usize,
    pub(crate) original_left: HotSurfacePhaseReadout,
    pub(crate) original_right: HotSurfacePhaseReadout,
    original_left_form: HotWordReadout,
    original_right_form: HotWordReadout,
    pub(crate) candidate_left: HotSurfacePhaseReadout,
    pub(crate) candidate_right: HotSurfacePhaseReadout,
    pub(crate) candidate_left_form: HotWordReadout,
    pub(crate) candidate_right_form: HotWordReadout,
}

impl HotBoundaryShiftReadout {
    const MIN_DIRECT_MASS_GAIN: u32 = 150;

    pub(crate) const fn candidate_settles(self) -> bool {
        (self.candidate_left_form.has_structural_center() || self.candidate_left.settles_as_form())
            && (self.candidate_right_form.has_structural_center()
                || self.candidate_right.settles_as_form())
    }

    pub(crate) const fn mass_gain(self) -> u32 {
        self.candidate_left
            .transition_mass()
            .saturating_add(self.candidate_right.transition_mass())
            .saturating_sub(
                self.original_left
                    .transition_mass()
                    .saturating_add(self.original_right.transition_mass()),
            )
    }

    const fn original_pair_settles(self) -> bool {
        (self.original_left_chars >= 3
            && self.original_left.exact_center
            && (self.original_right_form.has_structural_center()
                || self.original_right.exact_center))
            || (self.original_left_chars >= 2
                && self.original_left_form.has_structural_center()
                && self.original_right_form.has_structural_center())
    }

    const fn reanchors_one_letter_left_fragment(self) -> bool {
        self.original_left_chars == 1
            && self.original_left.exact_center
            && !self.original_right.exact_center
            && !self.original_right_form.has_structural_center()
            && self.candidate_left.exact_center
            && self.candidate_left_form.has_phase_authority()
            && self.candidate_right_form.has_structural_center()
    }

    pub(crate) const fn has_direct_apply_mass(self) -> bool {
        self.candidate_settles()
            && !self.original_pair_settles()
            && !self.original_right.exact_center
            && (self.mass_gain() >= Self::MIN_DIRECT_MASS_GAIN
                || self.reanchors_one_letter_left_fragment())
    }
}

#[derive(Debug, Default)]
pub struct HotFieldSnapshot;

/// An omitted diaeresis may be checked against the same warm morphology
/// package. Never apply this to another letter, change the surface or
/// enumerate combinations. Bound the work on long unknown input.
fn attested_dotted_form(lower: &str) -> bool {
    if lower.contains('ё') || !lower.contains('е') || lower.len() > 64 {
        return false;
    }
    let mut dotted = lower.to_owned();
    for (offset, _) in lower.match_indices('е').take(3) {
        let range = offset..offset + 'е'.len_utf8();
        dotted.replace_range(range.clone(), "ё");
        if crate::nanda_wave::l2_field::cached_morphology_slot_identities_for_surface(&dotted, 32)
            .is_some_and(|slots| !slots.is_empty())
        {
            return true;
        }
        dotted.replace_range(range, "е");
    }
    false
}

impl HotFieldSnapshot {
    pub const fn current() -> Self {
        Self
    }

    pub fn word_readout(&self, word: &str) -> HotWordReadout {
        let lower = word.trim().to_lowercase();
        let authority = if lower.is_empty() {
            HotWordAuthority::Unknown
        } else if crate::lexicon::is_common_ru_word(&lower) {
            HotWordAuthority::CommonSurface
        } else if crate::nanda_wave::l2::l2_surface_foundation_has_authority(&lower)
            || crate::nanda_wave::l2_field::cached_surface_has_imported_binding(&lower)
                == Some(true)
        {
            HotWordAuthority::L2SurfaceCenter
        } else {
            HotWordAuthority::Unknown
        };
        HotWordReadout { authority }
    }

    /// Cold learning/evaluation authority for exact observed surfaces. Unlike
    /// morphology settlement, this does not treat a generated form as proof
    /// that the user actually typed an attested lexical surface.
    pub fn learning_surface_is_attested(&self, word: &str) -> bool {
        let lower = word.trim().to_lowercase();
        !lower.is_empty()
            && (crate::lexicon::is_common_ru_word(&lower)
                || crate::nanda_wave::l2::l2_surface_foundation_contains(&lower))
    }

    /// Reads a surface that may be reconstructed from a compact morphology
    /// center even when that exact inflected form is not a stored hot surface.
    pub(crate) fn form_readout(&self, word: &str) -> HotWordReadout {
        let surface = self.word_readout(word);
        if surface.has_structural_center() {
            return surface;
        }
        let lower = word.trim().to_lowercase();
        let phase = self.surface_phase_readout(word);
        let authority = if phase.exact_center {
            HotWordAuthority::L2SurfaceCenter
        } else if crate::nanda_wave::l2::l2_decoder_contains_surface(&lower)
            || crate::russian_lexicon::is_center_backed_russian_form(&lower)
            || crate::russian_lexicon::is_reference_backed_russian_form(&lower)
            || phase.settles_as_form()
        {
            HotWordAuthority::L2FormCenter
        } else {
            surface.authority
        };
        HotWordReadout { authority }
    }

    /// New pending-Space pair permission requires an attested target, not a plausible suffix
    /// attached to a known stem. This point read never admits a cold package.
    pub(crate) fn boundary_form_is_attested(&self, word: &str) -> bool {
        let lower = word.trim().to_lowercase();
        if lower.is_empty() {
            return false;
        }
        if self.word_readout(&lower).has_structural_center() {
            return true;
        }
        // Consult packaged exact forms only on a completed provider read.
        // Cold, failed and overflowed reads still carry no new authority.
        if crate::nanda_wave::l2_field::cached_morphology_slot_identities_for_surface(&lower, 32)
            .is_some_and(|readings| {
                !readings.is_empty()
                    || crate::lexicon::is_ru_boundary_tech_form(&lower)
                    || attested_dotted_form(&lower)
            })
        {
            return true;
        }
        process_policy().allows_full_reference_authority()
            && crate::russian_lexicon::russian_dictionary().contains(&lower)
    }

    /// Only an available bounded provider answer can attest absence. A cold,
    /// failed or overflowed lookup is unknown and cannot grant pair permission.
    pub(crate) fn boundary_observed_form_is_unknown(&self, word: &str) -> bool {
        let lower = word.trim().to_lowercase();
        !self.boundary_form_is_attested(&lower)
            && crate::nanda_wave::l2_field::cached_morphology_slot_identities_for_surface(
                &lower, 32,
            )
            .is_some_and(|readings| readings.is_empty())
    }

    /// Input authority is intentionally narrower than candidate plausibility.
    /// Decoder-only morphology forms may attract reconstruction candidates,
    /// but they cannot prove that the observed surface itself is stable.
    pub(crate) fn input_surface_readout(&self, word: &str) -> HotWordReadout {
        let surface = self.word_readout(word);
        if surface.has_structural_center() {
            return surface;
        }
        let phase = self.surface_phase_readout(word);
        let authority = if phase.exact_center {
            HotWordAuthority::L2FormCenter
        } else {
            surface.authority
        };
        HotWordReadout { authority }
    }

    /// Reads whether a projected layout target has a settled hot-field
    /// attractor. Keyboard mapping supplies a possible surface only; this
    /// readout decides whether that surface has enough compact lexical mass
    /// to enter the transition field.
    pub(crate) fn layout_projection_has_phase_authority(&self, word: &str) -> bool {
        let surface = self.input_surface_readout(word);
        surface.has_phase_authority()
            || crate::russian_lexicon::is_center_backed_russian_form(&word.to_lowercase())
    }

    pub(crate) fn surface_phase_readout(&self, word: &str) -> HotSurfacePhaseReadout {
        let readout = crate::nanda_wave::l2::l2_surface_phase_readout(word);
        HotSurfacePhaseReadout {
            exact_center: readout.exact_center,
            l1_refs: readout.l1_refs,
            motif_refs: readout.motif_refs,
            covered_l1_refs: readout.covered_l1_refs,
            residual_l1_refs: readout.residual_l1_refs,
            coherence_milli: readout.coherence_milli(),
        }
    }

    pub(crate) fn boundary_shift_readout(
        &self,
        original_left: &str,
        original_right: &str,
        candidate_left: &str,
        candidate_right: &str,
    ) -> HotBoundaryShiftReadout {
        HotBoundaryShiftReadout {
            original_left_chars: original_left.chars().count(),
            original_left: self.surface_phase_readout(original_left),
            original_right: self.surface_phase_readout(original_right),
            original_left_form: self.input_surface_readout(original_left),
            original_right_form: self.input_surface_readout(original_right),
            candidate_left: self.surface_phase_readout(candidate_left),
            candidate_right: self.surface_phase_readout(candidate_right),
            candidate_left_form: self.form_readout(candidate_left),
            candidate_right_form: self.form_readout(candidate_right),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_provider_absence_preserves_independent_reference_attestation() {
        const CHILD: &str = "LAY_TEST_BOUNDARY_REFERENCE_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().expect("test executable"))
                .args([
                    "--exact",
                    "hot_field::tests::warm_provider_absence_preserves_independent_reference_attestation",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .env(
                    "LAY_L2_PACKAGE",
                    concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/tests/fixtures/space_boundary_lexical_v2.bin"
                    ),
                )
                .output()
                .expect("isolated reference/provider proof");
            assert!(
                output.status.success(),
                "child stdout={} stderr={}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        set_process_policy(HotFieldPolicy::daemon_for_text_backend(
            TextBackendPreference::Uinput,
        ));
        let field = HotFieldSnapshot::current();
        assert!(
            crate::nanda_wave::l2_field::cached_morphology_slot_identities_for_surface("ыбыть", 32)
                .is_none()
        );
        assert!(!field.boundary_observed_form_is_unknown("ыбыть"));
        assert!(!field.boundary_form_is_attested("учёткой"));
        assert_eq!(
            crate::nanda_wave::l2_field::cached_surface_has_imported_binding("набираю"),
            None
        );
        let status = crate::nanda_wave::canonical_l2_status();
        assert_eq!(status["status"], "ready", "{status}");
        assert_eq!(
            crate::nanda_wave::l2_field::cached_surface_has_imported_binding("набираю"),
            Some(true)
        );
        assert_eq!(
            field.word_readout("набираю").authority,
            HotWordAuthority::L2SurfaceCenter
        );
        assert!(field.input_surface_readout("набираю").is_known());
        assert!(!field.word_readout("мнабираю").is_known());
        assert!(field.boundary_observed_form_is_unknown("ыбыть"));
        let word = crate::russian_lexicon::russian_dictionary()
            .iter()
            .take(4096)
            .find(|word| {
                !field.word_readout(word).has_structural_center()
                    && crate::nanda_wave::l2_field::cached_morphology_slot_identities_for_surface(
                        word, 32,
                    )
                    .is_some_and(|readings| readings.is_empty())
            })
            .expect("independent exact reference surface absent from incomplete provider");
        assert!(field.boundary_form_is_attested(word));
        assert!(!field.boundary_observed_form_is_unknown(word));

        set_process_policy(HotFieldPolicy::ime());
        assert!(!field.boundary_form_is_attested(word));
        assert!(field.boundary_observed_form_is_unknown(word));
        for surface in ["учёткой", "учеткой", "аккаунтом", "аптаймом"]
        {
            assert!(field.boundary_form_is_attested(surface), "{surface}");
            assert!(!field.boundary_observed_form_is_unknown(surface));
        }
        for damaged in ["йучёткой", "учёткйо", "однойу"] {
            assert!(!field.boundary_form_is_attested(damaged), "{damaged}");
        }
    }

    #[test]
    fn daemon_auto_backend_uses_field_snapshot_only() {
        let policy = HotFieldPolicy::daemon_for_text_backend(TextBackendPreference::Auto);
        assert_eq!(policy.route(), HotRuntimeRoute::Daemon);
        assert_eq!(policy.authority(), HotAuthority::FieldSnapshotOnly);
        assert!(!policy.allows_full_nanda_authority());
    }

    #[test]
    fn daemon_uinput_backend_can_use_full_reference_authority() {
        let policy = HotFieldPolicy::daemon_for_text_backend(TextBackendPreference::Uinput);
        assert_eq!(policy.authority(), HotAuthority::FullReferenceAllowed);
        assert!(policy.allows_full_nanda_authority());
    }

    #[test]
    fn process_policy_tracks_hot_authority() {
        let original = process_policy();
        set_process_policy(HotFieldPolicy::ime());

        assert_eq!(process_policy().route(), HotRuntimeRoute::Ime);
        assert_eq!(
            process_policy().authority(),
            HotAuthority::FieldSnapshotOnly
        );
        assert!(!process_allows_full_reference_authority());

        set_process_policy(original);
    }

    #[test]
    fn test_policy_override_does_not_leak_to_another_test_worker() {
        let worker = std::thread::spawn(|| {
            set_process_policy(HotFieldPolicy::ime());
            process_policy()
        });

        assert_eq!(process_policy().route(), HotRuntimeRoute::Daemon);
        assert_eq!(
            worker.join().expect("policy worker").route(),
            HotRuntimeRoute::Ime
        );
    }

    #[test]
    fn hot_word_readout_does_not_need_full_dictionary_for_common_words() {
        let snapshot = HotFieldSnapshot::current();
        assert!(snapshot.word_readout("это").is_known());
    }

    #[test]
    fn reference_surface_is_not_terminal_known_word() {
        let snapshot = HotFieldSnapshot::current();
        let readout = snapshot.word_readout("пров");
        assert_eq!(readout.authority, HotWordAuthority::Unknown);
        assert!(!readout.is_known());
    }

    #[test]
    fn exact_surface_and_reconstructed_form_are_distinct_readouts() {
        let snapshot = HotFieldSnapshot::current();
        assert_eq!(
            snapshot.word_readout("набирать").authority,
            HotWordAuthority::L2SurfaceCenter
        );
        assert_eq!(
            snapshot.form_readout("допустим").authority,
            HotWordAuthority::L2SurfaceCenter
        );
        assert_eq!(
            snapshot.form_readout("набираю").authority,
            HotWordAuthority::L2FormCenter
        );
        assert!(!snapshot.word_readout("мнабираю").is_known());
    }

    #[test]
    fn morphology_only_surface_cannot_block_wave_reconstruction() {
        let snapshot = HotFieldSnapshot::current();

        for damaged in ["охрошо", "прдложение"] {
            assert!(snapshot.form_readout(damaged).is_known());
            assert!(!snapshot.input_surface_readout(damaged).is_known());
        }
    }
}
