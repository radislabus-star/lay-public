use super::gate::VerifiedTransitionReceipt;
use super::mutation::{TransitionAudit, TransitionOperator, TransitionProof};
use super::safety::{autocorrect_edit_safety, EditPlanSafetyReport};
use super::types::TextReplacement;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditActionKind {
    Keep,
    Suggest,
    ReplaceLastToken,
    ReplaceRange,
    SplitToken,
    GlueTokens,
    AcceptImeCandidate,
    InsertVoicePhrase,
    SwitchLayout,
    BlockUnsafe,
}

impl EditActionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Suggest => "suggest",
            Self::ReplaceLastToken => "replace_last_token",
            Self::ReplaceRange => "replace_range",
            Self::SplitToken => "split_token",
            Self::GlueTokens => "glue_tokens",
            Self::AcceptImeCandidate => "accept_ime_candidate",
            Self::InsertVoicePhrase => "insert_voice_phrase",
            Self::SwitchLayout => "switch_layout",
            Self::BlockUnsafe => "block_unsafe",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditAction {
    kind: EditActionKind,
    source: String,
    confidence_milli: i16,
    from_text: String,
    to_text: String,
    plan: Option<TextReplacement>,
    safety: Option<EditPlanSafetyReport>,
    transition: TransitionAudit,
    verification: Option<VerifiedTransitionReceipt>,
    selected_source_id: Option<String>,
    selected_error_class: Option<String>,
}

pub(crate) struct PlannedReplacementInput<'a> {
    pub(crate) source: &'a str,
    pub(crate) confidence_milli: i16,
    pub(crate) from_text: &'a str,
    pub(crate) to_text: &'a str,
    pub(crate) plan: TextReplacement,
    pub(crate) selected_source_id: Option<&'a str>,
    pub(crate) selected_error_class: Option<&'a str>,
    pub(crate) transition: TransitionAudit,
}

pub(crate) struct DecisionTransitionEditInput<'a> {
    pub(crate) source: &'a str,
    pub(crate) confidence_milli: i16,
    pub(crate) from_text: &'a str,
    pub(crate) to_text: &'a str,
    pub(crate) plan: TextReplacement,
    pub(crate) selected_source_id: Option<&'a str>,
    pub(crate) selected_error_class: Option<&'a str>,
}

impl EditAction {
    pub fn keep(source: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            kind: EditActionKind::Keep,
            source: source.into(),
            confidence_milli: 0,
            from_text: text.clone(),
            to_text: text,
            plan: None,
            safety: None,
            transition: TransitionAudit::none(),
            verification: None,
            selected_source_id: None,
            selected_error_class: None,
        }
    }

    pub(super) fn planned_replacement(input: PlannedReplacementInput<'_>) -> Self {
        Self::planned_replacement_checked(input, autocorrect_edit_safety)
    }

    pub(super) fn planned_selection_layout_replacement(input: PlannedReplacementInput<'_>) -> Self {
        Self::planned_replacement_checked(input, super::safety::selected_layout_edit_safety)
    }

    pub(super) fn planned_voice_insertion(text: &str, transition: TransitionAudit) -> Self {
        // The edit range is empty at the verified caret. No surrounding text
        // is part of the plan or subject to autocorrection boundary rules.
        let plan = TextReplacement {
            move_left: 0,
            backspaces: 0,
            insert: text.to_string(),
            move_right: 0,
        };
        Self {
            kind: EditActionKind::InsertVoicePhrase,
            source: "ime-voice-insertion".into(),
            confidence_milli: 1_000,
            from_text: String::new(),
            to_text: text.to_string(),
            plan: Some(plan),
            safety: Some(EditPlanSafetyReport {
                deleted_text: String::new(),
                inserted_text: text.to_string(),
                deleted_contains_space: false,
                inserted_contains_space: text.contains(char::is_whitespace),
                insertion_splits_word: false,
                word_count_changed: true,
                boundary_changed: true,
                changes_non_last_word: false,
                would_touch_words: 0,
                allow_apply: true,
                reason: "safe_voice_insertion",
            }),
            transition,
            verification: None,
            selected_source_id: None,
            selected_error_class: None,
        }
    }

    fn planned_replacement_checked(
        input: PlannedReplacementInput<'_>,
        check_safety: fn(&str, &str, &TextReplacement, &TransitionAudit) -> EditPlanSafetyReport,
    ) -> Self {
        let PlannedReplacementInput {
            source,
            confidence_milli,
            from_text,
            to_text,
            plan,
            selected_source_id,
            selected_error_class,
            transition,
        } = input;
        let from_text = from_text.to_string();
        let to_text = to_text.to_string();
        let mut safety = check_safety(&from_text, &to_text, &plan, &transition);
        downgrade_low_confidence_boundary_edit(&mut safety, confidence_milli);
        downgrade_low_confidence_wide_edit(&mut safety, confidence_milli, selected_error_class);
        let kind = classify_planned_replacement(&safety);
        Self {
            kind,
            source: source.to_string(),
            confidence_milli,
            from_text,
            to_text,
            plan: Some(plan),
            safety: Some(safety),
            transition,
            verification: None,
            selected_source_id: selected_source_id.map(str::to_string),
            selected_error_class: selected_error_class.map(str::to_string),
        }
    }

    pub(super) fn attach_verification(&mut self, receipt: VerifiedTransitionReceipt) {
        self.verification = Some(receipt);
    }

    /// Projects only a verified full pair plus the one Space which the client
    /// has not received yet. Semantic safety is retained; physical dry-run is
    /// checked independently before replacing the sealed receipt.
    pub(super) fn project_pending_boundary_space(mut self) -> Option<Self> {
        if !self.allow_apply()
            || self.transition.operator() != Some(TransitionOperator::BoundaryShift)
            || self.transition.proof() != Some(TransitionProof::Boundary)
            || self.transition.changed_tokens() != Some(2)
        {
            return None;
        }
        let (physical_from, space) = super::gate::strip_observed_boundary_space(&self.from_text)?;
        let (physical_to_core, target_space) =
            super::gate::strip_observed_boundary_space(&self.to_text)?;
        if space != target_space
            || physical_from.ends_with(char::is_whitespace)
            || physical_to_core.ends_with(char::is_whitespace)
            || physical_from.split_whitespace().count() != 2
            || !super::safety::surface_preserving_right_to_left_boundary_shift(
                &self.from_text,
                &self.to_text,
            )
        {
            return None;
        }
        let semantic_plan = self.plan.as_ref()?;
        if semantic_plan.move_left != 0
            || semantic_plan.move_right != 0
            || semantic_plan.backspaces as usize != self.from_text.chars().count()
            || semantic_plan.insert != self.to_text
        {
            return None;
        }
        let plan = TextReplacement {
            move_left: 0,
            backspaces: u32::try_from(physical_from.chars().count()).ok()?,
            insert: self.to_text.clone(),
            move_right: 0,
        };
        if !super::diff_plan::replacement_plan_matches(physical_from, &self.to_text, &plan) {
            return None;
        }
        let receipt = self
            .verification
            .as_ref()?
            .project_pending_space(&self, &plan)?;
        self.from_text = physical_from.to_string();
        self.plan = Some(plan);
        let safety = self.safety.as_mut()?;
        safety.deleted_text = self.from_text.clone();
        safety.reason = "verified_pending_space_boundary_projection";
        self.verification = Some(receipt);
        self.allow_apply().then_some(self)
    }

    /// Restore the same sealed semantic plan after its one ordinary Space has
    /// actually committed. This changes physical coordinates, never the winner.
    pub fn with_committed_boundary_space(mut self) -> Option<Self> {
        if !self.allow_apply() {
            return None;
        }
        let from = self.recorded_boundary_source()?.to_string();
        let plan = TextReplacement {
            move_left: 0,
            backspaces: u32::try_from(from.chars().count()).ok()?,
            insert: self.to_text.clone(),
            move_right: 0,
        };
        let receipt = self
            .verification
            .as_ref()?
            .commit_pending_space(&self, &plan)?;
        let safety = autocorrect_edit_safety(&from, &self.to_text, &plan, &self.transition);
        if !safety.allow_apply
            || !super::diff_plan::replacement_plan_matches(&from, &self.to_text, &plan)
        {
            return None;
        }
        self.from_text = from;
        self.plan = Some(plan);
        self.kind = classify_planned_replacement(&safety);
        self.safety = Some(safety);
        self.verification = Some(receipt);
        self.allow_apply().then_some(self)
    }

    /// Rebind only the two physical Space positions of the same sealed pair.
    /// The caller must additionally prove the entire client commit snapshot.
    /// The result retains a pending projection for exact recorded undo.
    pub fn with_observed_boundary_space(mut self, observed_source: &str) -> Option<Self> {
        if !self.allow_apply() {
            return None;
        }
        let (pair, space) = super::gate::strip_observed_boundary_space(observed_source)?;
        let (_, separator, _) = super::gate::split_observed_space_pair(pair)?;
        let (target_pair, _) = super::gate::strip_observed_boundary_space(&self.to_text)?;
        let (left, _, right) = super::gate::split_observed_space_pair(target_pair)?;
        let to = format!("{left}{separator}{right}{space}");
        let plan = TextReplacement {
            move_left: 0,
            backspaces: u32::try_from(observed_source.chars().count()).ok()?,
            insert: to.clone(),
            move_right: 0,
        };
        let receipt = self
            .verification
            .as_ref()?
            .commit_observed_space_presentation(&self, observed_source, &to, &plan)?;
        let safety = autocorrect_edit_safety(observed_source, &to, &plan, &self.transition);
        if !safety.allow_apply {
            return None;
        }
        self.from_text = observed_source.to_string();
        self.to_text = to;
        self.plan = Some(plan);
        self.kind = classify_planned_replacement(&safety);
        self.safety = Some(safety);
        self.verification = Some(receipt);
        self.project_pending_boundary_space()
    }

    pub fn recorded_boundary_source(&self) -> Option<&str> {
        self.allow_apply().then_some(())?;
        self.verification.as_ref()?.pending_source()
    }

    /// One verified Space correction of one token into two. A visible pair
    /// alone (even an exact spelling match) carries no such receipt.
    pub fn is_single_token_space_split(&self) -> bool {
        if self.kind != EditActionKind::SplitToken
            || self.transition.operator() != Some(TransitionOperator::BoundaryMergeSplit)
            || self.transition.proof() != Some(TransitionProof::Boundary)
            || !self.allow_apply()
        {
            return false;
        }
        let Some((left, right)) = self
            .to_text
            .strip_suffix(' ')
            .and_then(|pair| pair.split_once(' '))
        else {
            return false;
        };
        [self.from_text.as_str(), left, right]
            .iter()
            .all(|word| !word.is_empty() && !word.contains(char::is_whitespace))
    }

    pub(super) fn validate_recorded_boundary_inverse(&mut self, forward: &Self) -> bool {
        let split = forward.is_single_token_space_split();
        let same_original = if split {
            self.to_text.strip_suffix(' ') == Some(forward.from_text.as_str())
        } else {
            forward.transition.operator() == Some(TransitionOperator::BoundaryShift)
                && forward.transition.changed_tokens() == Some(2)
                && forward
                    .verification
                    .as_ref()
                    .is_some_and(|receipt| receipt.is_pending_boundary_projection())
                && Some(self.to_text.as_str()) == forward.recorded_boundary_source()
        };
        if !same_original
            || !forward.allow_apply()
            || self.from_text != forward.to_text
            || self.transition.operator() != Some(TransitionOperator::Undo)
            || self.transition.proof() != Some(TransitionProof::UndoRecord)
        {
            return false;
        }
        let Some(plan) = self.plan.as_ref() else {
            return false;
        };
        if plan.move_left != 0
            || plan.move_right != 0
            || plan.backspaces as usize != self.from_text.chars().count()
            || plan.insert != self.to_text
            || !super::diff_plan::replacement_plan_matches(&self.from_text, &self.to_text, plan)
        {
            return false;
        }
        let Some(safety) = self.safety.as_mut() else {
            return false;
        };
        if split
            && (safety.reason != "unsafe_multiword_autocorrect_scope"
                || safety.would_touch_words != 2)
        {
            return false;
        }
        // The inverse is authorized by the sealed forward boundary and the
        // existing recorded-undo owner, never by generic multiword UndoRecord.
        safety.allow_apply = true;
        safety.reason = "verified_recorded_boundary_inverse";
        self.kind = if split {
            EditActionKind::GlueTokens
        } else {
            classify_planned_replacement(safety)
        };
        true
    }

    pub(super) fn mark_ime_accept(&mut self) {
        self.kind = EditActionKind::AcceptImeCandidate;
    }

    pub fn allow_apply(&self) -> bool {
        self.safety_allows_apply()
            && self
                .verification
                .as_ref()
                .is_some_and(|receipt| receipt.matches(self))
    }

    pub const fn kind(&self) -> EditActionKind {
        self.kind
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub const fn confidence_milli(&self) -> i16 {
        self.confidence_milli
    }

    pub fn from_text(&self) -> &str {
        &self.from_text
    }

    pub fn to_text(&self) -> &str {
        &self.to_text
    }

    pub fn plan(&self) -> Option<&TextReplacement> {
        self.plan.as_ref()
    }

    pub fn safety(&self) -> Option<&EditPlanSafetyReport> {
        self.safety.as_ref()
    }

    pub fn transition(&self) -> &TransitionAudit {
        &self.transition
    }

    pub fn selected_source_id(&self) -> Option<&str> {
        self.selected_source_id.as_deref()
    }

    pub fn selected_error_class(&self) -> Option<&str> {
        self.selected_error_class.as_deref()
    }

    pub(crate) fn has_verifier_receipt(&self) -> bool {
        self.verification
            .as_ref()
            .is_some_and(|receipt| receipt.matches(self))
    }

    pub fn safety_reason(&self) -> &'static str {
        self.safety
            .as_ref()
            .map(|safety| safety.reason)
            .unwrap_or("no_safety_report")
    }

    pub fn boundary_changed(&self) -> bool {
        self.safety
            .as_ref()
            .map(|safety| safety.boundary_changed)
            .unwrap_or(false)
    }

    pub fn touched_words(&self) -> usize {
        self.safety
            .as_ref()
            .map(|safety| safety.would_touch_words)
            .unwrap_or(0)
    }

    pub(crate) fn execution_rejection_reason(&self) -> Option<&'static str> {
        if !matches!(
            self.kind,
            EditActionKind::ReplaceLastToken
                | EditActionKind::ReplaceRange
                | EditActionKind::SplitToken
                | EditActionKind::GlueTokens
                | EditActionKind::AcceptImeCandidate
                | EditActionKind::InsertVoicePhrase
                | EditActionKind::SwitchLayout
        ) {
            return Some("non_executable_edit_action");
        }
        if !self.safety_allows_apply() {
            return Some(self.safety_reason());
        }
        if self.plan.is_none() {
            return Some("verified_edit_plan_missing");
        }
        if !self.has_verifier_receipt() {
            return Some("verified_transition_receipt_missing");
        }
        None
    }

    fn safety_allows_apply(&self) -> bool {
        self.safety
            .as_ref()
            .is_some_and(|safety| safety.allow_apply)
            && !matches!(self.kind, EditActionKind::BlockUnsafe)
            && self.plan.is_some()
            && self.transition.is_verified()
    }
}

fn downgrade_low_confidence_boundary_edit(
    safety: &mut EditPlanSafetyReport,
    confidence_milli: i16,
) {
    if !safety.allow_apply || !safety.boundary_changed || !safety.word_count_changed {
        return;
    }
    if confidence_milli >= 500 {
        return;
    }
    safety.allow_apply = false;
    safety.reason = "low_confidence_boundary_edit";
}

fn downgrade_low_confidence_wide_edit(
    safety: &mut EditPlanSafetyReport,
    confidence_milli: i16,
    selected_error_class: Option<&str>,
) {
    if !safety.allow_apply || !(safety.changes_non_last_word || safety.would_touch_words > 1) {
        return;
    }
    if selected_error_class == Some("boundary-shift") || confidence_milli >= 750 {
        return;
    }
    safety.allow_apply = false;
    safety.reason = "low_confidence_wide_edit";
}

fn classify_planned_replacement(safety: &EditPlanSafetyReport) -> EditActionKind {
    if !safety.allow_apply {
        return EditActionKind::BlockUnsafe;
    }
    if safety.word_count_changed && safety.inserted_contains_space {
        return EditActionKind::SplitToken;
    }
    if safety.word_count_changed {
        return EditActionKind::GlueTokens;
    }
    if safety.boundary_changed || safety.changes_non_last_word || safety.would_touch_words > 1 {
        return EditActionKind::ReplaceRange;
    }
    EditActionKind::ReplaceLastToken
}

#[cfg(test)]
mod tests {
    use super::{EditAction, EditActionKind, PlannedReplacementInput};
    use crate::text_edit::{
        plan_committed_tail_full_token_replacement, plan_ime_candidate_accept_edit,
        plan_text_replacement, TransitionAudit, TransitionOperator, TransitionProof,
    };

    #[test]
    fn unsealed_last_token_replacement_has_no_apply_authority() {
        let plan =
            plan_committed_tail_full_token_replacement("провека ", "проверка ").expect("plan");
        let action = EditAction::planned_replacement(PlannedReplacementInput {
            source: "typing-assist",
            confidence_milli: 700,
            from_text: "провека ",
            to_text: "проверка ",
            plan,
            selected_source_id: Some("test"),
            selected_error_class: Some("missing-letter"),
            transition: TransitionAudit::proven(
                TransitionOperator::ReplaceCurrentWord,
                TransitionProof::Typo,
                true,
                false,
                1,
            ),
        });

        assert_eq!(action.kind, EditActionKind::ReplaceLastToken);
        assert!(!action.allow_apply());
        assert!(!action.has_verifier_receipt());
        assert!(!action.boundary_changed());
    }

    #[test]
    fn unsafe_multiword_replacement_action_blocks_apply() {
        let plan = plan_text_replacement("одно два ", "однотри ").expect("plan");
        let action = EditAction::planned_replacement(PlannedReplacementInput {
            source: "typing-assist",
            confidence_milli: 700,
            from_text: "одно два ",
            to_text: "однотри ",
            plan,
            selected_source_id: Some("SemanticWordCell32"),
            selected_error_class: Some("composite-typo"),
            transition: TransitionAudit::proven(
                TransitionOperator::PhraseTokenRepair,
                TransitionProof::Context,
                true,
                true,
                2,
            ),
        });

        assert_eq!(action.kind, EditActionKind::BlockUnsafe);
        assert!(!action.allow_apply());
        assert!(action.boundary_changed());
    }

    #[test]
    fn ime_accept_candidate_is_a_planned_edit_action() {
        let action = plan_ime_candidate_accept_edit(
            "ibus-active-composition-candidate-accept",
            900,
            "пров",
            "проверка ",
        );

        assert_eq!(action.kind, EditActionKind::AcceptImeCandidate);
        assert!(action.allow_apply());
        assert!(action.plan.is_some());
        assert!(action.safety.is_some());
        assert_eq!(
            action.transition.operator(),
            Some(TransitionOperator::Completion)
        );
        assert_eq!(action.transition.proof(), Some(TransitionProof::Completion));
        assert_eq!(action.transition.verified(), Some(true));
        assert_eq!(
            action.selected_source_id.as_deref(),
            Some("ImeCandidateAcceptCell32")
        );
    }

    #[test]
    fn ime_accept_candidate_allows_an_explicit_full_token_replacement() {
        let action = plan_ime_candidate_accept_edit(
            "ibus-active-composition-candidate-accept",
            900,
            "провв",
            "проверка ",
        );

        assert_eq!(action.kind, EditActionKind::AcceptImeCandidate);
        assert!(action.allow_apply());
        assert_eq!(
            action.transition.operator(),
            Some(TransitionOperator::ManualReplace)
        );
        assert_eq!(
            action.transition.proof(),
            Some(TransitionProof::ManualIntent)
        );
        assert_eq!(
            action.plan,
            Some(crate::text_edit::TextReplacement {
                move_left: 0,
                backspaces: 5,
                insert: "проверка ".to_string(),
                move_right: 0,
            })
        );
    }

    #[test]
    fn ime_accept_candidate_allows_surface_preserving_boundary_split() {
        let action = plan_ime_candidate_accept_edit(
            "ibus-active-composition-candidate-accept",
            900,
            "Еленапросит",
            "Елена просит ",
        );

        assert_eq!(action.kind, EditActionKind::AcceptImeCandidate);
        assert!(action.allow_apply());
        assert!(action.boundary_changed());
    }

    #[test]
    fn ime_accept_candidate_cannot_rewrite_left_context() {
        let action = plan_ime_candidate_accept_edit(
            "ibus-active-composition-candidate-accept",
            900,
            "так можно проверить скры",
            "так можно проверять нкрытое сос",
        );

        assert_eq!(action.kind, EditActionKind::BlockUnsafe);
        assert!(!action.allow_apply());
        assert_eq!(action.safety_reason(), "unsafe_multiword_autocorrect_scope");
        assert_eq!(action.transition.operator(), None);
    }

    #[test]
    fn unproven_boundary_split_blocks_before_confidence_downgrade() {
        let plan = plan_text_replacement("принамать ", "перинам ать ").expect("plan");
        let action = EditAction::planned_replacement(PlannedReplacementInput {
            source: "typing-assist",
            confidence_milli: 225,
            from_text: "принамать ",
            to_text: "перинам ать ",
            plan,
            selected_source_id: Some("BoundaryCell32"),
            selected_error_class: Some("glued-words"),
            transition: TransitionAudit::proven(
                TransitionOperator::BoundaryMergeSplit,
                TransitionProof::Boundary,
                true,
                true,
                2,
            ),
        });

        assert_eq!(action.kind, EditActionKind::BlockUnsafe);
        assert!(!action.allow_apply());
        assert_eq!(action.safety_reason(), "weak_boundary_edit_shape");
    }

    #[test]
    fn low_confidence_wide_boundary_edit_blocks_apply() {
        let plan = plan_text_replacement("сделай дома ", "с делай дома ").expect("plan");
        let action = EditAction::planned_replacement(PlannedReplacementInput {
            source: "typing-assist",
            confidence_milli: 650,
            from_text: "сделай дома ",
            to_text: "с делай дома ",
            plan,
            selected_source_id: Some("BoundaryCell32"),
            selected_error_class: Some("glued-words"),
            transition: TransitionAudit::proven(
                TransitionOperator::BoundaryMergeSplit,
                TransitionProof::Boundary,
                true,
                true,
                2,
            ),
        });

        assert_eq!(action.kind, EditActionKind::BlockUnsafe);
        assert!(!action.allow_apply());
        assert_eq!(action.safety_reason(), "low_confidence_wide_edit");
    }
}
