//! Main Elm application state, 3-column dark studio shell, and Screens 1–4 (`Iluminação`, `RGB per-key`, `Remapeamento`, `Macros`).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use hhailstorm_core::bundle::{BundleImportError, ValidationIssue, profile_export_filename};
use hhailstorm_core::domain::{
    ColorMode, Draft, DraftHistory, DraftSnapshot, KeyBinding, Layer, Lighting, LightingEffect,
    Locale, MAX_BRIGHTNESS, MAX_MACRO_EVENTS, MAX_MACRO_SLOTS, MAX_SPEED, Macro, MacroLibrary,
    Profile, RgbColor, SyncState,
};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PhysicalKey};
use hhailstorm_core::storage::{ProfileStore, StorageWarning, utc_iso8601_now};
use hhailstorm_hid::transport::{HardwareConnection, udev_setup_command};
use hhailstorm_hid::worker::{HardwareEvent, HardwareHandle, PreviewMode};
use iced::clipboard;
use iced::event::{self, Status as EventStatus};
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::widget::{
    Canvas, Id, button, column, container, image, opaque, row, scrollable, shader as shader_widget,
    slider, space, stack, text, toggler,
};
use iced::window;
use iced::{Alignment, Color, Element, Event, Fill, Length, Padding, Subscription, Task, Theme};
use uuid::Uuid;

use crate::assets::{APP_VERSION, STAGE_PHOTO_PNG};
use crate::bundle_dialog;
use crate::color_picker::{self, ColorPickerEvent, ColorPickerLabels, ColorPickerState};
use crate::i18n::Strings;
use crate::key_bindings::{
    self, KeyBindingsEvent, KeyBindingsState, binding_summary, build_stage_overlays,
    iced_key_to_hid_usage,
};
use crate::macros::{
    self, MacrosEffect, MacrosEvent, MacrosState, build_macro_stage_overlays,
    format_triggers_summary, next_duplicate_name,
};
use crate::per_key::{self, PerKeyState, PerKeyTool, QuickZone};
use crate::profiles::{
    self, ProfileEffect, ProfileEvent, ProfilesUiState, next_default_profile_name,
    next_duplicate_profile_name,
};
use crate::settings::{self, GraphicsBackend, SettingsViewData};
use crate::stage::{
    KeyOverlay, StageCanvas, StageEvent, StageInteractionMode, StageSelection, empty_overlays,
    per_key_preview_colors, preview_colors,
};
use crate::stage_shader::StageShaderProgram;
use crate::theme::{
    self, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD,
    STATUS_ERROR, STATUS_SYNCED, STATUS_WARN,
};

pub const STAGE_CANVAS_ID: &str = "keyboard-stage-canvas";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Lighting,
    PerKeyRgb,
    KeyBindings,
    Macros,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Save,
    Apply,
    Undo,
    Redo,
    Escape,
}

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
enum PerKeyPaintAction {
    Paint,
    Erase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StrokePhase {
    Start,
    Continue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ApplyStrategy {
    Direct,
    Retry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingMacroSwitch {
    CreateNew,
    Select(Uuid),
    Duplicate(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingProfileSwitch {
    CreateNew,
    Select(Uuid),
    Duplicate(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BundleAction {
    Export,
    Import,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BundleFeedback {
    Exported {
        profile_name: String,
        file_label: String,
    },
    Imported {
        profile_name: String,
        reused_macros: usize,
        created_macros: usize,
    },
    ImportValidationFailed {
        file_label: String,
        issues: Vec<ValidationIssue>,
    },
    IoError {
        action: BundleAction,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FailedHardwareOp {
    ApplyProfile,
    FactoryReset,
}

#[derive(Debug, Clone)]
struct FailedHardwareBanner {
    op: FailedHardwareOp,
    message: String,
}

#[derive(Debug, Clone)]
enum ActiveModal {
    ZeroFnApply(ApplyStrategy),
    DirtyProfileSwitch(PendingProfileSwitch),
    DirtyProfileExport(Uuid),
    DirtyWindowClose(window::Id),
    DirtyMacroSwitch(PendingMacroSwitch),
    DeleteReferencedMacro {
        id: Uuid,
        name: String,
        affected_profiles: Vec<String>,
    },
    FactoryReset,
}

#[derive(Debug, Clone)]
struct AppliedSnapshot {
    profile: Profile,
    macros: MacroLibrary,
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectScreen(Screen),
    SelectEffect(LightingEffect),
    SelectColorMode(ColorMode),
    ColorPicker(ColorPickerEvent),
    ActivateCustomEffect,
    SelectPerKeyTool(PerKeyTool),
    SelectQuickZone(QuickZone),
    PerKeyColorPicker(ColorPickerEvent),
    ClearAllPerKey,
    FillAllPerKey,
    ToggleLedPower(bool),
    SetBrightness(u8),
    SetSpeed(u8),
    KeyBindings(KeyBindingsEvent),
    Macros(MacrosEvent),
    Profile(ProfileEvent),
    ConfirmProfileSwitchSave,
    ConfirmProfileSwitchDiscard,
    ConfirmExportSave,
    ExportDialogFinished {
        profile_id: Uuid,
        path: Option<PathBuf>,
    },
    ImportDialogFinished(Option<PathBuf>),
    DismissBundleFeedback,
    WindowCloseRequested(window::Id),
    ConfirmCloseSave,
    ConfirmCloseDiscard,
    ConfirmMacroSwitchSave,
    ConfirmMacroSwitchDiscard,
    ConfirmDeleteMacro,
    DiscardDraft,
    SaveDraft,
    ApplyToKeyboard,
    ConfirmZeroFnApply,
    CancelModal,
    RetryApply,
    CopyUdevCommand,
    RecheckHardware,
    ToggleUdevDetails,
    SetLivePreviewEnabled(bool),
    SetLocale(Locale),
    CopyConfigPath,
    RequestFactoryReset,
    ConfirmFactoryReset,
    Shortcut(Shortcut),
    HardwareEvent(HardwareEvent),
    StageEvent(StageEvent),
    DismissBanner,
    DismissStorageWarnings,
}

pub struct App {
    store: ProfileStore,
    draft: Draft,
    draft_history: DraftHistory,
    in_per_key_stroke: bool,
    in_color_drag: bool,
    hardware: HardwareHandle,
    connection: HardwareConnection,
    sync_state: SyncState,
    locale: Locale,
    screen: Screen,
    renderer_backend: GraphicsBackend,
    applying: bool,
    factory_resetting: bool,
    closing: bool,
    pending_close: Option<window::Id>,
    pending_apply: Option<AppliedSnapshot>,
    last_applied: Option<AppliedSnapshot>,
    hardware_lighting: Option<Lighting>,
    preview_revert_lighting: Option<Lighting>,
    active_modal: Option<ActiveModal>,
    pending_file_dialog: bool,
    bundle_feedback: Option<BundleFeedback>,
    profiles_ui: ProfilesUiState,
    macros: MacrosState,
    hardware_error: Option<FailedHardwareBanner>,
    storage_error: Option<String>,
    storage_warnings: Vec<StorageWarning>,
    udev_command_copied: bool,
    udev_command_expanded: bool,
    config_path_copied: bool,
    photo_handle: image::Handle,
    lighting_color_picker: ColorPickerState,
    per_key: PerKeyState,
    key_bindings: KeyBindingsState,
    key_bindings_selected: BTreeSet<PhysicalKey>,
    stage_hovered: Option<PhysicalKey>,
    stage_selection: StageSelection,
    stage_overlays: [KeyOverlay; PHYSICAL_KEY_COUNT],
}

impl App {
    pub fn new(store: ProfileStore, hardware: HardwareHandle) -> Self {
        let locale = store.state().locale.unwrap_or_else(Locale::detect_from_env);
        let storage_warnings = store.warnings().to_vec();
        let draft = Draft::new(store.active_profile().clone());
        let initial_color = draft.working().lighting.color;
        let mut key_bindings = KeyBindingsState::new();
        key_bindings.sync_from_layers(&draft.working().layers);
        let mut key_bindings_selected = BTreeSet::new();
        key_bindings_selected.insert(key_bindings.selected_key());
        let macros = MacrosState::new(store.macros());
        hardware.probe();

        Self {
            store,
            draft,
            draft_history: DraftHistory::new(),
            in_per_key_stroke: false,
            in_color_drag: false,
            hardware,
            connection: HardwareConnection::Disconnected,
            sync_state: SyncState::Disconnected,
            locale,
            screen: Screen::Lighting,
            renderer_backend: GraphicsBackend::detect_from_env(),
            applying: false,
            factory_resetting: false,
            closing: false,
            pending_close: None,
            pending_apply: None,
            last_applied: None,
            hardware_lighting: None,
            preview_revert_lighting: None,
            active_modal: None,
            pending_file_dialog: false,
            bundle_feedback: None,
            profiles_ui: ProfilesUiState::default(),
            macros,
            hardware_error: None,
            storage_error: None,
            storage_warnings,
            udev_command_copied: false,
            udev_command_expanded: false,
            config_path_copied: false,
            photo_handle: image::Handle::from_bytes(STAGE_PHOTO_PNG),
            lighting_color_picker: ColorPickerState::new(initial_color, false),
            per_key: PerKeyState::default(),
            key_bindings,
            key_bindings_selected,
            stage_hovered: None,
            stage_selection: StageSelection::new(),
            stage_overlays: empty_overlays(),
        }
    }

    pub fn title(&self) -> String {
        "Husky Hailstorm".to_string()
    }

    pub fn theme(&self) -> Theme {
        theme::hailstorm_theme()
    }

    pub fn hardware(&self) -> &HardwareHandle {
        &self.hardware
    }

    pub fn connection(&self) -> &HardwareConnection {
        &self.connection
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    pub fn sync_state(&self) -> SyncState {
        self.sync_state
    }

    pub fn is_applying(&self) -> bool {
        self.applying
    }

    pub fn is_factory_reset_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::FactoryReset))
    }

    pub fn error_banner(&self) -> Option<&str> {
        self.hardware_error
            .as_ref()
            .map(|e| e.message.as_str())
            .or(self.storage_error.as_deref())
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    pub fn is_color_picker_expanded(&self) -> bool {
        self.lighting_color_picker.is_expanded()
    }

    pub fn key_bindings(&self) -> &KeyBindingsState {
        &self.key_bindings
    }

    pub fn stage_overlays(&self) -> &[KeyOverlay; PHYSICAL_KEY_COUNT] {
        &self.stage_overlays
    }

    pub fn is_zero_fn_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::ZeroFnApply(_)))
    }

    pub fn macros(&self) -> &MacrosState {
        &self.macros
    }

    pub fn macro_library(&self) -> &MacroLibrary {
        self.store.macros()
    }

    pub fn is_macro_switch_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::DirtyMacroSwitch(_)))
    }

    pub fn is_delete_macro_modal_open(&self) -> bool {
        matches!(
            self.active_modal,
            Some(ActiveModal::DeleteReferencedMacro { .. })
        )
    }

    pub fn is_profile_switch_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::DirtyProfileSwitch(_)))
    }

    pub fn is_dirty_export_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::DirtyProfileExport(_)))
    }

    pub fn bundle_feedback(&self) -> Option<&BundleFeedback> {
        self.bundle_feedback.as_ref()
    }

    pub fn is_close_modal_open(&self) -> bool {
        matches!(self.active_modal, Some(ActiveModal::DirtyWindowClose(_)))
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn has_pending_close(&self) -> bool {
        self.pending_close.is_some()
    }

    pub fn profiles(&self) -> &[Profile] {
        self.store.profiles()
    }

    pub fn storage_warnings(&self) -> &[StorageWarning] {
        &self.storage_warnings
    }

    pub fn can_undo(&self) -> bool {
        self.draft_history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.draft_history.can_redo()
    }

    pub fn synced_profile_id(&self) -> Option<Uuid> {
        let active_id = self.draft.working().id;
        if self.is_profile_synced(self.draft.working()) {
            return Some(active_id);
        }
        self.store
            .profiles()
            .iter()
            .find(|p| p.id != active_id && self.is_profile_synced(p))
            .map(|p| p.id)
    }

    fn is_modal_open(&self) -> bool {
        self.active_modal.is_some()
    }

    fn is_ui_locked(&self) -> bool {
        self.applying || self.factory_resetting || self.closing || self.is_modal_open()
    }

    fn is_hardware_busy(&self) -> bool {
        self.applying || self.factory_resetting
    }

    fn reset_drag_coalescing(&mut self) {
        self.in_per_key_stroke = false;
        self.in_color_drag = false;
    }

    fn open_modal(&mut self, modal: ActiveModal) {
        self.key_bindings.collapse_popups();
        self.key_bindings.set_hovered(None);
        self.stage_hovered = None;
        self.reset_drag_coalescing();
        self.macros.stop_interactive_modes();
        self.profiles_ui.close_transient();
        self.active_modal = Some(modal);
        self.refresh_stage_state();
    }

    fn is_macro_dirty(&self) -> bool {
        self.macros.is_dirty(self.store.macros())
    }

    pub fn is_per_key_color_picker_expanded(&self) -> bool {
        self.per_key.color_picker.is_expanded()
    }

    pub fn per_key_tool(&self) -> PerKeyTool {
        self.per_key.tool
    }

    pub fn per_key_brush_color(&self) -> RgbColor {
        self.per_key.brush_color()
    }

    pub fn stage_selection(&self) -> &StageSelection {
        &self.stage_selection
    }

    fn can_apply(&self) -> bool {
        matches!(self.connection, HardwareConnection::Connected(_))
            && !self.is_hardware_busy()
            && !self.closing
    }

    fn can_live_preview(&self) -> bool {
        self.store.state().live_preview_enabled
            && matches!(self.connection, HardwareConnection::Connected(_))
            && !self.is_hardware_busy()
    }

    fn send_live_preview(&mut self, mode: PreviewMode) {
        if self.can_live_preview() {
            if self.preview_revert_lighting.is_none() {
                self.preview_revert_lighting = Some(
                    self.hardware_lighting
                        .clone()
                        .unwrap_or_else(|| self.draft.saved().lighting.clone()),
                );
            }
            let lighting = self.draft.working().lighting.clone();
            self.hardware_lighting = Some(lighting.clone());
            self.hardware.preview_lighting(lighting, mode);
        }
    }

    /// Reverts temporary Live Preview LEDs on Draft discard. Returns `true` when an immediate
    /// hardware revert packet was queued on the worker thread.
    fn revert_live_preview_on_discard(&mut self, lighting_changed: bool) -> bool {
        let target = self
            .preview_revert_lighting
            .take()
            .unwrap_or_else(|| self.draft.saved().lighting.clone());
        if lighting_changed && self.can_live_preview() {
            self.hardware_lighting = Some(target.clone());
            self.hardware
                .preview_lighting(target, PreviewMode::Immediate);
            true
        } else {
            self.hardware.cancel_preview();
            false
        }
    }

    fn discard_draft_and_revert_preview(&mut self) -> bool {
        let lighting_changed = self.draft.working().lighting != self.draft.saved().lighting;
        self.draft.discard();
        self.draft_history.clear();
        self.reset_drag_coalescing();
        self.revert_live_preview_on_discard(lighting_changed)
    }

    fn is_profile_synced(&self, profile: &Profile) -> bool {
        if !matches!(self.connection, HardwareConnection::Connected(_)) {
            return false;
        }
        let Some(applied) = &self.last_applied else {
            return false;
        };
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
        let library = self.store.macros();
        profile
            .layers
            .macro_slot_assignments()
            .iter()
            .all(|(_, _, id)| applied.macros.get(*id) == library.get(*id))
    }

    fn refresh_sync_after_edit(&mut self) {
        if !matches!(self.connection, HardwareConnection::Connected(_)) {
            return;
        }
        if self.last_applied.is_some() {
            self.sync_state = if self.is_profile_synced(self.draft.working()) {
                SyncState::Synced
            } else {
                SyncState::OutOfSync
            };
        }
    }

    fn record_snapshot_before(&mut self, before: DraftSnapshot) {
        self.reset_drag_coalescing();
        self.draft_history.record_before_edit(before);
    }

    fn record_draft_snapshot(&mut self) {
        let before = self.draft.snapshot();
        self.record_snapshot_before(before);
    }

    fn load_active_profile_into_draft(&mut self) {
        self.draft = Draft::new(self.store.active_profile().clone());
        self.draft_history.clear();
        self.reset_drag_coalescing();
        self.preview_revert_lighting = None;
        self.lighting_color_picker
            .sync_external(self.draft.working().lighting.color);
        let _ = self.lighting_color_picker.collapse();
        self.clear_stage_selection();
        self.stage_hovered = None;
        self.key_bindings.collapse_popups();
        self.key_bindings.set_hovered(None);
        self.key_bindings
            .sync_from_layers(&self.draft.working().layers);
        self.macros.stop_interactive_modes();
        self.profiles_ui.close_transient();
        self.refresh_stage_state();
        self.refresh_sync_after_edit();
    }

    fn perform_profile_switch(&mut self, target: PendingProfileSwitch) {
        let s = Strings::for_locale(self.locale);
        let result = match target {
            PendingProfileSwitch::Select(id) => self.store.set_active_profile(id).map(|_| ()),
            PendingProfileSwitch::CreateNew => {
                let name =
                    next_default_profile_name(s.profile_default_prefix, self.store.profiles());
                self.store
                    .create_profile(name)
                    .and_then(|created| self.store.set_active_profile(created.id).map(|_| ()))
            }
            PendingProfileSwitch::Duplicate(source_id) => {
                if let Some(src) = self.store.profile(source_id).cloned() {
                    let copy_name = next_duplicate_profile_name(
                        &src.name,
                        s.duplicate_suffix(),
                        self.store.profiles(),
                    );
                    self.store
                        .duplicate_profile(source_id, copy_name)
                        .and_then(|copy| self.store.set_active_profile(copy.id).map(|_| ()))
                } else {
                    Ok(())
                }
            }
        };

        match result {
            Ok(()) => {
                self.storage_error = None;
                self.load_active_profile_into_draft();
            }
            Err(err) => {
                self.storage_error = Some(err.to_string());
            }
        }
    }

    fn request_profile_switch(&mut self, target: PendingProfileSwitch) {
        if let PendingProfileSwitch::Select(id) = target
            && self.draft.working().id == id
        {
            return;
        }
        if self.draft.is_dirty() {
            self.open_modal(ActiveModal::DirtyProfileSwitch(target));
        } else {
            self.perform_profile_switch(target);
        }
    }

    fn launch_export_dialog(&mut self, profile_id: Uuid) -> Task<Message> {
        let Some(profile_name) = self.store.profile(profile_id).map(|p| p.name.clone()) else {
            return Task::none();
        };
        let s = Strings::for_locale(self.locale);
        let suggested = profile_export_filename(&profile_name);
        self.pending_file_dialog = true;
        bundle_dialog::pick_export_bundle_path(
            profile_id,
            suggested,
            s.bundle_export_dialog_title,
            s.bundle_file_filter_label,
        )
    }

    fn update_profiles(&mut self, ev: ProfileEvent) -> Task<Message> {
        match self.profiles_ui.update(ev) {
            ProfileEffect::None => {}
            ProfileEffect::CreateNew => {
                self.request_profile_switch(PendingProfileSwitch::CreateNew);
            }
            ProfileEffect::Import => {
                if !self.pending_file_dialog {
                    let s = Strings::for_locale(self.locale);
                    self.pending_file_dialog = true;
                    return bundle_dialog::pick_import_bundle_path(
                        s.bundle_import_dialog_title,
                        s.bundle_import_filter_label,
                    );
                }
            }
            ProfileEffect::Select(id) => {
                self.request_profile_switch(PendingProfileSwitch::Select(id));
            }
            ProfileEffect::StartRename(id) => {
                let name = if self.draft.working().id == id {
                    Some(self.draft.working().name.clone())
                } else {
                    self.store.profile(id).map(|p| p.name.clone())
                };
                if let Some(name) = name {
                    self.profiles_ui.start_rename(id, &name);
                }
            }
            ProfileEffect::CommitRename { id, name } => {
                let trimmed = name.trim().to_string();
                if trimmed.is_empty() {
                    return Task::none();
                }
                match self.store.rename_profile(id, &trimmed) {
                    Ok(updated) => {
                        if self.draft.working().id == id {
                            self.draft.rename_everywhere(updated.name);
                        }
                        self.storage_error = None;
                    }
                    Err(err) => self.storage_error = Some(err.to_string()),
                }
            }
            ProfileEffect::Duplicate(id) => {
                self.request_profile_switch(PendingProfileSwitch::Duplicate(id));
            }
            ProfileEffect::Export(id) => {
                if self.pending_file_dialog {
                    return Task::none();
                }
                if id == self.draft.working().id && self.draft.is_dirty() {
                    self.open_modal(ActiveModal::DirtyProfileExport(id));
                    return Task::none();
                }
                return self.launch_export_dialog(id);
            }
            ProfileEffect::MoveUp(id) => {
                if let Err(err) = self.store.move_profile_up(id) {
                    self.storage_error = Some(err.to_string());
                } else {
                    self.storage_error = None;
                }
            }
            ProfileEffect::MoveDown(id) => {
                if let Err(err) = self.store.move_profile_down(id) {
                    self.storage_error = Some(err.to_string());
                } else {
                    self.storage_error = None;
                }
            }
            ProfileEffect::Delete(id) => {
                let deleting_active = self.draft.working().id == id;
                match self.store.delete_profile(id) {
                    Ok(_) => {
                        self.storage_error = None;
                        if deleting_active {
                            self.hardware.cancel_preview();
                            self.load_active_profile_into_draft();
                        }
                    }
                    Err(err) => self.storage_error = Some(err.to_string()),
                }
            }
        }
        Task::none()
    }

    fn apply_draft_undo_redo(&mut self, undo: bool) {
        if self.is_ui_locked()
            || self.profiles_ui.is_renaming()
            || self.macros.is_renaming()
            || self.macros.is_recording()
        {
            return;
        }
        self.reset_drag_coalescing();
        let current = self.draft.snapshot();
        let next = if undo {
            self.draft_history.undo(current)
        } else {
            self.draft_history.redo(current)
        };
        let Some(snapshot) = next else {
            return;
        };
        let lighting_changed = snapshot.lighting != self.draft.working().lighting;
        self.draft.apply_snapshot(snapshot);
        self.lighting_color_picker
            .sync_external(self.draft.working().lighting.color);
        self.key_bindings
            .sync_from_layers(&self.draft.working().layers);
        self.refresh_stage_state();
        if lighting_changed {
            self.send_live_preview(PreviewMode::Immediate);
        }
        self.refresh_sync_after_edit();
    }

    /// Persists the dirty working Macro into `macros.json`. Returns `false` when validation or
    /// storage fails (surfacing the error inline on Screen 4 and in the shared banner elsewhere).
    fn persist_working_macro(&mut self) -> bool {
        if !self.is_macro_dirty() {
            return true;
        }
        let Some(working) = self.macros.working().cloned() else {
            return true;
        };
        if let Err(err) = working.validate() {
            if self.screen != Screen::Macros {
                self.storage_error = Some(err.to_string());
            }
            self.macros.set_validation_error(Some(err));
            return false;
        }
        match self.store.save_macro(working.clone()) {
            Ok(()) => {
                let saved = self
                    .store
                    .macros()
                    .get(working.id)
                    .cloned()
                    .unwrap_or(working);
                self.macros.mark_saved(&saved);
                self.storage_error = None;
                self.refresh_sync_after_edit();
                true
            }
            Err(err) => {
                self.storage_error = Some(err.to_string());
                false
            }
        }
    }

    fn perform_macro_switch(&mut self, target: PendingMacroSwitch) {
        match target {
            PendingMacroSwitch::CreateNew => {
                self.macros.create_new_draft(self.store.macros());
            }
            PendingMacroSwitch::Select(id) => {
                if let Some(m) = self.store.macros().get(id).cloned() {
                    self.macros.load_persisted(&m);
                }
            }
            PendingMacroSwitch::Duplicate(id) => {
                if let Some(src) = self.store.macros().get(id).cloned() {
                    let s = Strings::for_locale(self.locale);
                    let copy = Macro {
                        id: Uuid::new_v4(),
                        name: next_duplicate_name(
                            &src.name,
                            s.duplicate_suffix(),
                            self.store.macros(),
                        ),
                        playback_mode: src.playback_mode,
                        events: src.events.clone(),
                    };
                    match self.store.save_macro(copy.clone()) {
                        Ok(()) => self.macros.load_persisted(&copy),
                        Err(err) => self.storage_error = Some(err.to_string()),
                    }
                }
            }
        }
        self.refresh_stage_state();
    }

    fn request_macro_switch(&mut self, target: PendingMacroSwitch) {
        if let PendingMacroSwitch::Select(id) = target
            && self.macros.selected_id() == Some(id)
        {
            return;
        }
        if self.is_macro_dirty() {
            self.open_modal(ActiveModal::DirtyMacroSwitch(target));
        } else {
            self.perform_macro_switch(target);
        }
    }

    fn delete_macro_now(&mut self, id: Uuid) {
        match self.store.delete_macro(id) {
            Ok(_) => {
                self.draft.remove_macro_references_everywhere(id);
                self.draft_history.remove_macro_references(id);
                if self.macros.selected_id() == Some(id) {
                    self.macros.select_first_or_clear(self.store.macros());
                }
                self.key_bindings
                    .sync_from_layers(&self.draft.working().layers);
                self.refresh_sync_after_edit();
            }
            Err(err) => self.storage_error = Some(err.to_string()),
        }
        self.refresh_stage_state();
    }

    fn update_macros(&mut self, ev: MacrosEvent) {
        match self.macros.update(ev) {
            MacrosEffect::None => {}
            MacrosEffect::RefreshStage => self.refresh_stage_state(),
            MacrosEffect::RequestNewMacro => {
                self.request_macro_switch(PendingMacroSwitch::CreateNew)
            }
            MacrosEffect::RequestSelectMacro(id) => {
                self.request_macro_switch(PendingMacroSwitch::Select(id))
            }
            MacrosEffect::RequestDuplicateMacro(id) => {
                self.request_macro_switch(PendingMacroSwitch::Duplicate(id))
            }
            MacrosEffect::StartRename(id) => {
                let name = self
                    .macros
                    .working()
                    .filter(|w| w.id == id)
                    .map(|w| w.name.clone())
                    .or_else(|| self.store.macros().get(id).map(|m| m.name.clone()));
                if let Some(name) = name {
                    self.macros.start_rename(id, &name);
                }
            }
            MacrosEffect::CommitRename { id, name } => {
                let trimmed = name.trim().to_string();
                if trimmed.is_empty() {
                    return;
                }
                if self.macros.selected_id() == Some(id) {
                    let was_clean = !self.is_macro_dirty();
                    self.macros.apply_working_rename(trimmed);
                    if was_clean {
                        let _ = self.persist_working_macro();
                    }
                } else if let Some(mut m) = self.store.macros().get(id).cloned() {
                    m.name = trimmed;
                    match self.store.save_macro(m) {
                        Ok(()) => {
                            self.storage_error = None;
                            self.refresh_sync_after_edit();
                        }
                        Err(err) => self.storage_error = Some(err.to_string()),
                    }
                }
                self.refresh_stage_state();
            }
            MacrosEffect::RequestDeleteMacro(id) => {
                if self.macros.is_new_unsaved() && self.macros.selected_id() == Some(id) {
                    self.macros.discard_working(self.store.macros());
                    self.refresh_stage_state();
                    return;
                }
                let Some(name) = self.store.macros().get(id).map(|m| m.name.clone()) else {
                    return;
                };
                let active_id = self.draft.working().id;
                let referencing = self.store.profiles_referencing_macro(id);
                let active_listed = referencing.iter().any(|p| p.id == active_id);
                let mut affected_profiles: Vec<String> =
                    referencing.into_iter().map(|p| p.name.clone()).collect();
                if !active_listed && self.draft.working().layers.references_macro(id) {
                    affected_profiles.push(self.draft.working().name.clone());
                }
                if affected_profiles.is_empty() {
                    self.delete_macro_now(id);
                } else {
                    self.open_modal(ActiveModal::DeleteReferencedMacro {
                        id,
                        name,
                        affected_profiles,
                    });
                }
            }
            MacrosEffect::ToggleRecording => {
                self.macros.toggle_recording(self.store.macros());
                self.refresh_stage_state();
            }
            MacrosEffect::TogglePickTriggerKey => {
                // A brand-new Macro must exist in the Macro Library before a Key Binding references it.
                if !self.macros.is_picking_trigger_key()
                    && self.macros.is_new_unsaved()
                    && !self.persist_working_macro()
                {
                    return;
                }
                self.macros
                    .toggle_pick_trigger_key(&self.draft.working().layers);
                self.refresh_stage_state();
            }
            MacrosEffect::UnbindTriggerKey(layer, key) => {
                let before = self.draft.snapshot();
                if self
                    .draft
                    .working_mut()
                    .layers
                    .set_binding(layer, key, KeyBinding::Default)
                    .is_ok()
                {
                    if self.draft.snapshot() != before {
                        self.record_snapshot_before(before);
                    }
                    self.key_bindings
                        .sync_from_layers(&self.draft.working().layers);
                    self.refresh_sync_after_edit();
                    self.refresh_stage_state();
                }
            }
        }
    }

    fn assign_macro_trigger(&mut self, key: PhysicalKey) {
        let Some(macro_id) = self.macros.selected_id() else {
            return;
        };
        let layer = self.macros.target_layer();
        if layer == Layer::Fn && key.is_factory_fn_reserved() {
            return;
        }
        let before = self.draft.snapshot();
        if self
            .draft
            .working_mut()
            .layers
            .set_binding(layer, key, KeyBinding::Macro { macro_id })
            .is_ok()
        {
            if self.draft.snapshot() != before {
                self.record_snapshot_before(before);
            }
            self.macros.stop_interactive_modes();
            self.key_bindings
                .sync_from_layers(&self.draft.working().layers);
            self.refresh_sync_after_edit();
        }
        self.refresh_stage_state();
    }

    fn refresh_stage_state(&mut self) {
        if self.screen == Screen::KeyBindings {
            self.key_bindings_selected.clear();
            self.key_bindings_selected
                .insert(self.key_bindings.selected_key());
            self.stage_overlays = build_stage_overlays(
                &self.draft.working().layers,
                self.key_bindings.active_layer(),
                self.store.macros(),
            );
        } else if self.screen == Screen::Macros {
            self.stage_overlays = build_macro_stage_overlays(
                &self.draft.working().layers,
                self.store.macros(),
                &self.macros,
            );
        } else {
            self.stage_overlays = empty_overlays();
        }
    }

    fn persist_draft(&mut self) -> bool {
        match self.store.save_profile(self.draft.working()) {
            Ok(()) => {
                self.draft.mark_saved();
                self.preview_revert_lighting = None;
                self.storage_error = None;
                true
            }
            Err(err) => {
                self.storage_error = Some(err.to_string());
                false
            }
        }
    }

    fn start_apply(&mut self, strategy: ApplyStrategy) {
        self.key_bindings.collapse_popups();
        self.key_bindings.set_hovered(None);
        self.stage_hovered = None;
        self.macros.stop_interactive_modes();
        self.refresh_stage_state();
        // Disk-save-before-write invariant: persist dirty Macro + Draft before sending packets.
        if self.persist_working_macro() && self.persist_draft() {
            self.applying = true;
            self.hardware_error = None;
            let profile = self.draft.working().clone();
            let macros = self.store.macros().clone();
            self.pending_apply = Some(AppliedSnapshot {
                profile: profile.clone(),
                macros: macros.clone(),
            });
            match strategy {
                ApplyStrategy::Direct => self.hardware.apply_profile(profile, macros),
                ApplyStrategy::Retry => self.hardware.retry_apply_profile(profile, macros),
            }
        }
    }

    fn start_factory_reset(&mut self, strategy: ApplyStrategy) {
        self.key_bindings.collapse_popups();
        self.key_bindings.set_hovered(None);
        self.stage_hovered = None;
        self.reset_drag_coalescing();
        self.macros.stop_interactive_modes();
        self.profiles_ui.close_transient();
        self.refresh_stage_state();
        // Software Factory Reset writes verified defaults to the Keyboard ONLY;
        // host Profiles, Macro Library, and state.json remain completely untouched.
        self.factory_resetting = true;
        self.hardware_error = None;
        match strategy {
            ApplyStrategy::Direct => self.hardware.factory_reset(),
            ApplyStrategy::Retry => self.hardware.retry_factory_reset(),
        }
    }

    fn handle_hardware_op_failure(
        &mut self,
        op: FailedHardwareOp,
        message: String,
        connection: HardwareConnection,
    ) {
        self.applying = false;
        self.factory_resetting = false;
        self.pending_apply = None;
        self.last_applied = None;
        self.hardware_lighting = None;
        self.preview_revert_lighting = None;
        self.connection = connection;
        self.sync_state = match self.connection {
            HardwareConnection::Connected(_) => SyncState::Unknown,
            _ => SyncState::Disconnected,
        };
        // When EACCES is active, the dedicated udev banner takes precedence over a
        // duplicate failure banner in the shared inline slot.
        self.hardware_error = if matches!(self.connection, HardwareConnection::PermissionDenied(_))
        {
            None
        } else {
            Some(FailedHardwareBanner { op, message })
        };
    }

    fn last_applied_summary(&self) -> String {
        let Some(last) = self.store.state().last_applied.as_ref() else {
            return "—".to_string();
        };
        match self
            .store
            .profiles()
            .iter()
            .find(|p| p.id == last.profile_id)
        {
            Some(profile) => format!("{} · {}", profile.name, last.applied_at),
            None => last.applied_at.clone(),
        }
    }

    fn request_apply(&mut self, strategy: ApplyStrategy) {
        if !self.draft.working().layers.has_base_fn_binding() {
            self.open_modal(ActiveModal::ZeroFnApply(strategy));
        } else {
            self.start_apply(strategy);
        }
    }

    /// Ensures `LightingEffect::Custom` is active before applying a per-key mutation,
    /// records an undo snapshot when requested, and dispatches Live Preview if anything changed.
    fn apply_per_key_mutation(
        &mut self,
        preview_mode: PreviewMode,
        record_undo: bool,
        mutate: impl FnOnce(&mut hhailstorm_core::domain::PerKeyMap) -> bool,
    ) -> bool {
        let before = self.draft.snapshot();
        let lighting = &mut self.draft.working_mut().lighting;
        let effect_changed = lighting.effect != LightingEffect::Custom;
        if effect_changed {
            lighting.effect = LightingEffect::Custom;
        }
        let map_changed = mutate(&mut lighting.per_key);
        if effect_changed || map_changed {
            if record_undo {
                self.draft_history.record_before_edit(before);
            }
            self.send_live_preview(preview_mode);
            self.refresh_sync_after_edit();
            true
        } else {
            false
        }
    }

    fn clear_stage_selection(&mut self) {
        self.stage_selection.clear();
        self.per_key.active_zone = None;
    }

    /// Direct brush painting or erasing clears any active Quick Zone / multi-selection so
    /// subsequent color changes adjust the brush without overwriting previously painted or
    /// erased keys.
    fn paint_or_erase_stage_key(
        &mut self,
        key: PhysicalKey,
        action: PerKeyPaintAction,
        phase: StrokePhase,
    ) {
        let color = match action {
            PerKeyPaintAction::Paint => self.per_key.brush_color(),
            PerKeyPaintAction::Erase => RgbColor::BLACK,
        };
        self.clear_stage_selection();
        self.in_color_drag = false;
        if phase == StrokePhase::Start {
            self.in_per_key_stroke = false;
        }
        let record_undo = !self.in_per_key_stroke;
        if self.apply_per_key_mutation(PreviewMode::Debounced, record_undo, |map| {
            map.set(key, color)
        }) {
            self.in_per_key_stroke = true;
        }
    }

    fn apply_active_per_key_tool(&mut self, key: PhysicalKey, phase: StrokePhase) {
        match self.per_key.tool {
            PerKeyTool::Paint => {
                self.paint_or_erase_stage_key(key, PerKeyPaintAction::Paint, phase)
            }
            PerKeyTool::Erase => {
                self.paint_or_erase_stage_key(key, PerKeyPaintAction::Erase, phase)
            }
            PerKeyTool::Eyedropper if phase == StrokePhase::Start => {
                let sampled = self.draft.working().lighting.per_key.color_or_black(key);
                self.per_key.sample_color(sampled);
            }
            PerKeyTool::Eyedropper => {}
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SelectScreen(screen) => {
                if !self.is_ui_locked() {
                    self.screen = screen;
                    self.config_path_copied = false;
                    self.stage_hovered = None;
                    self.reset_drag_coalescing();
                    let _ = self.lighting_color_picker.collapse();
                    self.key_bindings.collapse_popups();
                    self.key_bindings.set_hovered(None);
                    self.macros.stop_interactive_modes();
                    self.profiles_ui.close_transient();
                    if screen == Screen::Macros
                        && !self.macros.is_new_unsaved()
                        && self
                            .macros
                            .selected_id()
                            .is_none_or(|id| self.store.macros().get(id).is_none())
                    {
                        self.macros.select_first_or_clear(self.store.macros());
                    }
                    self.key_bindings
                        .sync_from_layers(&self.draft.working().layers);
                    self.refresh_stage_state();
                }
            }
            Message::SelectEffect(effect) => {
                if !self.is_ui_locked() && self.draft.working().lighting.effect != effect {
                    self.record_draft_snapshot();
                    self.draft.working_mut().lighting.effect = effect;
                    let lighting = &self.draft.working().lighting;
                    if !lighting.effect.supports_fixed_color() || lighting.effective_colourful() {
                        let _ = self.lighting_color_picker.collapse();
                    }
                    self.send_live_preview(PreviewMode::Immediate);
                    self.refresh_sync_after_edit();
                }
            }
            Message::SelectColorMode(mode) => {
                if !self.is_ui_locked()
                    && self.draft.working().lighting.effect.supports_color_mode()
                    && self.draft.working().lighting.color_mode != mode
                {
                    self.record_draft_snapshot();
                    self.draft.working_mut().lighting.color_mode = mode;
                    if mode == ColorMode::Rainbow {
                        let _ = self.lighting_color_picker.collapse();
                    }
                    self.send_live_preview(PreviewMode::Immediate);
                    self.refresh_sync_after_edit();
                }
            }
            Message::ColorPicker(ev) => {
                if matches!(ev, ColorPickerEvent::DragEnded) {
                    self.in_color_drag = false;
                    return Task::none();
                }
                let is_drag = is_color_picker_drag(&ev);
                let preview_mode = color_picker_preview_mode(&ev);
                if !self.is_ui_locked()
                    && let Some(color) = self.lighting_color_picker.update(ev)
                    && self.draft.working().lighting.color != color
                {
                    if is_drag {
                        self.in_per_key_stroke = false;
                        if !self.in_color_drag {
                            self.draft_history.record_before_edit(self.draft.snapshot());
                            self.in_color_drag = true;
                        }
                    } else {
                        self.record_draft_snapshot();
                    }
                    self.draft.working_mut().lighting.color = color;
                    self.send_live_preview(preview_mode);
                    self.refresh_sync_after_edit();
                }
            }
            Message::ActivateCustomEffect => {
                if !self.is_ui_locked()
                    && self.draft.working().lighting.effect != LightingEffect::Custom
                {
                    self.record_draft_snapshot();
                    self.draft.working_mut().lighting.effect = LightingEffect::Custom;
                    self.send_live_preview(PreviewMode::Immediate);
                    self.refresh_sync_after_edit();
                }
            }
            Message::SelectPerKeyTool(tool) => {
                if !self.is_ui_locked() {
                    self.reset_drag_coalescing();
                    self.per_key.tool = tool;
                }
            }
            Message::SelectQuickZone(zone) => {
                if !self.is_ui_locked() {
                    self.reset_drag_coalescing();
                    self.stage_selection
                        .select_keys(zone.keys().iter().copied());
                    self.per_key.active_zone = Some(zone);
                }
            }
            Message::PerKeyColorPicker(ev) => {
                if matches!(ev, ColorPickerEvent::DragEnded) {
                    self.in_color_drag = false;
                    return Task::none();
                }
                let is_drag = is_color_picker_drag(&ev);
                let preview_mode = color_picker_preview_mode(&ev);
                if !self.is_ui_locked()
                    && let Some(color) = self.per_key.color_picker.update(ev)
                    && !self.stage_selection.is_empty()
                {
                    let keys: Vec<PhysicalKey> =
                        self.stage_selection.keys().iter().copied().collect();
                    self.in_per_key_stroke = false;
                    let record_undo = !is_drag || !self.in_color_drag;
                    if self.apply_per_key_mutation(preview_mode, record_undo, |map| {
                        let mut changed = false;
                        for key in keys {
                            if map.set(key, color) {
                                changed = true;
                            }
                        }
                        changed
                    }) {
                        self.in_color_drag = is_drag;
                    }
                }
            }
            Message::ClearAllPerKey => {
                if !self.is_ui_locked() {
                    self.reset_drag_coalescing();
                    let _ = self
                        .apply_per_key_mutation(PreviewMode::Immediate, true, |map| map.clear());
                }
            }
            Message::FillAllPerKey => {
                if !self.is_ui_locked() {
                    self.reset_drag_coalescing();
                    let color = self.per_key.brush_color();
                    let _ = self.apply_per_key_mutation(PreviewMode::Immediate, true, |map| {
                        map.fill_all(color)
                    });
                }
            }
            Message::ToggleLedPower(on) => {
                if !self.is_ui_locked() && self.draft.working().lighting.is_led_on() != on {
                    self.record_draft_snapshot();
                    self.draft.set_led_power(on);
                    self.send_live_preview(PreviewMode::Immediate);
                    self.refresh_sync_after_edit();
                }
            }
            Message::SetBrightness(bright) => {
                let clamped = bright.min(MAX_BRIGHTNESS);
                if !self.is_ui_locked() && self.draft.working().lighting.brightness != clamped {
                    self.record_draft_snapshot();
                    self.draft.set_brightness(clamped);
                    self.send_live_preview(PreviewMode::Debounced);
                    self.refresh_sync_after_edit();
                }
            }
            Message::SetSpeed(speed) => {
                let clamped = speed.min(MAX_SPEED);
                if !self.is_ui_locked()
                    && self.draft.working().lighting.effect.supports_speed()
                    && self.draft.working().lighting.speed != clamped
                {
                    self.record_draft_snapshot();
                    self.draft.working_mut().lighting.speed = clamped;
                    self.send_live_preview(PreviewMode::Debounced);
                    self.refresh_sync_after_edit();
                }
            }
            Message::KeyBindings(ev) => {
                if !self.is_ui_locked() {
                    let before = self.draft.snapshot();
                    let changed = self
                        .key_bindings
                        .update(ev, &mut self.draft.working_mut().layers);
                    if changed {
                        self.record_snapshot_before(before);
                        self.refresh_sync_after_edit();
                    }
                    self.refresh_stage_state();
                }
            }
            Message::Macros(ev) => {
                if !self.is_ui_locked() {
                    self.update_macros(ev);
                }
            }
            Message::Profile(ev) => {
                if !self.is_ui_locked() {
                    return self.update_profiles(ev);
                }
            }
            Message::ConfirmProfileSwitchSave => {
                if let Some(ActiveModal::DirtyProfileSwitch(target)) = self.active_modal.take()
                    && self.persist_draft()
                {
                    self.perform_profile_switch(target);
                }
            }
            Message::ConfirmProfileSwitchDiscard => {
                if let Some(ActiveModal::DirtyProfileSwitch(target)) = self.active_modal.take() {
                    let _ = self.discard_draft_and_revert_preview();
                    self.perform_profile_switch(target);
                }
            }
            Message::ConfirmExportSave => {
                if let Some(ActiveModal::DirtyProfileExport(profile_id)) = self.active_modal.take()
                    && self.persist_draft()
                {
                    return self.launch_export_dialog(profile_id);
                }
            }
            Message::ExportDialogFinished { profile_id, path } => {
                self.pending_file_dialog = false;
                if let Some(path) = path
                    && !self.is_ui_locked()
                {
                    match self
                        .store
                        .export_profile_bundle(profile_id, &path, APP_VERSION)
                    {
                        Ok(bundle) => {
                            self.bundle_feedback = Some(BundleFeedback::Exported {
                                profile_name: bundle.profile.name,
                                file_label: bundle_file_label(&path),
                            });
                        }
                        Err(err) => {
                            self.bundle_feedback = Some(BundleFeedback::IoError {
                                action: BundleAction::Export,
                                message: err.to_string(),
                            });
                        }
                    }
                }
            }
            Message::ImportDialogFinished(path) => {
                self.pending_file_dialog = false;
                if let Some(path) = path
                    && !self.is_ui_locked()
                {
                    let s = Strings::for_locale(self.locale);
                    match self.store.import_profile_bundle(&path, s.imported_suffix()) {
                        Ok(report) => {
                            if self.macros.selected_id().is_none() && !self.macros.is_new_unsaved()
                            {
                                self.macros.select_first_or_clear(self.store.macros());
                            }
                            self.refresh_stage_state();
                            self.bundle_feedback = Some(BundleFeedback::Imported {
                                profile_name: report.profile.name,
                                reused_macros: report.reused_macros,
                                created_macros: report.created_macros,
                            });
                        }
                        Err(BundleImportError::Validation(err)) => {
                            self.bundle_feedback = Some(BundleFeedback::ImportValidationFailed {
                                file_label: bundle_file_label(&path),
                                issues: err.0,
                            });
                        }
                        Err(BundleImportError::Io { source, .. }) => {
                            self.bundle_feedback = Some(BundleFeedback::IoError {
                                action: BundleAction::Import,
                                message: source.to_string(),
                            });
                        }
                        Err(BundleImportError::Storage(err)) => {
                            self.bundle_feedback = Some(BundleFeedback::IoError {
                                action: BundleAction::Import,
                                message: err.to_string(),
                            });
                        }
                    }
                }
            }
            Message::DismissBundleFeedback => {
                if !self.is_ui_locked() {
                    self.bundle_feedback = None;
                }
            }
            Message::WindowCloseRequested(window_id) => {
                if self.applying || self.closing {
                    return Task::none();
                }
                if !self.draft.is_dirty() && !self.is_macro_dirty() {
                    self.closing = true;
                    return window::close(window_id);
                }
                self.open_modal(ActiveModal::DirtyWindowClose(window_id));
            }
            Message::ConfirmCloseSave => {
                if let Some(ActiveModal::DirtyWindowClose(window_id)) = self.active_modal.take()
                    && self.persist_working_macro()
                    && self.persist_draft()
                {
                    self.closing = true;
                    return window::close(window_id);
                }
            }
            Message::ConfirmCloseDiscard => {
                if let Some(ActiveModal::DirtyWindowClose(window_id)) = self.active_modal.take() {
                    if self.is_macro_dirty() {
                        self.macros.discard_working(self.store.macros());
                    }
                    let awaiting_preview_revert = if self.draft.is_dirty() {
                        self.discard_draft_and_revert_preview()
                    } else {
                        false
                    };
                    self.closing = true;
                    if awaiting_preview_revert {
                        self.pending_close = Some(window_id);
                        return Task::none();
                    }
                    return window::close(window_id);
                }
            }
            Message::ConfirmMacroSwitchSave => {
                if let Some(ActiveModal::DirtyMacroSwitch(target)) = self.active_modal.take()
                    && self.persist_working_macro()
                {
                    self.perform_macro_switch(target);
                }
            }
            Message::ConfirmMacroSwitchDiscard => {
                if let Some(ActiveModal::DirtyMacroSwitch(target)) = self.active_modal.take() {
                    self.macros.discard_working(self.store.macros());
                    self.storage_error = None;
                    self.perform_macro_switch(target);
                }
            }
            Message::ConfirmDeleteMacro => {
                if let Some(ActiveModal::DeleteReferencedMacro { id, .. }) =
                    self.active_modal.take()
                {
                    self.delete_macro_now(id);
                }
            }
            Message::DiscardDraft => {
                if !self.is_ui_locked() && self.is_macro_dirty() {
                    self.macros.discard_working(self.store.macros());
                    self.storage_error = None;
                    self.refresh_stage_state();
                }
                if !self.is_ui_locked() && self.draft.is_dirty() {
                    let _ = self.discard_draft_and_revert_preview();
                    self.lighting_color_picker
                        .sync_external(self.draft.working().lighting.color);
                    let _ = self.lighting_color_picker.collapse();
                    self.stage_hovered = None;
                    self.key_bindings.collapse_popups();
                    self.key_bindings
                        .sync_from_layers(&self.draft.working().layers);
                    self.refresh_stage_state();
                    self.refresh_sync_after_edit();
                }
            }
            Message::SaveDraft => {
                if !self.is_ui_locked() && self.is_macro_dirty() {
                    let _ = self.persist_working_macro();
                    self.refresh_stage_state();
                }
                if !self.is_ui_locked() && self.draft.is_dirty() {
                    let _ = self.persist_draft();
                }
            }
            Message::ApplyToKeyboard => {
                if !self.is_modal_open() && self.can_apply() {
                    self.request_apply(ApplyStrategy::Direct);
                }
            }
            Message::ConfirmZeroFnApply => {
                if let Some(ActiveModal::ZeroFnApply(strategy)) = self.active_modal.take() {
                    let allowed = match strategy {
                        ApplyStrategy::Direct => self.can_apply(),
                        ApplyStrategy::Retry => !self.applying && !self.closing,
                    };
                    if allowed {
                        self.start_apply(strategy);
                    }
                }
            }
            Message::CancelModal => {
                self.active_modal = None;
            }
            Message::RetryApply => {
                if !self.is_ui_locked() {
                    match self.hardware_error.as_ref().map(|e| e.op) {
                        Some(FailedHardwareOp::FactoryReset) => {
                            self.start_factory_reset(ApplyStrategy::Retry);
                        }
                        _ => self.request_apply(ApplyStrategy::Retry),
                    }
                }
            }
            Message::CopyUdevCommand => {
                let cmd = match &self.connection {
                    HardwareConnection::PermissionDenied(diag) => diag.setup_command(),
                    _ => udev_setup_command(),
                };
                self.udev_command_copied = true;
                return clipboard::write(cmd);
            }
            Message::RecheckHardware => {
                if !self.is_ui_locked() {
                    self.udev_command_copied = false;
                    self.hardware.probe();
                }
            }
            Message::ToggleUdevDetails => {
                if !self.is_ui_locked() {
                    self.udev_command_expanded = !self.udev_command_expanded;
                }
            }
            Message::SetLivePreviewEnabled(enabled) => {
                if !self.is_ui_locked() && self.store.state().live_preview_enabled != enabled {
                    match self.store.set_live_preview_enabled(enabled) {
                        Ok(()) => {
                            self.storage_error = None;
                            if !enabled {
                                self.hardware.cancel_preview();
                            }
                        }
                        Err(err) => {
                            self.storage_error = Some(err.to_string());
                        }
                    }
                }
            }
            Message::SetLocale(locale) => {
                if !self.is_ui_locked() && self.locale != locale {
                    match self.store.set_locale(Some(locale)) {
                        Ok(()) => {
                            self.locale = locale;
                            self.storage_error = None;
                        }
                        Err(err) => self.storage_error = Some(err.to_string()),
                    }
                }
            }
            Message::CopyConfigPath => {
                self.config_path_copied = true;
                return clipboard::write(self.store.root().display().to_string());
            }
            Message::RequestFactoryReset => {
                if !self.is_modal_open() && self.can_apply() {
                    self.open_modal(ActiveModal::FactoryReset);
                }
            }
            Message::ConfirmFactoryReset => {
                if matches!(self.active_modal, Some(ActiveModal::FactoryReset)) {
                    self.active_modal = None;
                    if self.can_apply() {
                        self.start_factory_reset(ApplyStrategy::Direct);
                    }
                }
            }
            Message::Shortcut(Shortcut::Save) => {
                if !self.is_modal_open() {
                    return self.update(Message::SaveDraft);
                }
            }
            Message::Shortcut(Shortcut::Apply) => {
                if !self.is_modal_open() {
                    return self.update(Message::ApplyToKeyboard);
                }
            }
            Message::Shortcut(Shortcut::Undo) => {
                self.apply_draft_undo_redo(true);
            }
            Message::Shortcut(Shortcut::Redo) => {
                self.apply_draft_undo_redo(false);
            }
            Message::Shortcut(Shortcut::Escape) => {
                if self.active_modal.take().is_none() && !self.profiles_ui.cancel_transient() {
                    match self.screen {
                        Screen::Lighting => {
                            let _ = self.lighting_color_picker.collapse();
                        }
                        Screen::PerKeyRgb if !self.per_key.color_picker.collapse() => {
                            self.clear_stage_selection();
                        }
                        Screen::KeyBindings if !self.key_bindings.cancel_capture() => {
                            self.key_bindings.collapse_popups();
                        }
                        Screen::Macros
                            if !self.macros.is_recording() && self.macros.cancel_transient_ui() =>
                        {
                            self.refresh_stage_state();
                        }
                        _ => {}
                    }
                }
            }
            Message::HardwareEvent(event) => match event {
                HardwareEvent::ConnectionChanged(conn) => {
                    if !matches!(conn, HardwareConnection::PermissionDenied(_)) {
                        self.udev_command_copied = false;
                    }
                    match &conn {
                        HardwareConnection::Connected(_) => {
                            self.sync_state = SyncState::Unknown;
                            self.last_applied = None;
                            self.hardware_lighting = None;
                            self.preview_revert_lighting = None;
                        }
                        HardwareConnection::Disconnected
                        | HardwareConnection::PermissionDenied(_) => {
                            self.sync_state = SyncState::Disconnected;
                            self.applying = false;
                            self.factory_resetting = false;
                            if matches!(
                                self.active_modal,
                                Some(ActiveModal::ZeroFnApply(ApplyStrategy::Direct))
                                    | Some(ActiveModal::FactoryReset)
                            ) {
                                self.active_modal = None;
                            }
                            self.pending_apply = None;
                            self.last_applied = None;
                            self.hardware_lighting = None;
                            self.preview_revert_lighting = None;
                            if let Some(window_id) = self.pending_close.take() {
                                self.connection = conn;
                                return window::close(window_id);
                            }
                        }
                    }
                    self.connection = conn;
                }
                HardwareEvent::LivePreviewSent => {
                    if let Some(window_id) = self.pending_close.take() {
                        return window::close(window_id);
                    }
                }
                HardwareEvent::ApplyStarted => {
                    self.applying = true;
                    self.reset_drag_coalescing();
                    self.key_bindings.collapse_popups();
                    self.key_bindings.set_hovered(None);
                    self.macros.stop_interactive_modes();
                    self.profiles_ui.close_transient();
                }
                HardwareEvent::ApplySucceeded => {
                    self.applying = false;
                    self.last_applied = self.pending_apply.take().or_else(|| {
                        Some(AppliedSnapshot {
                            profile: self.draft.working().clone(),
                            macros: self.store.macros().clone(),
                        })
                    });
                    self.hardware_lighting = self
                        .last_applied
                        .as_ref()
                        .map(|a| a.profile.lighting.clone());
                    self.preview_revert_lighting = None;
                    self.sync_state = SyncState::Synced;
                    self.hardware_error = None;
                    let profile_id = self.draft.working().id;
                    if let Err(err) = self.store.record_applied(profile_id, utc_iso8601_now()) {
                        self.storage_error = Some(err.to_string());
                    }
                }
                HardwareEvent::ApplyFailed {
                    message,
                    connection,
                } => {
                    self.handle_hardware_op_failure(
                        FailedHardwareOp::ApplyProfile,
                        message,
                        connection,
                    );
                }
                HardwareEvent::FactoryResetStarted => {
                    self.factory_resetting = true;
                    self.reset_drag_coalescing();
                    self.key_bindings.collapse_popups();
                    self.key_bindings.set_hovered(None);
                    self.macros.stop_interactive_modes();
                    self.profiles_ui.close_transient();
                }
                HardwareEvent::FactoryResetSucceeded => {
                    self.factory_resetting = false;
                    self.last_applied = None;
                    self.hardware_lighting = None;
                    self.preview_revert_lighting = None;
                    self.sync_state = SyncState::OutOfSync;
                    self.hardware_error = None;
                }
                HardwareEvent::FactoryResetFailed {
                    message,
                    connection,
                } => {
                    self.handle_hardware_op_failure(
                        FailedHardwareOp::FactoryReset,
                        message,
                        connection,
                    );
                }
            },
            Message::StageEvent(StageEvent::RendererDetected { is_tiny_skia }) => {
                self.renderer_backend = if is_tiny_skia {
                    GraphicsBackend::TinySkia
                } else {
                    GraphicsBackend::Wgpu
                };
            }
            Message::StageEvent(event) => {
                if self.is_ui_locked() {
                    return Task::none();
                }
                match (self.screen, event) {
                    (Screen::Lighting, StageEvent::StageClicked) => {
                        self.screen = Screen::PerKeyRgb;
                        self.stage_hovered = None;
                        self.reset_drag_coalescing();
                        let _ = self.lighting_color_picker.collapse();
                        self.refresh_stage_state();
                    }
                    (Screen::PerKeyRgb, StageEvent::HoverChanged(hovered)) => {
                        self.stage_hovered = hovered;
                    }
                    (Screen::PerKeyRgb, StageEvent::BackgroundClicked) => {
                        self.clear_stage_selection();
                    }
                    (
                        Screen::PerKeyRgb,
                        StageEvent::KeyClicked {
                            key,
                            shift,
                            right_button,
                        },
                    ) => {
                        if right_button {
                            self.paint_or_erase_stage_key(
                                key,
                                PerKeyPaintAction::Erase,
                                StrokePhase::Start,
                            );
                        } else if shift {
                            self.reset_drag_coalescing();
                            self.stage_selection.click(key, true);
                            self.per_key.active_zone = None;
                        } else {
                            self.apply_active_per_key_tool(key, StrokePhase::Start);
                        }
                    }
                    (Screen::PerKeyRgb, StageEvent::DragKey { key, erase }) => {
                        if erase {
                            self.paint_or_erase_stage_key(
                                key,
                                PerKeyPaintAction::Erase,
                                StrokePhase::Continue,
                            );
                        } else {
                            self.apply_active_per_key_tool(key, StrokePhase::Continue);
                        }
                    }
                    (Screen::PerKeyRgb, StageEvent::DragEnded) => {
                        self.in_per_key_stroke = false;
                    }
                    (Screen::KeyBindings, StageEvent::HoverChanged(hovered)) => {
                        self.key_bindings.set_hovered(hovered);
                    }
                    (
                        Screen::KeyBindings,
                        StageEvent::KeyClicked {
                            key,
                            right_button: false,
                            ..
                        },
                    ) => {
                        self.key_bindings
                            .select_key(key, &self.draft.working().layers);
                        self.refresh_stage_state();
                    }
                    (Screen::Macros, StageEvent::HoverChanged(hovered))
                        if self.macros.is_picking_trigger_key() =>
                    {
                        self.macros.set_hovered_key(hovered);
                    }
                    (
                        Screen::Macros,
                        StageEvent::KeyClicked {
                            key,
                            right_button: false,
                            ..
                        },
                    ) if self.macros.is_picking_trigger_key() => {
                        self.assign_macro_trigger(key);
                    }
                    _ => {}
                }
            }
            Message::DismissBanner => {
                self.hardware_error = None;
                self.storage_error = None;
            }
            Message::DismissStorageWarnings => {
                self.storage_warnings.clear();
            }
        }
        Task::none()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let hw_sub = Subscription::run_with(
            HardwareStreamId(self.hardware.clone()),
            hardware_event_stream,
        );

        let key_sub = if self.screen == Screen::Macros
            && self.macros.is_recording()
            && !self.applying
            && !self.is_modal_open()
        {
            // Window-wide Macro recording: Esc is recorded as a Macro Event (never a shortcut),
            // while keys consumed by focused text inputs (e.g. `Atraso fixo`) are suppressed.
            event::listen_with(record_key_event)
        } else if self.screen == Screen::KeyBindings
            && self.key_bindings.is_capturing()
            && !self.is_modal_open()
        {
            event::listen_with(capture_key_event)
        } else {
            event::listen_with(shortcut_key_event)
        };

        let close_sub = window::close_requests().map(Message::WindowCloseRequested);

        Subscription::batch([hw_sub, key_sub, close_sub])
    }

    pub fn view(&self) -> Element<'_, Message> {
        let s = Strings::for_locale(self.locale);

        let sidebar = self.view_sidebar(s);
        let stage = self.view_stage_column(s);
        let inspector = self.view_inspector(s);

        let layout = row![sidebar, stage, inspector]
            .spacing(14)
            .width(Fill)
            .height(Fill);

        let base: Element<'_, Message> = container(layout)
            .padding(14)
            .width(Fill)
            .height(Fill)
            .style(theme::shell_container)
            .into();

        match &self.active_modal {
            Some(ActiveModal::ZeroFnApply(_)) => stack![base, opaque(self.view_zero_fn_modal(s))]
                .width(Fill)
                .height(Fill)
                .into(),
            Some(ActiveModal::DirtyProfileSwitch(_)) => {
                stack![base, opaque(self.view_profile_switch_modal(s))]
                    .width(Fill)
                    .height(Fill)
                    .into()
            }
            Some(ActiveModal::DirtyProfileExport(_)) => stack![
                base,
                opaque(confirm_modal(
                    s.modal_dirty_export_title,
                    s.modal_dirty_export_body.to_string(),
                    vec![
                        modal_button(
                            s.modal_cancel,
                            ModalButtonKind::Secondary,
                            Message::CancelModal,
                        ),
                        modal_button(
                            s.modal_dirty_export_save,
                            ModalButtonKind::Primary,
                            Message::ConfirmExportSave,
                        ),
                    ],
                ))
            ]
            .width(Fill)
            .height(Fill)
            .into(),
            Some(ActiveModal::DirtyWindowClose(_)) => {
                stack![base, opaque(self.view_window_close_modal(s))]
                    .width(Fill)
                    .height(Fill)
                    .into()
            }
            Some(ActiveModal::DirtyMacroSwitch(_)) => {
                stack![base, opaque(self.view_macro_switch_modal(s))]
                    .width(Fill)
                    .height(Fill)
                    .into()
            }
            Some(ActiveModal::DeleteReferencedMacro {
                name,
                affected_profiles,
                ..
            }) => stack![
                base,
                opaque(confirm_modal(
                    s.modal_delete_macro_title,
                    s.modal_delete_macro_body(name, affected_profiles),
                    vec![
                        modal_button(
                            s.modal_cancel,
                            ModalButtonKind::Secondary,
                            Message::CancelModal,
                        ),
                        modal_button(
                            s.modal_delete_macro_confirm,
                            ModalButtonKind::Danger,
                            Message::ConfirmDeleteMacro,
                        ),
                    ],
                ))
            ]
            .width(Fill)
            .height(Fill)
            .into(),
            Some(ActiveModal::FactoryReset) => stack![
                base,
                opaque(confirm_modal(
                    s.modal_factory_reset_title,
                    s.modal_factory_reset_body.to_string(),
                    vec![
                        modal_button(
                            s.modal_cancel,
                            ModalButtonKind::Secondary,
                            Message::CancelModal,
                        ),
                        modal_button(
                            s.modal_factory_reset_confirm,
                            ModalButtonKind::Danger,
                            Message::ConfirmFactoryReset,
                        ),
                    ],
                ))
            ]
            .width(Fill)
            .height(Fill)
            .into(),
            None => base,
        }
    }

    fn view_profile_switch_modal(&self, s: Strings) -> Element<'_, Message> {
        dirty_choice_modal(
            s.modal_dirty_profile_title,
            s.modal_dirty_profile_body,
            s.modal_cancel,
            (
                s.modal_dirty_profile_discard,
                Message::ConfirmProfileSwitchDiscard,
            ),
            (
                s.modal_dirty_profile_save,
                Message::ConfirmProfileSwitchSave,
            ),
        )
    }

    fn view_window_close_modal(&self, s: Strings) -> Element<'_, Message> {
        dirty_choice_modal(
            s.modal_dirty_close_title,
            s.modal_dirty_close_body,
            s.modal_cancel,
            (s.modal_dirty_close_discard, Message::ConfirmCloseDiscard),
            (s.modal_dirty_close_save, Message::ConfirmCloseSave),
        )
    }

    fn view_macro_switch_modal(&self, s: Strings) -> Element<'_, Message> {
        dirty_choice_modal(
            s.modal_dirty_macro_title,
            s.modal_dirty_macro_body,
            s.modal_cancel,
            (
                s.modal_dirty_macro_discard,
                Message::ConfirmMacroSwitchDiscard,
            ),
            (s.modal_dirty_macro_save, Message::ConfirmMacroSwitchSave),
        )
    }

    fn view_zero_fn_modal(&self, s: Strings) -> Element<'_, Message> {
        confirm_modal(
            s.modal_zero_fn_title,
            s.modal_zero_fn_body.to_string(),
            vec![
                modal_button(
                    s.modal_cancel,
                    ModalButtonKind::Secondary,
                    Message::CancelModal,
                ),
                modal_button(
                    s.modal_zero_fn_confirm,
                    ModalButtonKind::Danger,
                    Message::ConfirmZeroFnApply,
                ),
            ],
        )
    }

    fn view_sidebar(&self, s: Strings) -> Element<'_, Message> {
        let brand = column![
            text("Husky Hailstorm")
                .size(16)
                .font(FONT_UI_SEMIBOLD)
                .color(AG_TEXT),
            text(format!("v{APP_VERSION}"))
                .size(11)
                .font(FONT_MONO)
                .color(AG_TEXT_MUTED),
        ]
        .spacing(2);

        let nav_items = [
            (Screen::Lighting, s.nav_lighting),
            (Screen::PerKeyRgb, s.nav_per_key),
            (Screen::KeyBindings, s.nav_key_bindings),
            (Screen::Macros, s.nav_macros),
            (Screen::Settings, s.nav_settings),
        ];

        let mut nav_col = column![].spacing(4);
        for (screen, label) in nav_items {
            let active = self.screen == screen;
            let mut btn =
                button(
                    text(label)
                        .size(13)
                        .font(if active { FONT_UI_MEDIUM } else { FONT_UI }),
                )
                .width(Fill)
                .padding(Padding::from([9, 12]))
                .style(theme::nav_button(active));
            if !self.is_hardware_busy() {
                btn = btn.on_press(Message::SelectScreen(screen));
            }
            nav_col = nav_col.push(btn);
        }

        let divider = container(space::horizontal())
            .width(Fill)
            .height(1)
            .style(theme::divider_rule);

        let profiles_section = profiles::view_profiles_section(
            &self.profiles_ui,
            profiles::ProfilesSectionParams {
                profiles: self.store.profiles(),
                active_id: self.draft.working().id,
                active_dirty: self.draft.is_dirty(),
                synced_profile_id: self.synced_profile_id(),
                locked: self.is_hardware_busy(),
                dialog_open: self.pending_file_dialog,
                strings: s,
            },
        )
        .map(Message::Profile);

        container(
            column![brand, nav_col, divider, profiles_section]
                .spacing(16)
                .height(Fill),
        )
        .width(Length::Fixed(240.0))
        .height(Fill)
        .padding(Padding::from([10, 6]))
        .into()
    }

    fn view_stage_column(&self, s: Strings) -> Element<'_, Message> {
        let pill_kind = status_pill(&self.connection, self.sync_state);
        let (pill_color, pill_label) = pill_kind.color_and_label(s);

        let status_pill_content = container(
            row![
                text("●").size(10).color(pill_color),
                text(pill_label)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(AG_TEXT),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([6, 12]))
        .style(theme::pill_container);

        let status_pill_el: Element<'_, Message> = if pill_kind == StatusPillKind::PermissionDenied
            && !self.is_ui_locked()
            && self.screen != Screen::Settings
        {
            button(status_pill_content)
                .padding(0)
                .style(button::text)
                .on_press(Message::SelectScreen(Screen::Settings))
                .into()
        } else {
            status_pill_content.into()
        };

        let header_pill_text = s.header_pill(&self.draft.working().name, self.draft.is_dirty());
        let hardware_pill = container(
            text(header_pill_text)
                .size(12)
                .font(FONT_MONO)
                .color(AG_TEXT_MUTED),
        )
        .padding(Padding::from([6, 12]))
        .style(theme::pill_container);

        let top_bar = row![status_pill_el, space::horizontal(), hardware_pill]
            .align_y(Alignment::Center)
            .width(Fill);

        let mut stage_col = column![top_bar].spacing(12).width(Fill).height(Fill);

        // Shared inline stage banner slot (collapsed when empty; non-blocking)
        if let HardwareConnection::PermissionDenied(diag) = &self.connection {
            let copy_label = if self.udev_command_copied {
                s.udev_copied
            } else {
                s.udev_copy_command
            };
            let mut copy_btn = button(text(copy_label).size(11).font(FONT_UI_MEDIUM))
                .padding(Padding::from([5, 10]))
                .style(theme::secondary_button(true));
            copy_btn = copy_btn.on_press(Message::CopyUdevCommand);

            let mut recheck_btn = button(text(s.udev_recheck).size(11).font(FONT_UI_MEDIUM))
                .padding(Padding::from([5, 10]))
                .style(theme::secondary_button(!self.is_hardware_busy()));
            if !self.is_hardware_busy() {
                recheck_btn = recheck_btn.on_press(Message::RecheckHardware);
            }

            let banner = container(
                column![
                    row![
                        text(format!("{} {}", s.udev_banner_prefix, diag.device_path))
                            .size(12)
                            .font(FONT_UI_MEDIUM)
                            .color(STATUS_ERROR),
                        space::horizontal(),
                        copy_btn,
                        recheck_btn,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .width(Fill),
                    text(diag.setup_command())
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT_MUTED),
                ]
                .spacing(6)
                .width(Fill),
            )
            .width(Fill)
            .padding(Padding::from([10, 12]))
            .style(theme::error_banner_container);
            stage_col = stage_col.push(banner);
        }

        if let Some(err) = &self.hardware_error {
            let mut retry_btn = button(text(s.action_retry).size(11).font(FONT_UI_MEDIUM))
                .padding(Padding::from([5, 10]))
                .style(theme::secondary_button(!self.is_hardware_busy()));
            if !self.is_hardware_busy() {
                retry_btn = retry_btn.on_press(Message::RetryApply);
            }
            let prefix = match err.op {
                FailedHardwareOp::FactoryReset => s.factory_reset_failed_prefix,
                FailedHardwareOp::ApplyProfile => s.apply_failed_prefix,
            };

            let banner = container(
                row![
                    text(format!("{prefix} {}", err.message))
                        .size(12)
                        .color(STATUS_ERROR),
                    space::horizontal(),
                    retry_btn,
                    button(text(s.dismiss).size(11))
                        .padding(Padding::from([5, 10]))
                        .style(theme::secondary_button(true))
                        .on_press(Message::DismissBanner),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding(Padding::from([8, 12]))
            .style(theme::error_banner_container);
            stage_col = stage_col.push(banner);
        }

        if let Some(err) = &self.storage_error {
            let banner = container(
                row![
                    text(err).size(12).color(STATUS_ERROR),
                    space::horizontal(),
                    button(text(s.dismiss).size(11))
                        .padding(Padding::from([5, 10]))
                        .style(theme::secondary_button(true))
                        .on_press(Message::DismissBanner),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Fill)
            .padding(Padding::from([8, 12]))
            .style(theme::error_banner_container);
            stage_col = stage_col.push(banner);
        }

        if let Some(feedback) = &self.bundle_feedback {
            stage_col = stage_col.push(view_bundle_feedback_banner(feedback, s));
        }

        if !self.storage_warnings.is_empty() {
            let mut lines = column![
                row![
                    text(s.storage_warnings_header)
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(STATUS_WARN),
                    space::horizontal(),
                    button(text(s.dismiss).size(11))
                        .padding(Padding::from([4, 9]))
                        .style(theme::secondary_button(true))
                        .on_press(Message::DismissStorageWarnings),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
            ]
            .spacing(4)
            .width(Fill);

            for warning in &self.storage_warnings {
                lines = lines.push(
                    text(s.storage_warning(warning))
                        .size(11)
                        .font(FONT_UI)
                        .color(AG_TEXT_MUTED),
                );
            }

            let banner = container(lines)
                .width(Fill)
                .padding(Padding::from([8, 12]))
                .style(theme::warning_banner_container);
            stage_col = stage_col.push(banner);
        }

        let is_per_key = self.screen == Screen::PerKeyRgb;
        let lighting = &self.draft.working().lighting;

        if is_per_key && lighting.effect != LightingEffect::Custom {
            let mut activate_btn = button(
                text(s.per_key_banner_activate)
                    .size(11)
                    .font(FONT_UI_MEDIUM),
            )
            .padding(Padding::from([5, 10]))
            .style(theme::secondary_button(!self.applying));
            if !self.applying {
                activate_btn = activate_btn.on_press(Message::ActivateCustomEffect);
            }

            let passive_banner = container(
                row![
                    text(s.per_key_passive_banner(lighting.effect))
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(STATUS_WARN),
                    space::horizontal(),
                    activate_btn,
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .width(Fill)
            .padding(Padding::from([8, 12]))
            .style(theme::warn_banner_container);
            stage_col = stage_col.push(passive_banner);
        }

        if self.screen == Screen::Macros
            && self.macros.is_picking_trigger_key()
            && let Some(working) = self.macros.working()
        {
            let prompt = container(
                text(s.macro_pick_key_prompt(&working.name, self.macros.target_layer()))
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(STATUS_WARN),
            )
            .width(Fill)
            .padding(Padding::from([8, 12]))
            .style(theme::warn_banner_container);
            stage_col = stage_col.push(prompt);
        }

        // Photo-overlay keyboard stage (WGSL shader + automatic tiny-skia CPU fallback)
        let stage_blocked = self.is_hardware_busy() || self.is_modal_open();
        let ((colors, brightness), stage_mode, hovered, selected) = if is_per_key {
            let mode = if stage_blocked {
                StageInteractionMode::Passive
            } else if self.per_key.tool == PerKeyTool::Eyedropper {
                StageInteractionMode::Eyedropper
            } else {
                StageInteractionMode::PaintDrag
            };
            (
                per_key_preview_colors(lighting),
                mode,
                if stage_blocked {
                    None
                } else {
                    self.stage_hovered
                },
                self.stage_selection.keys(),
            )
        } else if self.screen == Screen::KeyBindings {
            // Neutral white keyboard photo maximizes Variant A badge contrast (ui-spec.md §5 Screen 3)
            let mode = if stage_blocked {
                StageInteractionMode::Passive
            } else {
                StageInteractionMode::Select
            };
            (
                ([None; PHYSICAL_KEY_COUNT], 0.0),
                mode,
                if stage_blocked {
                    None
                } else {
                    self.key_bindings.hovered_key()
                },
                &self.key_bindings_selected,
            )
        } else if self.screen == Screen::Macros {
            // Neutral white photo highlighting Macro-bound keys (ui-spec.md §5 Screen 4)
            let picking = !stage_blocked && self.macros.is_picking_trigger_key();
            (
                ([None; PHYSICAL_KEY_COUNT], 0.0),
                if picking {
                    StageInteractionMode::Select
                } else {
                    StageInteractionMode::Passive
                },
                if picking {
                    self.macros.hovered_key()
                } else {
                    None
                },
                empty_selection_keys(),
            )
        } else {
            let mode = if !stage_blocked
                && self.screen == Screen::Lighting
                && lighting.effect == LightingEffect::Custom
            {
                StageInteractionMode::ClickToEdit
            } else {
                StageInteractionMode::Passive
            };
            (preview_colors(lighting), mode, None, empty_selection_keys())
        };

        let mut stage_layers = stack![
            shader_widget(StageShaderProgram { colors, brightness })
                .width(Fill)
                .height(Fill),
            Element::from(
                Canvas::new(StageCanvas {
                    photo_handle: &self.photo_handle,
                    colors,
                    brightness,
                    mode: stage_mode,
                    hovered,
                    selected,
                    overlays: &self.stage_overlays,
                })
                .width(Fill)
                .height(Fill),
            )
            .map(Message::StageEvent),
        ]
        .width(Fill)
        .height(Fill);

        if is_per_key && !lighting.is_led_on() {
            let leds_off_chip = container(
                container(
                    row![
                        text("●").size(9).color(STATUS_WARN),
                        text(s.per_key_leds_off_indicator)
                            .size(11)
                            .font(FONT_MONO)
                            .color(AG_TEXT_MUTED),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([4, 10]))
                .style(theme::pill_container),
            )
            .width(Fill)
            .height(Fill)
            .padding(Padding::from([8, 8]))
            .align_x(Alignment::End)
            .align_y(Alignment::Start);

            stage_layers = stage_layers.push(leds_off_chip);
        }

        stage_col = stage_col.push(
            container(stage_layers)
                .id(Id::new(STAGE_CANVAS_ID))
                .width(Fill)
                .height(Fill),
        );
        stage_col = stage_col.push(self.view_telemetry_cards(s));

        container(stage_col)
            .width(Fill)
            .height(Fill)
            .padding(16)
            .style(theme::stage_panel)
            .into()
    }

    fn view_telemetry_cards(&self, s: Strings) -> Element<'_, Message> {
        if self.screen == Screen::Settings {
            return settings::view_telemetry_cards(
                s,
                &self.connection,
                self.renderer_backend,
                self.store.state().live_preview_enabled,
            );
        }

        if self.screen == Screen::PerKeyRgb {
            return per_key::view_telemetry(
                &self.draft.working().lighting,
                &self.per_key,
                &self.stage_selection,
                s,
            );
        }

        if self.screen == Screen::KeyBindings {
            let layers = &self.draft.working().layers;
            let active_layer = self.key_bindings.active_layer();
            let layer_val = match active_layer {
                Layer::Base => s.kb_layer_base_short.to_string(),
                Layer::Fn => s.kb_layer_fn_short.to_string(),
            };
            let key = self.key_bindings.selected_key();
            let meta = key.meta();
            let selected_val = format!("{} · R{}C{}", meta.label, meta.row, meta.col);
            let binding = layers.binding(active_layer, key);
            let target_val = binding_summary(key, active_layer, &binding, self.store.macros(), s);
            let changes_val = format!(
                "{} {} · {}/{MAX_MACRO_SLOTS} macros",
                layers.custom_binding_count(),
                s.keys_unit,
                layers.used_macro_slot_count()
            );

            return row![
                telemetry_card(s.card_active_layer, layer_val),
                telemetry_card(s.card_selected_key, selected_val),
                telemetry_card(s.card_target_action, target_val),
                telemetry_card(s.card_changes, changes_val),
            ]
            .spacing(10)
            .width(Fill)
            .into();
        }

        if self.screen == Screen::Macros {
            let layers = &self.draft.working().layers;
            let working = self.macros.working();
            let name_val = working.map_or_else(|| "—".to_string(), |w| w.name.clone());
            let triggers_val = format_triggers_summary(layers, self.macros.selected_id(), s);
            let events_val = working.map_or_else(
                || "—".to_string(),
                |w| format!("{} / {MAX_MACRO_EVENTS}", w.events.len()),
            );
            let slots_val = format!("{} / {MAX_MACRO_SLOTS}", layers.used_macro_slot_count());
            return row![
                telemetry_card(s.card_active_macro, name_val),
                telemetry_card(s.card_triggers, triggers_val),
                telemetry_card(s.card_events, events_val),
                telemetry_card(s.card_profile_slots, slots_val),
            ]
            .spacing(10)
            .width(Fill)
            .into();
        }

        let lighting = &self.draft.working().lighting;
        let effect_val = s.effect_name(lighting.effect).to_string();
        let color_val = if lighting.effect == LightingEffect::Custom {
            s.card_color_per_key.to_string()
        } else if lighting.effective_colourful() {
            s.color_mode_rainbow.to_string()
        } else {
            lighting.color.to_hex()
        };
        let bright_val = s.brightness_value(lighting.brightness);
        let speed_val = s.speed_value(lighting.effect, lighting.speed);

        row![
            telemetry_card(s.card_active_effect, effect_val),
            telemetry_card(s.card_color, color_val),
            telemetry_card(s.card_brightness, bright_val),
            telemetry_card(s.card_speed, speed_val),
        ]
        .spacing(10)
        .width(Fill)
        .into()
    }

    fn view_inspector_footer(&self, s: Strings) -> Element<'_, Message> {
        let locked = self.is_hardware_busy();
        let dirty = self.draft.is_dirty() || self.is_macro_dirty();
        let can_discard = dirty && !locked;
        let can_save = dirty && !locked;
        let can_apply = self.can_apply();

        let mut discard_btn = button(text(s.action_discard).size(12).font(FONT_UI_MEDIUM))
            .padding(Padding::from([9, 12]))
            .style(theme::secondary_button(can_discard));
        if can_discard {
            discard_btn = discard_btn.on_press(Message::DiscardDraft);
        }

        let mut save_btn = button(text(s.action_save).size(12).font(FONT_UI_MEDIUM))
            .padding(Padding::from([9, 12]))
            .style(theme::secondary_button(can_save));
        if can_save {
            save_btn = save_btn.on_press(Message::SaveDraft);
        }

        let apply_label = if self.applying {
            s.action_applying
        } else {
            s.action_apply
        };
        let mut apply_btn = button(text(apply_label).size(12).font(FONT_UI_SEMIBOLD))
            .width(Fill)
            .padding(Padding::from([9, 14]))
            .style(theme::primary_button(can_apply));
        if can_apply {
            apply_btn = apply_btn.on_press(Message::ApplyToKeyboard);
        }

        row![discard_btn, save_btn, apply_btn]
            .spacing(8)
            .width(Fill)
            .into()
    }

    fn view_inspector(&self, s: Strings) -> Element<'_, Message> {
        if self.screen == Screen::Settings {
            return settings::view_inspector(
                s,
                SettingsViewData {
                    connection: &self.connection,
                    sync_state: self.sync_state,
                    locale: self.locale,
                    live_preview_enabled: self.store.state().live_preview_enabled,
                    config_dir: self.store.root().display().to_string(),
                    last_applied_summary: self.last_applied_summary(),
                    renderer_backend: self.renderer_backend,
                    locked: self.is_hardware_busy(),
                    factory_resetting: self.factory_resetting,
                    can_factory_reset: self.can_apply(),
                    udev_command_copied: self.udev_command_copied,
                    udev_command_expanded: self.udev_command_expanded,
                    config_path_copied: self.config_path_copied,
                },
            );
        }

        if self.screen == Screen::PerKeyRgb {
            return per_key::view_inspector(
                &self.draft.working().lighting,
                &self.per_key,
                &self.stage_selection,
                self.applying,
                s,
                self.view_inspector_footer(s),
            );
        }

        if self.screen == Screen::KeyBindings {
            let (header, body) = key_bindings::view_inspector(
                &self.key_bindings,
                &self.draft.working().layers,
                self.store.macros(),
                s,
                self.applying,
            );
            let footer = self.view_inspector_footer(s);
            let inspector_col = column![
                header.map(Message::KeyBindings),
                scrollable(body.map(Message::KeyBindings)).height(Fill),
                container(space::horizontal())
                    .width(Fill)
                    .height(1)
                    .style(theme::divider_rule),
                footer,
            ]
            .spacing(14)
            .height(Fill);

            return container(inspector_col)
                .width(Length::Fixed(376.0))
                .height(Fill)
                .padding(20)
                .style(theme::inspector_panel)
                .into();
        }

        if self.screen == Screen::Macros {
            let (header, body) = macros::view_inspector(
                &self.macros,
                self.store.macros(),
                &self.draft.working().layers,
                s,
                self.applying,
            );
            let footer = self.view_inspector_footer(s);
            let inspector_col = column![
                header.map(Message::Macros),
                scrollable(body.map(Message::Macros)).height(Fill),
                container(space::horizontal())
                    .width(Fill)
                    .height(1)
                    .style(theme::divider_rule),
                footer,
            ]
            .spacing(14)
            .height(Fill);

            return container(inspector_col)
                .width(Length::Fixed(376.0))
                .height(Fill)
                .padding(20)
                .style(theme::inspector_panel)
                .into();
        }

        if self.screen != Screen::Lighting {
            let title = match self.screen {
                Screen::Lighting => s.nav_lighting,
                Screen::PerKeyRgb => s.nav_per_key,
                Screen::KeyBindings => s.nav_key_bindings,
                Screen::Macros => s.nav_macros,
                Screen::Settings => s.nav_settings,
            };
            let placeholder = column![
                text(title).size(16).font(FONT_UI_SEMIBOLD).color(AG_TEXT),
                text(s.placeholder_coming_soon)
                    .size(13)
                    .color(AG_TEXT_MUTED),
            ]
            .spacing(12);
            return container(placeholder)
                .width(Length::Fixed(376.0))
                .height(Fill)
                .padding(20)
                .style(theme::inspector_panel)
                .into();
        }

        let lighting = &self.draft.working().lighting;
        let locked = self.is_hardware_busy();

        // 1. Header + global LED power switch (mapped to bright = 0)
        let mut power_toggle = toggler(lighting.is_led_on())
            .size(20)
            .style(theme::pill_toggler);
        if !locked {
            power_toggle = power_toggle.on_toggle(Message::ToggleLedPower);
        }

        let header = row![
            text(s.global_lighting_title)
                .size(16)
                .font(FONT_UI_SEMIBOLD)
                .color(AG_TEXT),
            space::horizontal(),
            power_toggle,
        ]
        .align_y(Alignment::Center)
        .width(Fill);

        // 2. 15 verified Lighting Effects in compact 2-column grid
        let effects_header = row![
            text(s.lighting_effect_label)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(AG_TEXT_MUTED),
            space::horizontal(),
            text(s.modes_count)
                .size(11)
                .font(FONT_MONO)
                .color(AG_TEXT_MUTED),
        ]
        .width(Fill);

        let mut effects_grid = column![].spacing(6).width(Fill);
        for pair in LightingEffect::ALL.chunks(2) {
            let mut row_el = row![].spacing(6).width(Fill);
            for &effect in pair {
                let selected = lighting.effect == effect;
                let mut tile = button(text(s.effect_name(effect)).size(12).font(if selected {
                    FONT_UI_MEDIUM
                } else {
                    FONT_UI
                }))
                .width(Fill)
                .padding(Padding::from([8, 10]))
                .style(theme::effect_tile_button(selected, locked));
                if !locked {
                    tile = tile.on_press(Message::SelectEffect(effect));
                }
                row_el = row_el.push(tile);
            }
            if pair.len() == 1 {
                row_el = row_el.push(space::horizontal().width(Fill));
            }
            effects_grid = effects_grid.push(row_el);
        }

        let mut body = column![effects_header, effects_grid]
            .spacing(12)
            .width(Fill);

        if lighting.effect == LightingEffect::Custom {
            let mut edit_keys_btn = button(text(s.edit_keys_cta).size(12).font(FONT_UI_MEDIUM))
                .width(Fill)
                .padding(Padding::from([8, 12]))
                .style(theme::secondary_button(!locked));
            if !locked {
                edit_keys_btn = edit_keys_btn.on_press(Message::SelectScreen(Screen::PerKeyRgb));
            }
            body = body.push(edit_keys_btn);
        }

        // 3. Color Mode (Cor Fixa / Arco-íris) — hidden on Static (0) and Custom (10)
        if lighting.effect.supports_color_mode() {
            let fixed_sel = lighting.color_mode == ColorMode::Fixed;
            let rainbow_sel = lighting.color_mode == ColorMode::Rainbow;

            let mut fixed_btn = button(text(s.color_mode_fixed).size(12).font(FONT_UI_MEDIUM))
                .width(Fill)
                .padding(Padding::from([8, 10]))
                .style(theme::segmented_button(fixed_sel, locked));
            let mut rainbow_btn = button(text(s.color_mode_rainbow).size(12).font(FONT_UI_MEDIUM))
                .width(Fill)
                .padding(Padding::from([8, 10]))
                .style(theme::segmented_button(rainbow_sel, locked));

            if !locked {
                fixed_btn = fixed_btn.on_press(Message::SelectColorMode(ColorMode::Fixed));
                rainbow_btn = rainbow_btn.on_press(Message::SelectColorMode(ColorMode::Rainbow));
            }

            body = body.push(
                column![
                    text(s.color_mode_label)
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(AG_TEXT_MUTED),
                    row![fixed_btn, rainbow_btn].spacing(6).width(Fill),
                ]
                .spacing(6)
                .width(Fill),
            );
        }

        // 4. Base Color & collapsible inline HSV/Hex picker + 6 curated preset swatches
        if lighting.effect.supports_fixed_color() && !lighting.effective_colourful() {
            let picker = color_picker::view(
                &self.lighting_color_picker,
                lighting.color,
                ColorPickerLabels {
                    edit: s.color_picker_edit,
                    hide: s.color_picker_hide,
                    hex_placeholder: "#RRGGBB",
                },
                locked,
            )
            .map(Message::ColorPicker);

            body = body.push(
                column![
                    text(s.base_color_label)
                        .size(12)
                        .font(FONT_UI_MEDIUM)
                        .color(AG_TEXT_MUTED),
                    picker,
                ]
                .spacing(8)
                .width(Fill),
            );
        }

        // 5. Discrete Brightness (0..=4) slider
        let bright_row = row![
            text(s.brightness_label)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(AG_TEXT_MUTED),
            space::horizontal(),
            text(s.brightness_value(lighting.brightness))
                .size(12)
                .font(FONT_MONO)
                .color(AG_TEXT),
        ]
        .width(Fill);

        let bright_slider = slider(0..=MAX_BRIGHTNESS, lighting.brightness, move |v| {
            if locked {
                Message::SetBrightness(lighting.brightness)
            } else {
                Message::SetBrightness(v)
            }
        })
        .step(1u8)
        .style(theme::discrete_slider)
        .width(Fill);

        body = body.push(column![bright_row, bright_slider].spacing(6).width(Fill));

        // 6. Discrete Speed (0..=4) slider — hidden on Static (0) and Custom (10)
        if lighting.effect.supports_speed() {
            let speed_row = row![
                text(s.speed_label)
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                text(s.speed_value(lighting.effect, lighting.speed))
                    .size(12)
                    .font(FONT_MONO)
                    .color(AG_TEXT),
            ]
            .width(Fill);

            let speed_slider = slider(0..=MAX_SPEED, lighting.speed, move |v| {
                if locked {
                    Message::SetSpeed(lighting.speed)
                } else {
                    Message::SetSpeed(v)
                }
            })
            .step(1u8)
            .style(theme::discrete_slider)
            .width(Fill);

            body = body.push(column![speed_row, speed_slider].spacing(6).width(Fill));
        }

        // 7. Pinned 3-action footer (Descartar / Salvar / Aplicar no Teclado)
        let footer = self.view_inspector_footer(s);

        let inspector_col = column![
            header,
            scrollable(body).height(Fill),
            container(space::horizontal())
                .width(Fill)
                .height(1)
                .style(theme::divider_rule),
            footer,
        ]
        .spacing(14)
        .height(Fill);

        container(inspector_col)
            .width(Length::Fixed(376.0))
            .height(Fill)
            .padding(20)
            .style(theme::inspector_panel)
            .into()
    }
}

fn is_color_picker_drag(ev: &ColorPickerEvent) -> bool {
    matches!(
        ev,
        ColorPickerEvent::SetSv { .. } | ColorPickerEvent::SetHue(_)
    )
}

fn color_picker_preview_mode(ev: &ColorPickerEvent) -> PreviewMode {
    match ev {
        ColorPickerEvent::SetSv { .. } | ColorPickerEvent::SetHue(_) => PreviewMode::Debounced,
        ColorPickerEvent::ToggleExpanded
        | ColorPickerEvent::DragEnded
        | ColorPickerEvent::HexChanged(_)
        | ColorPickerEvent::SelectPreset(_) => PreviewMode::Immediate,
    }
}

fn view_bundle_feedback_banner<'a>(
    feedback: &'a BundleFeedback,
    s: Strings,
) -> Element<'a, Message> {
    let dismiss_btn = || {
        button(text(s.dismiss).size(11))
            .padding(Padding::from([4, 9]))
            .style(theme::secondary_button(true))
            .on_press(Message::DismissBundleFeedback)
    };
    let single_line = |msg: String, color, style: fn(&Theme) -> container::Style| {
        container(
            row![
                text(msg).size(12).font(FONT_UI_MEDIUM).color(color),
                space::horizontal(),
                dismiss_btn(),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill),
        )
        .width(Fill)
        .padding(Padding::from([8, 12]))
        .style(style)
        .into()
    };

    match feedback {
        BundleFeedback::Exported {
            profile_name,
            file_label,
        } => single_line(
            s.bundle_exported_notice(profile_name, file_label),
            STATUS_SYNCED,
            theme::success_banner_container,
        ),
        BundleFeedback::Imported {
            profile_name,
            reused_macros,
            created_macros,
        } => single_line(
            s.bundle_imported_notice(profile_name, *reused_macros, *created_macros),
            STATUS_SYNCED,
            theme::success_banner_container,
        ),
        BundleFeedback::ImportValidationFailed { file_label, issues } => {
            let mut issue_lines = column![].spacing(3).width(Fill);
            for issue in issues {
                issue_lines = issue_lines.push(
                    text(format!("• {issue}"))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT_MUTED),
                );
            }
            let header = row![
                text(s.bundle_import_failed_header(file_label, issues.len()))
                    .size(12)
                    .font(FONT_UI_MEDIUM)
                    .color(STATUS_ERROR),
                space::horizontal(),
                dismiss_btn(),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .width(Fill);

            container(
                column![header, container(scrollable(issue_lines)).max_height(140.0),]
                    .spacing(6)
                    .width(Fill),
            )
            .width(Fill)
            .padding(Padding::from([8, 12]))
            .style(theme::error_banner_container)
            .into()
        }
        BundleFeedback::IoError { action, message } => {
            let prefix = s.bundle_io_error_prefix(*action == BundleAction::Export);
            single_line(
                format!("{prefix} {message}"),
                STATUS_ERROR,
                theme::error_banner_container,
            )
        }
    }
}

fn bundle_file_label(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .map_or_else(|| path.display().to_string(), ToString::to_string)
}

fn empty_selection_keys() -> &'static std::collections::BTreeSet<PhysicalKey> {
    static EMPTY: std::sync::OnceLock<std::collections::BTreeSet<PhysicalKey>> =
        std::sync::OnceLock::new();
    EMPTY.get_or_init(std::collections::BTreeSet::new)
}

pub(crate) fn telemetry_card<'a>(label: &'static str, value: String) -> Element<'a, Message> {
    container(
        column![
            text(label).size(11).font(FONT_UI).color(AG_TEXT_MUTED),
            text(value).size(13).font(FONT_MONO).color(AG_TEXT),
        ]
        .spacing(4),
    )
    .width(Fill)
    .padding(Padding::from([10, 12]))
    .style(theme::card_container)
    .into()
}

#[derive(Clone)]
struct HardwareStreamId(HardwareHandle);

impl std::hash::Hash for HardwareStreamId {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        "hhailstorm-hardware-stream".hash(state);
    }
}

fn hardware_event_stream(
    id: &HardwareStreamId,
) -> std::pin::Pin<Box<dyn iced::futures::Stream<Item = Message> + Send>> {
    let handle = id.0.clone();
    Box::pin(iced::stream::channel(
        32,
        move |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
            use iced::futures::SinkExt;
            if let Some(mut rx) = handle.take_event_receiver() {
                while let Some(event) = rx.recv().await {
                    if output.send(Message::HardwareEvent(event)).await.is_err() {
                        break;
                    }
                }
            }
            std::future::pending::<()>().await;
        },
    ))
}

/// Maps a keyboard window event to an application [`Shortcut`] when uncaptured by a widget.
pub fn shortcut_from_event(event: Event, status: EventStatus) -> Option<Shortcut> {
    if status == EventStatus::Captured {
        return None;
    }
    let Event::Keyboard(kb_event) = event else {
        return None;
    };
    match kb_event {
        keyboard::Event::KeyPressed {
            key,
            modifiers: Modifiers::CTRL,
            repeat: false,
            ..
        } => match key {
            Key::Character(ref c) if c.eq_ignore_ascii_case("s") => Some(Shortcut::Save),
            Key::Named(Named::Enter) => Some(Shortcut::Apply),
            Key::Character(ref c) if c.eq_ignore_ascii_case("z") => Some(Shortcut::Undo),
            Key::Character(ref c) if c.eq_ignore_ascii_case("y") => Some(Shortcut::Redo),
            _ => None,
        },
        keyboard::Event::KeyPressed {
            key: Key::Character(ref c),
            modifiers,
            repeat: false,
            ..
        } if modifiers == (Modifiers::CTRL | Modifiers::SHIFT) && c.eq_ignore_ascii_case("z") => {
            Some(Shortcut::Redo)
        }
        keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            modifiers,
            repeat: false,
            ..
        } if modifiers.is_empty() => Some(Shortcut::Escape),
        _ => None,
    }
}

fn shortcut_key_event(
    event: Event,
    status: EventStatus,
    _window: iced::window::Id,
) -> Option<Message> {
    shortcut_from_event(event, status).map(Message::Shortcut)
}

fn record_key_event(
    event: Event,
    status: EventStatus,
    _window: iced::window::Id,
) -> Option<Message> {
    let Event::Keyboard(kb_event) = event else {
        return None;
    };
    let consumed = status == EventStatus::Captured;
    match kb_event {
        keyboard::Event::KeyPressed {
            key,
            physical_key,
            location,
            repeat: false,
            ..
        } => iced_key_to_hid_usage(physical_key, &key, location).map(|usage| {
            Message::Macros(MacrosEvent::RecordedKey {
                usage,
                pressed: true,
                consumed,
            })
        }),
        keyboard::Event::KeyReleased {
            key,
            physical_key,
            location,
            ..
        } => iced_key_to_hid_usage(physical_key, &key, location).map(|usage| {
            Message::Macros(MacrosEvent::RecordedKey {
                usage,
                pressed: false,
                consumed,
            })
        }),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModalButtonKind {
    Secondary,
    Primary,
    Danger,
}

fn modal_button(
    label: &'static str,
    kind: ModalButtonKind,
    msg: Message,
) -> Element<'static, Message> {
    let font = match kind {
        ModalButtonKind::Secondary => FONT_UI_MEDIUM,
        ModalButtonKind::Primary | ModalButtonKind::Danger => FONT_UI_SEMIBOLD,
    };
    let btn = button(text(label).size(12).font(font))
        .padding(Padding::from([9, 14]))
        .on_press(msg);
    match kind {
        ModalButtonKind::Secondary => btn.style(theme::secondary_button(true)).into(),
        ModalButtonKind::Primary => btn.style(theme::primary_button(true)).into(),
        ModalButtonKind::Danger => btn.style(theme::danger_button(true)).into(),
    }
}

fn dirty_choice_modal<'a>(
    title: &'static str,
    body: &'static str,
    cancel_label: &'static str,
    discard: (&'static str, Message),
    save: (&'static str, Message),
) -> Element<'a, Message> {
    confirm_modal(
        title,
        body.to_string(),
        vec![
            modal_button(
                cancel_label,
                ModalButtonKind::Secondary,
                Message::CancelModal,
            ),
            modal_button(discard.0, ModalButtonKind::Secondary, discard.1),
            modal_button(save.0, ModalButtonKind::Primary, save.1),
        ],
    )
}

fn confirm_modal<'a>(
    title: &'static str,
    body: String,
    buttons: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut actions = row![space::horizontal()]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Fill);
    for b in buttons {
        actions = actions.push(b);
    }
    let modal = container(
        column![
            text(title).size(16).font(FONT_UI_SEMIBOLD).color(AG_TEXT),
            text(body).size(13).font(FONT_UI).color(AG_TEXT_MUTED),
            actions,
        ]
        .spacing(14)
        .width(Length::Fixed(440.0)),
    )
    .padding(22)
    .style(theme::modal_card);

    container(modal)
        .width(Fill)
        .height(Fill)
        .center_x(Fill)
        .center_y(Fill)
        .style(theme::modal_backdrop)
        .into()
}

fn capture_key_event(
    event: Event,
    status: EventStatus,
    _window: iced::window::Id,
) -> Option<Message> {
    if status == EventStatus::Captured {
        return None;
    }
    let Event::Keyboard(kb_event) = event else {
        return None;
    };
    match kb_event {
        keyboard::Event::KeyPressed {
            key: Key::Named(Named::Escape),
            modifiers,
            repeat: false,
            ..
        } if modifiers.is_empty() => Some(Message::Shortcut(Shortcut::Escape)),
        keyboard::Event::KeyPressed {
            key,
            physical_key,
            location,
            repeat: false,
            ..
        } => iced_key_to_hid_usage(physical_key, &key, location)
            .map(|usage| Message::KeyBindings(KeyBindingsEvent::CapturedUsage(usage))),
        _ => None,
    }
}
