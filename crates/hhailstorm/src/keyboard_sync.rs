//! Host-side Keyboard synchronization state machine: connection tracking, derived Sync State,
//! 5-state status-pill precedence, mutually exclusive Apply / Factory Reset locking,
//! Live Preview revert baselines, and failure-banner precedence.

use hhailstorm_core::domain::{Lighting, MacroLibrary, Profile, SyncState};
use hhailstorm_hid::transport::HardwareConnection;
use hhailstorm_hid::worker::{HardwareCommand, HardwareEvent, PreviewMode};
use iced::Color;
use uuid::Uuid;

use crate::i18n::Strings;
use crate::theme::{STATUS_ERROR, STATUS_SYNCED, STATUS_WARN};

/// Top-left status pill state enforcing strict 5-state precedence (ADR-0005).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusPillKind {
    Disconnected,
    PermissionDenied,
    Unknown,
    OutOfSync,
    Synced,
}

impl StatusPillKind {
    pub(crate) const fn color_and_label(self, s: Strings) -> (Color, &'static str) {
        match self {
            Self::Disconnected => (STATUS_ERROR, s.status_disconnected),
            Self::PermissionDenied => (STATUS_ERROR, s.status_permission_denied),
            Self::Unknown => (STATUS_WARN, s.status_unknown),
            Self::OutOfSync => (STATUS_WARN, s.status_out_of_sync),
            Self::Synced => (STATUS_SYNCED, s.status_synced),
        }
    }
}

/// Maps orthogonal `HardwareConnection` and domain `SyncState` to one status pill state.
///
/// Strict precedence:
/// `Disconnected` > `PermissionDenied` > `Unknown` > `OutOfSync` > `Synced`.
pub const fn status_pill(connection: &HardwareConnection, sync_state: SyncState) -> StatusPillKind {
    match connection {
        HardwareConnection::Disconnected => StatusPillKind::Disconnected,
        HardwareConnection::PermissionDenied(_) => StatusPillKind::PermissionDenied,
        HardwareConnection::Connected(_) => match sync_state {
            SyncState::Disconnected => StatusPillKind::Disconnected,
            SyncState::Unknown => StatusPillKind::Unknown,
            SyncState::OutOfSync => StatusPillKind::OutOfSync,
            SyncState::Synced => StatusPillKind::Synced,
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplyStrategy {
    Direct,
    Retry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailedHardwareOp {
    ApplyProfile,
    FactoryReset,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedHardwareBanner {
    pub op: FailedHardwareOp,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscardRevert {
    pub command: HardwareCommand,
    pub awaiting_ack: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HardwareEventOutcome {
    pub clear_udev_copied: bool,
    pub reset_transient_ui: bool,
    pub dismiss_direct_hardware_modals: bool,
    pub record_applied_profile: Option<Uuid>,
    pub complete_pending_close: bool,
}

#[derive(Debug, Clone)]
struct AppliedSnapshot {
    profile: Profile,
    macros: MacroLibrary,
}

#[derive(Debug, Clone, Default)]
enum OnboardKnowledge {
    #[default]
    Unknown,
    FactoryReset,
    Applied(AppliedSnapshot),
}

#[derive(Debug, Clone, Default)]
enum ActiveHardwareOp {
    #[default]
    Idle,
    Applying(Option<AppliedSnapshot>),
    FactoryResetting,
}

/// Pure, in-process host-side state machine for Keyboard synchronization.
#[derive(Debug, Clone)]
pub struct KeyboardSync {
    connection: HardwareConnection,
    onboard: OnboardKnowledge,
    active_op: ActiveHardwareOp,
    hardware_lighting: Option<Lighting>,
    preview_revert_lighting: Option<Lighting>,
    hardware_error: Option<FailedHardwareBanner>,
}

impl Default for KeyboardSync {
    fn default() -> Self {
        Self {
            connection: HardwareConnection::Disconnected,
            onboard: OnboardKnowledge::Unknown,
            active_op: ActiveHardwareOp::Idle,
            hardware_lighting: None,
            preview_revert_lighting: None,
            hardware_error: None,
        }
    }
}

impl KeyboardSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn connection(&self) -> &HardwareConnection {
        &self.connection
    }

    pub fn is_busy(&self) -> bool {
        !matches!(self.active_op, ActiveHardwareOp::Idle)
    }

    pub fn is_applying(&self) -> bool {
        matches!(self.active_op, ActiveHardwareOp::Applying(_))
    }

    pub fn is_factory_resetting(&self) -> bool {
        matches!(self.active_op, ActiveHardwareOp::FactoryResetting)
    }

    pub fn can_start(&self, strategy: ApplyStrategy) -> bool {
        if self.is_busy() {
            return false;
        }
        match strategy {
            ApplyStrategy::Direct => matches!(self.connection, HardwareConnection::Connected(_)),
            // Idle retry is allowed even while Disconnected so HardwareWorker can reprobe.
            ApplyStrategy::Retry => true,
        }
    }

    pub fn hardware_error(&self) -> Option<&FailedHardwareBanner> {
        self.hardware_error.as_ref()
    }

    pub fn retry_target(&self) -> FailedHardwareOp {
        match self.hardware_error.as_ref().map(|e| e.op) {
            Some(FailedHardwareOp::FactoryReset) => FailedHardwareOp::FactoryReset,
            _ => FailedHardwareOp::ApplyProfile,
        }
    }

    pub fn sync_state(&self, active_profile: &Profile, macros: &MacroLibrary) -> SyncState {
        if !matches!(self.connection, HardwareConnection::Connected(_)) {
            return SyncState::Disconnected;
        }
        match &self.onboard {
            OnboardKnowledge::Unknown => SyncState::Unknown,
            OnboardKnowledge::FactoryReset => SyncState::OutOfSync,
            OnboardKnowledge::Applied(applied) => {
                if self.matches_applied(applied, active_profile, macros) {
                    SyncState::Synced
                } else {
                    SyncState::OutOfSync
                }
            }
        }
    }

    fn matches_applied(
        &self,
        applied: &AppliedSnapshot,
        profile: &Profile,
        macros: &MacroLibrary,
    ) -> bool {
        if !matches!(self.connection, HardwareConnection::Connected(_)) {
            return false;
        }
        if profile.id != applied.profile.id
            || profile.lighting != applied.profile.lighting
            || profile.layers != applied.profile.layers
        {
            return false;
        }
        if let Some(hw_lighting) = &self.hardware_lighting
            && hw_lighting != &applied.profile.lighting
        {
            return false;
        }
        profile
            .layers
            .macro_slot_assignments()
            .iter()
            .all(|(_, _, id)| applied.macros.get(*id) == macros.get(*id))
    }

    pub fn status_pill(&self, active_profile: &Profile, macros: &MacroLibrary) -> StatusPillKind {
        status_pill(&self.connection, self.sync_state(active_profile, macros))
    }

    pub fn synced_profile_id(
        &self,
        active_profile: &Profile,
        stored_profiles: &[Profile],
        macros: &MacroLibrary,
    ) -> Option<Uuid> {
        if !matches!(self.connection, HardwareConnection::Connected(_)) {
            return None;
        }
        let OnboardKnowledge::Applied(applied) = &self.onboard else {
            return None;
        };
        if self.matches_applied(applied, active_profile, macros) {
            return Some(active_profile.id);
        }
        stored_profiles
            .iter()
            .find(|p| p.id != active_profile.id && self.matches_applied(applied, p, macros))
            .map(|p| p.id)
    }

    fn can_live_preview(&self, live_preview_enabled: bool) -> bool {
        live_preview_enabled
            && matches!(self.connection, HardwareConnection::Connected(_))
            && !self.is_busy()
    }

    pub fn preview_lighting(
        &mut self,
        working_lighting: &Lighting,
        saved_lighting: &Lighting,
        mode: PreviewMode,
        live_preview_enabled: bool,
    ) -> Option<HardwareCommand> {
        if !self.can_live_preview(live_preview_enabled) {
            return None;
        }
        if self.preview_revert_lighting.is_none() {
            self.preview_revert_lighting = Some(
                self.hardware_lighting
                    .clone()
                    .unwrap_or_else(|| saved_lighting.clone()),
            );
        }
        self.hardware_lighting = Some(working_lighting.clone());
        Some(HardwareCommand::PreviewLighting {
            lighting: working_lighting.clone(),
            mode,
        })
    }

    pub fn revert_preview_on_discard(
        &mut self,
        saved_lighting: &Lighting,
        lighting_changed: bool,
        live_preview_enabled: bool,
    ) -> DiscardRevert {
        let target = self
            .preview_revert_lighting
            .take()
            .unwrap_or_else(|| saved_lighting.clone());
        if lighting_changed && self.can_live_preview(live_preview_enabled) {
            self.hardware_lighting = Some(target.clone());
            DiscardRevert {
                command: HardwareCommand::PreviewLighting {
                    lighting: target,
                    mode: PreviewMode::Immediate,
                },
                awaiting_ack: true,
            }
        } else {
            DiscardRevert {
                command: HardwareCommand::CancelPreview,
                awaiting_ack: false,
            }
        }
    }

    pub fn clear_preview_baseline(&mut self) {
        self.preview_revert_lighting = None;
    }

    pub fn begin_apply(
        &mut self,
        strategy: ApplyStrategy,
        profile: Profile,
        macros: MacroLibrary,
    ) -> Option<HardwareCommand> {
        if !self.can_start(strategy) {
            return None;
        }
        self.hardware_error = None;
        self.active_op = ActiveHardwareOp::Applying(Some(AppliedSnapshot {
            profile: profile.clone(),
            macros: macros.clone(),
        }));
        Some(match strategy {
            ApplyStrategy::Direct => HardwareCommand::ApplyProfile { profile, macros },
            ApplyStrategy::Retry => HardwareCommand::RetryApplyProfile { profile, macros },
        })
    }

    pub fn begin_factory_reset(&mut self, strategy: ApplyStrategy) -> Option<HardwareCommand> {
        if !self.can_start(strategy) {
            return None;
        }
        self.hardware_error = None;
        self.active_op = ActiveHardwareOp::FactoryResetting;
        Some(match strategy {
            ApplyStrategy::Direct => HardwareCommand::FactoryReset,
            ApplyStrategy::Retry => HardwareCommand::RetryFactoryReset,
        })
    }

    pub fn dismiss_error(&mut self) {
        self.hardware_error = None;
    }

    fn handle_op_failure(
        &mut self,
        op: FailedHardwareOp,
        message: String,
        connection: HardwareConnection,
    ) -> HardwareEventOutcome {
        let is_denied = matches!(connection, HardwareConnection::PermissionDenied(_));
        self.active_op = ActiveHardwareOp::Idle;
        self.onboard = OnboardKnowledge::Unknown;
        self.hardware_lighting = None;
        self.preview_revert_lighting = None;
        // When EACCES is active, the dedicated udev banner takes precedence over a
        // duplicate failure banner in the shared inline slot.
        self.hardware_error = if is_denied {
            None
        } else {
            Some(FailedHardwareBanner { op, message })
        };
        self.connection = connection;
        HardwareEventOutcome {
            clear_udev_copied: !is_denied,
            ..Default::default()
        }
    }

    pub fn on_hardware_event(
        &mut self,
        event: HardwareEvent,
        fallback_profile: &Profile,
        fallback_macros: &MacroLibrary,
    ) -> HardwareEventOutcome {
        match event {
            HardwareEvent::ConnectionChanged(conn) => {
                let clear_udev_copied = !matches!(conn, HardwareConnection::PermissionDenied(_));
                match &conn {
                    HardwareConnection::Connected(_) => {
                        self.onboard = OnboardKnowledge::Unknown;
                        self.hardware_lighting = None;
                        self.preview_revert_lighting = None;
                        // Preserve `self.active_op` across mid-retry reprobe events.
                        self.connection = conn;
                        HardwareEventOutcome {
                            clear_udev_copied,
                            ..Default::default()
                        }
                    }
                    HardwareConnection::Disconnected | HardwareConnection::PermissionDenied(_) => {
                        self.onboard = OnboardKnowledge::Unknown;
                        self.active_op = ActiveHardwareOp::Idle;
                        self.hardware_lighting = None;
                        self.preview_revert_lighting = None;
                        if matches!(conn, HardwareConnection::PermissionDenied(_)) {
                            self.hardware_error = None;
                        }
                        self.connection = conn;
                        HardwareEventOutcome {
                            clear_udev_copied,
                            dismiss_direct_hardware_modals: true,
                            complete_pending_close: true,
                            ..Default::default()
                        }
                    }
                }
            }
            HardwareEvent::LivePreviewSent => HardwareEventOutcome {
                complete_pending_close: true,
                ..Default::default()
            },
            HardwareEvent::ApplyStarted => {
                if !matches!(self.active_op, ActiveHardwareOp::Applying(_)) {
                    self.active_op = ActiveHardwareOp::Applying(None);
                }
                HardwareEventOutcome {
                    reset_transient_ui: true,
                    ..Default::default()
                }
            }
            HardwareEvent::ApplySucceeded => {
                let snapshot = match std::mem::take(&mut self.active_op) {
                    ActiveHardwareOp::Applying(Some(s)) => s,
                    _ => AppliedSnapshot {
                        profile: fallback_profile.clone(),
                        macros: fallback_macros.clone(),
                    },
                };
                let applied_id = snapshot.profile.id;
                self.hardware_lighting = Some(snapshot.profile.lighting.clone());
                self.preview_revert_lighting = None;
                self.onboard = OnboardKnowledge::Applied(snapshot);
                self.hardware_error = None;
                HardwareEventOutcome {
                    record_applied_profile: Some(applied_id),
                    ..Default::default()
                }
            }
            HardwareEvent::ApplyFailed {
                message,
                connection,
            } => self.handle_op_failure(FailedHardwareOp::ApplyProfile, message, connection),
            HardwareEvent::FactoryResetStarted => {
                self.active_op = ActiveHardwareOp::FactoryResetting;
                HardwareEventOutcome {
                    reset_transient_ui: true,
                    ..Default::default()
                }
            }
            HardwareEvent::FactoryResetSucceeded => {
                self.active_op = ActiveHardwareOp::Idle;
                self.onboard = OnboardKnowledge::FactoryReset;
                self.hardware_lighting = None;
                self.preview_revert_lighting = None;
                self.hardware_error = None;
                HardwareEventOutcome::default()
            }
            HardwareEvent::FactoryResetFailed {
                message,
                connection,
            } => self.handle_op_failure(FailedHardwareOp::FactoryReset, message, connection),
        }
    }
}
