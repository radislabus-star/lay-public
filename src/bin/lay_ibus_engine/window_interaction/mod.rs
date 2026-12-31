mod authority;
mod desktop;
mod execution;
mod manual_selection;
mod native_cursor_edit;
#[path = "../kde/native_document.rs"]
mod native_document;
mod observation;
mod terminal_extent;
#[path = "../voice_input.rs"]
pub(crate) mod voice_input;
pub(crate) use terminal_extent::FirstSpan;
#[cfg(test)]
mod tests;

pub(crate) use authority::TextTargetEditRoute;
#[cfg(test)]
pub(crate) use authority::{
    TextTargetCapabilityFacts, TextTargetDecision, TextTargetDecisionReason,
};
pub(crate) use desktop::terminal_editor::TerminalReader;
pub(crate) use execution::{ExecutionReceipt, LocalEffectProgress, LocalExecutionFailure};
pub(crate) use native_document::gnome_correction_return::GnomeSpelling;
pub(crate) use native_document::{
    NativeDocumentBinding, NativeFieldIdentity, XimPair, XimSpellingReturn,
};
pub(crate) use observation::{
    ClientContextState, ManagedCommitSnapshotFloor, ManagedWordStartWitness,
    NativeReplayProgressReceipt, PendingContextResetRereceipt, SurroundingTextSnapshot,
    WindowFactEvent, WindowInteraction, WindowLifecycleEvent,
};
#[cfg(test)]
pub(crate) use observation::{ContextRevocationReceipt, LifecycleReceipt, ObservationReceipt};

pub(crate) const IBUS_CAP_SURROUNDING_TEXT: u32 = 1 << 5;
pub(crate) const IBUS_CAP_PREEDIT_TEXT: u32 = 1;
pub(crate) const IBUS_CAP_LAY_EXACT_SURROUNDING_REFRESH: u32 = 1 << 30;
pub(crate) const IBUS_INPUT_PURPOSE_PASSWORD: u32 = 8;
pub(crate) const IBUS_INPUT_PURPOSE_PIN: u32 = 9;
pub(crate) const IBUS_INPUT_PURPOSE_TERMINAL: u32 = 10;
pub(crate) const IBUS_INPUT_HINT_PRIVATE: u32 = 1 << 11;
pub(crate) const IBUS_INPUT_HINT_HIDDEN_TEXT: u32 = 1 << 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WindowRejectReason {
    SensitiveContent,
    SelectionPresent,
    MissingProvenDeleteCapability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextTargetAuthority {
    DelegateExactImeTail,
    LocalTerminalErase,
    LocalSurroundingDeleteCommit,
    LocalNativeRangeCommit,
    DelegateDaemonBuffer,
    ActiveCompositionOwned,
    AtomicOwned,
    Reject(WindowRejectReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutcomeProof {
    ObservedSourceBoundary,
    ExistingPostconditionConfirmed,
    ExistingPostconditionPending,
    ExistingPostconditionMismatch,
    ExistingPostconditionCensored,
    Rejected,
}
