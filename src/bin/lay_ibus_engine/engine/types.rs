use std::time::Instant;
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
};

use crate::window_interaction::SurroundingTextSnapshot;
use lay::config::LayConfig;
use lay::lexical_authority_frame::{
    LexicalAuthorityConfigIdentityV1, LexicalAuthorityCoordinatesV1, LexicalAuthorityFrameV1,
};
use lay::text_edit::{EditAction, SnapshotIdentity, TransitionOperator, VisibleTailSource};

#[derive(Debug, Clone)]
pub(crate) enum DeferredLayoutAction {
    Background {
        previous_is_ru: bool,
        target_is_ru: bool,
        engine: &'static str,
    },
    CancelBackground,
    Blocking {
        previous_is_ru: bool,
        target_is_ru: bool,
        engine: &'static str,
        activate_gnome: bool,
    },
}

#[derive(Debug, Clone)]
pub(crate) enum DeferredLearningAction {
    RevertedSystemApply {
        original: String,
        rejected: String,
        transition: lay::typing_cpu::ObservedSystemTransition,
        restoration_observed: bool,
    },
}

pub(crate) type InputConfigIdentity = LexicalAuthorityConfigIdentityV1;

/// Exact identity of one printable-input frame shared by display readout and
/// the prepared Space correction. Exact text remains present because a hash is
/// not sufficient authority for a later committed-tail edit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InputFrameIdentity {
    pub(crate) path: String,
    pub(crate) focus_receipt: Option<String>,
    pub(crate) tail_epoch: u64,
    pub(crate) committed_tail: String,
    pub(crate) context_prefix: String,
    pub(crate) observed_token: String,
    pub(crate) active_composition: bool,
    pub(crate) active_layout_is_ru: bool,
    pub(crate) factory_engine_profile: lay::exact_layout_authority::FactoryEngineProfile,
    pub(crate) exact_authority_snapshot:
        Option<lay::exact_layout_authority::ExactAuthoritySnapshot>,
    pub(crate) output_capability_fingerprint: u64,
    pub(crate) frame_fingerprint: u64,
    pub(crate) config: InputConfigIdentity,
    pub(crate) lexical_coordinates: Option<LexicalAuthorityCoordinatesV1>,
    /// Display of a locally observed suffix is distinct from a complete-word
    /// frame. Its original admission token also prevents equal-text ABA reuse.
    pub(crate) display_suffix_token: Option<crate::context_admission::AdmissionToken>,
    /// An UnknownStart token may autocorrect only while its complete local
    /// owner is still exact: either the native terminal suffix or an active
    /// legacy preedit. Keep that edit lease distinct from display authority.
    pub(crate) space_autocorrect_suffix_token: Option<crate::context_admission::AdmissionToken>,
    /// A managed widget can independently prove the complete current word by
    /// returning an exact, unselected, boundary-bounded surrounding snapshot.
    /// Bind that proof to one observation revision so equal-text ABA receipts
    /// cannot reuse prepared Space work.
    pub(crate) space_autocorrect_surrounding_revision: Option<u64>,
    /// A managed CommitText word can also be anchored by an exact caret
    /// boundary observed before its first local character. The witness lives
    /// outside callback admission so a client Reset cannot erase it.
    pub(crate) space_autocorrect_managed_start_identity: Option<u64>,
    pub(crate) space_boundary_pair: Option<SpaceBoundaryPairScope>,
}

/// Exact edit provenance within the existing input lease, distinct from the
/// lexical frame's read-only context and current-token source window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SpaceBoundaryPairScope {
    pub(crate) text: String,
    pub(crate) provenance: SpaceBoundaryPairProvenance,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SpaceBoundaryPairProvenance {
    Observed {
        token: crate::context_admission::AdmissionToken,
        boundary_floor: u32,
    },
    Client {
        revision: u64,
        cursor: u32,
    },
    /// Data proposal only. Dispatch must obtain the actual matching native
    /// document; this tag never substitutes for a Client edit receipt.
    NativePrepared {
        witness_identity: u64,
        cursor: u32,
    },
    OwnedPreedit {
        witness_identity: u64,
        cursor: u32,
        preedit: String,
    },
}

impl InputFrameIdentity {
    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    #[cfg(test)]
    pub(crate) fn new(
        path: String,
        focus_receipt: Option<String>,
        tail_epoch: u64,
        committed_tail: String,
        context_prefix: String,
        observed_token: String,
        active_composition: bool,
        active_layout_is_ru: bool,
        config: &LayConfig,
    ) -> Self {
        let factory_engine_profile = if active_layout_is_ru {
            lay::exact_layout_authority::FactoryEngineProfile::Ru
        } else {
            lay::exact_layout_authority::FactoryEngineProfile::UsQwerty
        };
        Self::new_authoritative(
            path,
            focus_receipt,
            tail_epoch,
            committed_tail,
            context_prefix,
            observed_token,
            active_composition,
            active_layout_is_ru,
            factory_engine_profile,
            0,
            config,
        )
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "existing explicit boundary contract"
    )]
    pub(crate) fn new_authoritative(
        path: String,
        focus_receipt: Option<String>,
        tail_epoch: u64,
        committed_tail: String,
        context_prefix: String,
        observed_token: String,
        active_composition: bool,
        active_layout_is_ru: bool,
        factory_engine_profile: lay::exact_layout_authority::FactoryEngineProfile,
        output_capability_fingerprint: u64,
        config: &LayConfig,
    ) -> Self {
        let config = InputConfigIdentity::from_config(config);
        let active_decoder_layout =
            lay::exact_layout_authority::ActiveDecoderLayout::from_layout_is_ru(
                active_layout_is_ru,
            );
        let exact_authority_snapshot =
            lay::exact_layout_authority::exact_authority_snapshot_if_warm(
                factory_engine_profile,
                active_decoder_layout,
            );
        let frame_fingerprint = frame_fingerprint(FrameFingerprintInput {
            path: &path,
            focus_receipt: focus_receipt.as_deref(),
            tail_epoch,
            committed_tail: &committed_tail,
            context_prefix: &context_prefix,
            observed_token: &observed_token,
            active_composition,
            active_layout_is_ru,
            factory_engine_profile,
            exact_authority_snapshot,
            output_capability_fingerprint,
            config: &config,
        });
        Self {
            path,
            focus_receipt,
            tail_epoch,
            committed_tail,
            context_prefix,
            observed_token,
            active_composition,
            active_layout_is_ru,
            factory_engine_profile,
            exact_authority_snapshot,
            output_capability_fingerprint,
            frame_fingerprint,
            config,
            lexical_coordinates: None,
            display_suffix_token: None,
            space_autocorrect_suffix_token: None,
            space_autocorrect_surrounding_revision: None,
            space_autocorrect_managed_start_identity: None,
            space_boundary_pair: None,
        }
    }

    pub(crate) fn with_lexical_coordinates(
        mut self,
        coordinates: Option<LexicalAuthorityCoordinatesV1>,
    ) -> Self {
        self.lexical_coordinates = coordinates;
        self
    }

    pub(crate) fn config_matches(&self, config: &LayConfig) -> bool {
        self.config.matches_config(config)
    }

    pub(crate) fn lexical_authority_frame(&self) -> LexicalAuthorityFrameV1 {
        LexicalAuthorityFrameV1::from_exact_parts(
            self.path.clone(),
            self.focus_receipt.clone(),
            self.tail_epoch,
            self.committed_tail.clone(),
            self.context_prefix.clone(),
            self.observed_token.clone(),
            self.active_composition,
            self.active_layout_is_ru,
            self.factory_engine_profile,
            self.exact_authority_snapshot,
            self.output_capability_fingerprint,
            self.frame_fingerprint,
            self.config.clone(),
        )
        .with_coordinates(self.lexical_coordinates.clone())
    }

    pub(crate) fn boundary_text(&self) -> Option<String> {
        let trimmed = self.committed_tail.trim_end_matches(char::is_whitespace);
        if trimmed != format!("{}{}", self.context_prefix, self.observed_token)
            || self.observed_token.is_empty()
        {
            return None;
        }
        Some(format!("{trimmed} "))
    }

    pub(crate) fn exact_layout_frame(&self) -> lay::exact_layout_authority::ExactLayoutFrame {
        lay::exact_layout_authority::ExactLayoutFrame {
            frame_revision: self.tail_epoch,
            frame_fingerprint: self.frame_fingerprint,
            observed_token: self.observed_token.clone(),
            active_composition: self.active_composition,
            factory_engine_profile: self.factory_engine_profile,
            active_decoder_layout:
                lay::exact_layout_authority::ActiveDecoderLayout::from_layout_is_ru(
                    self.active_layout_is_ru,
                ),
            authority_snapshot: self.exact_authority_snapshot,
        }
    }

    pub(crate) fn certificate_matches(
        &self,
        certificate: &lay::exact_layout_authority::ExactLayoutContourCertificate,
    ) -> bool {
        certificate.matches_frame(self.tail_epoch, self.frame_fingerprint)
    }
}

struct FrameFingerprintInput<'a> {
    path: &'a str,
    focus_receipt: Option<&'a str>,
    tail_epoch: u64,
    committed_tail: &'a str,
    context_prefix: &'a str,
    observed_token: &'a str,
    active_composition: bool,
    active_layout_is_ru: bool,
    factory_engine_profile: lay::exact_layout_authority::FactoryEngineProfile,
    exact_authority_snapshot: Option<lay::exact_layout_authority::ExactAuthoritySnapshot>,
    output_capability_fingerprint: u64,
    config: &'a InputConfigIdentity,
}

fn frame_fingerprint(input: FrameFingerprintInput<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    input.path.hash(&mut hasher);
    input.focus_receipt.hash(&mut hasher);
    input.tail_epoch.hash(&mut hasher);
    input.committed_tail.hash(&mut hasher);
    input.context_prefix.hash(&mut hasher);
    input.observed_token.hash(&mut hasher);
    input.active_composition.hash(&mut hasher);
    input.active_layout_is_ru.hash(&mut hasher);
    input.factory_engine_profile.hash(&mut hasher);
    input
        .exact_authority_snapshot
        .map(lay::exact_layout_authority::ExactAuthoritySnapshot::fingerprint)
        .hash(&mut hasher);
    input.output_capability_fingerprint.hash(&mut hasher);
    input.config.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod input_frame_identity_tests {
    use lay::config::LayConfig;

    use super::InputFrameIdentity;

    fn identity(config: &LayConfig) -> InputFrameIdentity {
        InputFrameIdentity::new(
            "/engine/a".to_string(),
            Some("focus-a".to_string()),
            17,
            "контекст слово".to_string(),
            "контекст ".to_string(),
            "слово".to_string(),
            true,
            true,
            config,
        )
    }

    #[test]
    fn correction_affecting_config_is_part_of_frame_identity() {
        let baseline_config = LayConfig::default();
        let baseline = identity(&baseline_config);

        let mut changed_config = baseline_config.clone();
        changed_config.auto_replace = !changed_config.auto_replace;
        assert_ne!(baseline, identity(&changed_config));

        let mut changed_config = baseline_config.clone();
        changed_config.nanda_l2_weight_percent =
            changed_config.nanda_l2_weight_percent.saturating_add(1);
        assert_ne!(baseline, identity(&changed_config));

        let mut changed_config = baseline_config;
        changed_config.ime_bracket_candidates = !changed_config.ime_bracket_candidates;
        assert_ne!(baseline, identity(&changed_config));
    }

    #[test]
    fn exact_text_and_focus_dimensions_are_not_hash_only() {
        let expected = identity(&LayConfig::default());

        let mut changed = expected.clone();
        changed.committed_tail.push('x');
        assert_ne!(expected, changed);

        let mut changed = expected.clone();
        changed.context_prefix.push('x');
        assert_ne!(expected, changed);

        let mut changed = expected.clone();
        changed.focus_receipt = Some("focus-b".to_string());
        assert_ne!(expected, changed);
    }

    #[test]
    fn lexical_authority_frame_conversion_is_lossless() {
        let expected = identity(&LayConfig::default());
        let actual = expected.lexical_authority_frame();

        assert_eq!(actual.path(), expected.path);
        assert_eq!(actual.focus_receipt(), expected.focus_receipt.as_deref());
        assert_eq!(actual.tail_epoch(), expected.tail_epoch);
        assert_eq!(actual.committed_tail(), expected.committed_tail);
        assert_eq!(actual.context_prefix(), expected.context_prefix);
        assert_eq!(actual.observed_token(), expected.observed_token);
        assert_eq!(actual.active_composition(), expected.active_composition);
        assert_eq!(actual.active_layout_is_ru(), expected.active_layout_is_ru);
        assert_eq!(
            actual.factory_engine_profile(),
            expected.factory_engine_profile
        );
        assert_eq!(
            actual.exact_authority_snapshot(),
            expected.exact_authority_snapshot
        );
        assert_eq!(
            actual.output_capability_fingerprint(),
            expected.output_capability_fingerprint
        );
        assert_eq!(actual.frame_fingerprint(), expected.frame_fingerprint);
        assert_eq!(actual.config(), &expected.config);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WordInputMode {
    ManagedCommit,
    TerminalPassthrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ManualToggleAuthority {
    ImeActiveComposition,
    ImeCommittedTail,
    DaemonWordBuffer,
}

#[derive(Debug, Clone)]
pub(crate) struct RecentCommittedTailReplace {
    pub(crate) backspaces: u32,
    pub(crate) text: String,
    pub(crate) at: Instant,
}

#[derive(Debug, Clone)]
pub(crate) enum PendingSpaceBoundarySelection {
    Selected(Box<lay::text_edit::EditAction>),
    Computing {
        identity: Box<InputFrameIdentity>,
        worker_generation: u64,
    },
}

#[derive(Debug, Clone)]
pub(crate) struct PendingSpaceBoundaryCommit {
    pub(crate) xim: Option<Box<crate::window_interaction::XimPair>>,
    pub(crate) frame: InputFrameIdentity,
    pub(crate) material_generation: u64,
    pub(crate) before_commit: SurroundingTextSnapshot,
    pub(crate) after_commit: SurroundingTextSnapshot,
    pub(crate) selection: PendingSpaceBoundarySelection,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingVisiblePostcondition {
    pub(crate) kde_correction_return: Option<Box<crate::protocol::PendingImeAutoUndo>>,
    pub(crate) gnome_spelling_return: Option<Box<crate::protocol::PendingImeAutoUndo>>,
    pub(crate) expected_suffix: String,
    /// Full client snapshot expected by a staged surrounding-text replacement.
    /// Legacy routes without an exact pre-dispatch snapshot keep suffix matching.
    pub(crate) expected_external_snapshot: Option<SurroundingTextSnapshot>,
    /// Native results retain their authenticated field and admission.
    pub(crate) native_document: Option<crate::window_interaction::NativeDocumentBinding>,
    /// Immutable identity of the field state that dispatched this transition.
    /// A later observation can confirm this receipt, but cannot teach L4 if it
    /// belongs to a different focus, epoch, or visible tail.
    pub(crate) snapshot: SnapshotIdentity,
    pub(crate) dispatched_epoch: u64,
    pub(crate) dispatched_at: Instant,
    /// One read-only retry after a client reports the intermediate delete
    /// state instead of the final CommitText state.
    pub(crate) final_refresh_retry_sent: bool,
    pub(crate) feedback: Option<PendingSystemOutcomeFeedback>,
    /// IME layout ownership follows the externally confirmed committed text.
    /// Keeping it on the receipt prevents an engine switch from destroying the
    /// observation path before the client publishes the new surrounding tail.
    pub(crate) layout_sync_text: Option<String>,
    /// One selected boundary action waits for the ordinary Space's actual
    /// committed client snapshot. It shares this receipt's epoch and deadline.
    pub(crate) space_boundary_commit: Option<PendingSpaceBoundaryCommit>,
}

/// Payload retained until IBus exposes the post-dispatch visible state.
/// Dispatch alone is censored evidence, never positive learning evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PendingSystemOutcomeFeedback {
    pub(crate) original: String,
    pub(crate) replacement: String,
    pub(crate) source: VisibleTailSource,
    pub(crate) kind: SystemOutcomeKind,
}

impl PendingSystemOutcomeFeedback {
    pub(crate) fn from_winner(source: VisibleTailSource, action: &EditAction) -> Self {
        let kind = if action.transition().operator() == Some(TransitionOperator::LayoutProjection) {
            SystemOutcomeKind::LayoutProjection
        } else {
            SystemOutcomeKind::Correction
        };
        Self {
            original: action.from_text().to_string(),
            replacement: action.to_text().to_string(),
            source,
            kind,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SystemOutcomeKind {
    LayoutProjection,
    Correction,
}

/// A Tab completion is provisional until the user starts the next word.
/// Deleting the accepted tail first means the candidate was not actually useful.
#[derive(Debug, Clone)]
pub(crate) struct PendingImeCompletionLearning {
    pub(crate) context_tail: String,
    pub(crate) typed_prefix: String,
    pub(crate) accepted_word: String,
    pub(crate) editing: bool,
    /// An observed automatic edit or emitted native correction origin can
    /// reuse the same local edit trajectory, with distinct evidence below.
    /// It is never a provisional Tab acceptance or positive completion vote.
    pub(crate) autocorrection: Option<PendingAutocorrectionRestoration>,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingAutocorrectionRestoration {
    pub(crate) original: String,
    pub(crate) proposal: String,
    pub(crate) restored_tail: String,
    pub(crate) owner_lease_identity: u64,
    pub(crate) started_at: Instant,
    pub(crate) requested: bool,
    /// Native key intent is distinct from an observed client restoration.
    pub(crate) native_edit: Option<NativeRestorationKeys>,
    /// Independent client evidence, never authority over the word after Reset.
    pub(crate) observed_edit: Option<Box<crate::kde::observed_restoration::ObservedRestoration>>,
}

#[derive(Debug, Clone)]
pub(crate) struct NativeRestorationKeys {
    pub(crate) expected_tail: String,
    pub(crate) word_start: usize,
    pub(crate) layout_is_ru: bool,
    pub(crate) backspace_observed: bool,
    pub(crate) letter_observed: bool,
}
