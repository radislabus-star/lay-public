use super::super::super::{
    apply_text_replacement_pipeline, layout_switch_policy, log,
    switch_or_restore_layout_after_text_edit, tail_replace_policy,
};
use super::super::TypingAssistOutcome;
use super::memory::{remember_typing_assist_correction, TypingAssistMemoryContext};
use lay::decoder::CorrectionTrigger;

#[path = "minimal/context.rs"]
mod context;
pub(crate) use context::MinimalTypingReplacementContext;
pub(crate) fn apply_minimal_typing_replacement(
    ctx: MinimalTypingReplacementContext<'_, '_>,
) -> TypingAssistOutcome {
    let MinimalTypingReplacementContext {
        buf,
        events,
        edit,
        original,
        replacement,
        rule_id,
        input_gate,
        cursor_offset,
        timing,
        physical_grab,
        kbd,
        original_layout,
        prefer_full_token_plan,
        text_observation,
    } = ctx;
    let evdev = matches!(kbd, crate::native_input::VirtualDevice::Evdev(_));
    let plan = plan_for_assisted_tail(edit, cursor_offset, prefer_full_token_plan, evdev);
    let Some(plan) = plan else {
        log("⚠ typing-assist skipped before delete: edit plan invariant failed");
        return TypingAssistOutcome::NoCorrection;
    };
    let Some((action_original, action_replacement)) =
        action_text_with_right_context(buf, original, replacement, cursor_offset)
    else {
        log("⚠ typing-assist skipped before delete: cursor tail invariant failed");
        return TypingAssistOutcome::NoCorrection;
    };
    let edit_action = edit.authorize_verified_replacement(
        "typing-assist",
        &action_original,
        &action_replacement,
        plan.clone(),
    );
    lay::action_log::record_candidate_edit_action_before_apply(
        &edit_action,
        lay::action_log::MutationLogRoute::TYPING_ASSIST_MINIMAL,
        input_gate.clone(),
    );
    let backend_action = lay::text_edit::authorize_backend_edit(
        lay::text_edit::TextEditBackend::Daemon,
        edit_action,
    );
    let backend = backend_action.backend;
    let reason = backend_action.reason;
    let Some(authorized_edit) = backend_action.into_authorized() else {
        log(&format!(
            "⚠ typing-assist output blocked by executor contract: reason={} backend={} original={:?} replacement={:?}",
            reason,
            backend.as_str(),
            original,
            replacement
        ));
        return TypingAssistOutcome::NoCorrection;
    };
    log(&format!(
        "  typing-assist plan: left={} bs={} insert={:?} right={}",
        plan.move_left, plan.backspaces, plan.insert, plan.move_right
    ));
    let fast_output = physical_grab.is_active();
    let preflight = match text_observation.automatic_destructive_preflight_behind_cursor(
        buf,
        original,
        cursor_offset,
        fast_output,
    ) {
        Ok(preflight) => preflight,
        Err(error) => {
            log(&format!(
                "⚠ typing-assist blocked by observed-tail preflight: {error}"
            ));
            return TypingAssistOutcome::NoCorrection;
        }
    };
    let insert_outcome = match apply_text_replacement_pipeline(
        kbd,
        authorized_edit,
        original_layout.unwrap_or(true),
        original_layout,
        "typing-assist",
        fast_output,
        preflight,
    ) {
        Ok(outcome) => outcome,
        Err(e) => {
            e.log("typing-assist", "minimal replace failed");
            return TypingAssistOutcome::NoCorrection;
        }
    };
    remember_typing_assist_correction(TypingAssistMemoryContext {
        buf,
        events,
        plan: &plan,
        original,
        replacement,
        rule_id,
        input_gate,
        cursor_offset,
        timing,
    });
    let force_target_layout =
        layout_switch_policy::force_target_layout_for_replacement(original, replacement);
    if force_target_layout {
        switch_or_restore_layout_after_text_edit(
            true,
            insert_outcome.layout_is_ru,
            original_layout,
            "typing-assist",
            insert_outcome.layout_already_set,
        );
    }
    let _ = physical_grab.forward_queued_typing(
        kbd,
        buf,
        insert_outcome.layout_is_ru,
        "typing-assist",
        lay::word_reader::trailing_whitespace_char_count(replacement),
        false,
    );
    log(&format!(
        "✓ done: помощь при наборе {:?} → {:?} за {}ms",
        original,
        replacement,
        timing.started_at.elapsed().as_millis()
    ));
    TypingAssistOutcome::Applied {
        layout_is_ru: insert_outcome.layout_is_ru,
    }
}

fn plan_for_assisted_tail(
    edit: &lay::decoder::DecoderEditPlan,
    cursor_offset: u32,
    prefer_full_token_plan: bool,
    evdev: bool,
) -> Option<lay::text_edit::TextReplacement> {
    let original = &edit.original;
    // Full-tail deletion consumes the separator. When another word has
    // started, keep that separator and the following input outside the
    // edit with the existing verified cursor-relative plan.
    // X11 replay retains its existing full-tail plan and dry-run guard.
    if (!evdev || cursor_offset == 0) && tail_replace_policy::full_tail_replace_required(original) {
        Some(lay::text_edit::TextReplacement {
            move_left: 0,
            backspaces: original.chars().count() as u32,
            insert: edit.replacement.clone(),
            move_right: 0,
        })
    } else if prefer_full_token_plan && matches!(edit.trigger, CorrectionTrigger::AfterSpace) {
        edit.verified_full_token_plan_for_cursor(cursor_offset)
    } else {
        edit.verified_plan_for_cursor(cursor_offset)
    }
}

fn action_text_with_right_context(
    buf: &lay::word_buffer::WordBuffer,
    original: &str,
    replacement: &str,
    cursor_offset: u32,
) -> Option<(String, String)> {
    if cursor_offset == 0 {
        return Some((original.to_string(), replacement.to_string()));
    }
    let visible_tail = buf.visible_tail_text(lay::word_buffer::MAX_REPLACE_WORDS)?;
    let following_tail = lay::text_edit::tail_chars(&visible_tail, cursor_offset as usize);
    if following_tail.chars().count() != cursor_offset as usize {
        return None;
    }
    Some((
        format!("{original}{following_tail}"),
        format!("{replacement}{following_tail}"),
    ))
}

#[cfg(test)]
fn td400_edit_for_word(word: &str) -> lay::decoder::DecoderEditPlan {
    let mut buffer = lay::word_buffer::WordBuffer::new();
    for key in lay::keyboard::text_to_key_events(word, false).unwrap() {
        buffer.push(key);
    }
    buffer.handle_space();
    crate::typing_assist_runtime::find_typing_assist_correction(&buffer, true, 1)
        .expect("selected fixture edit")
        .edit
}

#[cfg(test)]
#[test]
fn td400_full_tail_plan_preserves_separate_input_to_the_right() {
    for (word, corrected) in [(";ty", "жен"), ("'nj", "это")] {
        let edit = td400_edit_for_word(word);
        assert!(tail_replace_policy::full_tail_replace_required(
            &edit.original
        ));
        assert_eq!(edit.original, format!("{word} "));
        assert_eq!(edit.replacement, format!("{corrected} "));
        for right in ["", "z", "zx", "ы"] {
            let count = right.chars().count() as u32;
            let plan = plan_for_assisted_tail(&edit, count, true, true).unwrap();
            assert!(lay::text_edit::replacement_plan_matches(
                &format!("{}{right}", edit.original),
                &format!("{}{right}", edit.replacement),
                &plan
            ));
            // At the caret the punctuation-led replacement keeps its tested
            // shape. Behind text leave the original separator in the field.
            let (movement, deleted, inserted) = if count == 0 {
                (0, edit.original.chars().count(), edit.replacement.as_str())
            } else {
                (count + 1, word.chars().count(), corrected)
            };
            assert_eq!((plan.move_left, plan.move_right), (movement, movement));
            assert_eq!(plan.backspaces, deleted as u32);
            assert_eq!(plan.insert, inserted);
        }
    }
}

#[cfg(test)]
#[test]
fn td400_verified_plan_keeps_receiver_constraints_with_later_input() {
    use lay::correction_core::{CandidateReadoutRoute, CorrectionMode};
    use lay::input_gate::{decide_input_gate, InputGateAction, InputGateRequest, InputGateTrigger};

    fn check(edit: &lay::decoder::DecoderEditPlan, score: i16, expected: bool) {
        let plan = plan_for_assisted_tail(edit, 1, true, true).unwrap();
        let original = format!("{}z", edit.original);
        let replacement = format!("{}z", edit.replacement);
        assert!(lay::text_edit::replacement_plan_matches(
            &original,
            &replacement,
            &plan
        ));
        let action = edit.authorize_verified_replacement(
            "typing-assist",
            &original,
            &replacement,
            plan.clone(),
        );
        assert_eq!(action.confidence_milli(), score);
        assert_eq!(
            action.allow_apply(),
            expected,
            "{} ({score}): {}",
            edit.original,
            action.safety_reason()
        );
        if !expected {
            assert_eq!(action.safety_reason(), "low_confidence_wide_edit");
        }
        let changed = edit.authorize_verified_replacement(
            "typing-assist",
            &original,
            &format!("{}x", edit.replacement),
            plan,
        );
        assert!(!changed.allow_apply());
    }

    for (word, target, recorded, expected) in [
        ("'nj", "это", 971, true),
        ("ghjdthrf", "проверка", 1000, true),
        ("ghbdtn", "привет", 330, false),
        (";ty", "жен", 528, false),
    ] {
        let edit = td400_edit_for_word(word);
        assert_eq!(edit.original, format!("{word} "));
        assert_eq!(edit.replacement, format!("{target} "));
        // Keep the live decision. A clean home and a populated profile
        // can select the same transition with different confidence.
        let score = edit
            .text_edit_input_gate_trace()
            .and_then(|trace| trace.scoreboard.as_ref())
            .and_then(|board| board.selected_bayes_posterior_milli)
            .expect("measured confidence of the selected layout correction");
        check(&edit, score, score >= 750);

        // Independently exercise both sides of the receiver contract for
        // every word, regardless of which profile happens to run the test.
        let mut gate = decide_input_gate(InputGateRequest {
            trigger: InputGateTrigger::Space,
            text_tail: &edit.original,
            lexical_authority_frame: None,
            auto_replace: true,
            typing_assist: true,
            auto_switch_layout: true,
            correction_safety: lay::config::CorrectionSafety::Normal,
            typing_assist_pipeline: &lay::config::default_typing_assist_pipeline(),
            nanda_autocorrect: false,
            nanda_candidate_route: CandidateReadoutRoute::FullWave,
            nanda_wave_options: lay::nanda_wave::WaveOptions::default(),
            correction_mode: CorrectionMode::DeterministicOnly,
        });
        assert!(matches!(&gate.action,
            InputGateAction::ApplyReplacement { replacement, .. } if replacement == &edit.replacement
        ));
        for (score, allow) in [
            (recorded, expected),
            (608, false),
            (749, false),
            (750, true),
        ] {
            gate.trace
                .as_mut()
                .unwrap()
                .scoreboard
                .selected_bayes_posterior_milli = Some(score);
            let fixture = edit.clone().with_text_edit_input_gate_decision(&gate);
            check(&fixture, score, allow);
        }
    }
}

#[cfg(test)]
#[test]
fn td400_x11_keeps_its_existing_punctuation_guard() {
    let edit = td400_edit_for_word("'nj");
    let plan = plan_for_assisted_tail(&edit, 1, true, false).unwrap();
    let action =
        edit.authorize_verified_replacement("typing-assist", "'nj z", "это z", plan.clone());
    assert!(!action.allow_apply());
    assert_eq!(action.safety_reason(), "edit_plan_dry_run_mismatch");
    assert_eq!(
        (plan.move_left, plan.move_right, plan.backspaces),
        (0, 0, 4)
    );
    assert_eq!(plan.insert, "это ");
}
