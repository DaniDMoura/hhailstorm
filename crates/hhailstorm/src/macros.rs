//! Screen 4 (`Macros`) state, Wayland-safe Macro recorder, Mouse Capture Box,
//! editable event sequence, Playback Mode selector, and stage overlays.
//!
//! Matches `docs/design/ui-spec.md` §5 Screen 4.

use std::time::Instant;

use hhailstorm_core::domain::{
    DEFAULT_FIXED_MACRO_DELAY_MS, KeyBinding, Layer, MAX_MACRO_DELAY_MS, MAX_MACRO_EVENTS,
    MAX_MACRO_SLOTS, MIN_MACRO_REPEAT_COUNT, Macro, MacroError, MacroEvent, MacroInput,
    MacroLibrary, MacroMouseButton, PlaybackMode, ProfileLayers,
};
use hhailstorm_core::hid_keys::{hid_usage_label, search_hid_keys};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};
use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{
    Canvas, Id, button, column, container, row, scrollable, space, text, text_input,
};
use iced::{Alignment, Color, Element, Fill, Length, Padding, Point, Rectangle, Size};
use uuid::Uuid;

use crate::i18n::Strings;
use crate::stage::{BadgeCategory, KeyBadge, KeyOverlay, empty_overlays};
use crate::theme::{
    self, AG_BORDER_STRONG, AG_INPUT, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM,
    FONT_UI_SEMIBOLD, STATUS_ERROR, STATUS_WARN,
};

pub const MACRO_MOUSE_CAPTURE_ID: &str = "macro-mouse-capture-box";
pub const MACRO_RENAME_INPUT_ID: &str = "macro-rename-input";
pub const MACRO_FIXED_DELAY_INPUT_ID: &str = "macro-fixed-delay-input";
pub const MACRO_REPEAT_COUNT_INPUT_ID: &str = "macro-repeat-count-input";
pub const MACRO_ADD_EVENT_SEARCH_ID: &str = "macro-add-event-search";
pub const MACRO_ADD_EVENT_DELAY_ID: &str = "macro-add-event-delay";

/// Delay capture strategy while recording Macro Events.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordingDelayMode {
    RealTiming,
    FixedDelay,
}

/// Target input kind for the inline manual `+ Adicionar evento` composer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddEventKind {
    Key,
    Mouse,
}

/// Pending Macro Library navigation blocked by the dirty-Macro confirmation modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingMacroSwitch {
    CreateNew,
    Select(Uuid),
    Duplicate(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackModeChoice {
    PlayOnce,
    Repeat,
    WhileHeld,
    Toggle,
}

#[derive(Debug, Clone)]
pub enum MacrosEvent {
    NewMacro,
    SelectMacro(Uuid),
    StartRename(Uuid),
    RenameInputChanged(String),
    CommitRename,
    CancelRename,
    DuplicateMacro(Uuid),
    RequestDeleteMacro(Uuid),
    ToggleRecording,
    StopRecording,
    SetDelayMode(RecordingDelayMode),
    FixedDelayChanged(String),
    RecordedKey {
        usage: u8,
        pressed: bool,
    },
    RecordedMouse {
        button: MacroMouseButton,
        pressed: bool,
    },
    SetTargetLayer(Layer),
    TogglePickTriggerKey,
    UnbindTriggerKey(Layer, PhysicalKey),
    EventDelayChanged(usize, String),
    MoveEventUp(usize),
    MoveEventDown(usize),
    DeleteEvent(usize),
    ClearEvents,
    ToggleAddEvent,
    SetAddEventKind(AddEventKind),
    AddEventSearchChanged(String),
    SetAddEventKeyUsage(u8),
    SetAddEventMouseButton(MacroMouseButton),
    SetAddEventPressed(bool),
    AddEventDelayChanged(String),
    ConfirmAddEvent,
    SelectPlaybackMode(PlaybackModeChoice),
    RepeatCountChanged(String),
    StepRepeatCount(i16),
}

/// Cohesive Screen 4 (`Macros`) UI state owned by `App`.
#[derive(Debug, Clone)]
pub struct MacrosState {
    selected_id: Option<Uuid>,
    working: Option<Macro>,
    is_new_unsaved: bool,
    renaming_id: Option<Uuid>,
    rename_buffer: String,
    target_layer: Layer,
    picking_trigger_key: bool,
    recording: bool,
    delay_mode: RecordingDelayMode,
    fixed_delay_ms: u16,
    fixed_delay_input: String,
    last_record_instant: Option<Instant>,
    delay_inputs: Vec<String>,
    repeat_count_input: String,
    add_event_open: bool,
    add_event_kind: AddEventKind,
    add_event_search: String,
    add_event_key_usage: u8,
    add_event_mouse_button: MacroMouseButton,
    add_event_pressed: bool,
    add_event_delay_ms: u16,
    add_event_delay_input: String,
    validation_error: Option<MacroError>,
    hovered_key: Option<PhysicalKey>,
}

impl MacrosState {
    pub fn new(library: &MacroLibrary) -> Self {
        let mut state = Self {
            selected_id: None,
            working: None,
            is_new_unsaved: false,
            renaming_id: None,
            rename_buffer: String::new(),
            target_layer: Layer::Base,
            picking_trigger_key: false,
            recording: false,
            delay_mode: RecordingDelayMode::FixedDelay,
            fixed_delay_ms: DEFAULT_FIXED_MACRO_DELAY_MS,
            fixed_delay_input: DEFAULT_FIXED_MACRO_DELAY_MS.to_string(),
            last_record_instant: None,
            delay_inputs: Vec::new(),
            repeat_count_input: MIN_MACRO_REPEAT_COUNT.to_string(),
            add_event_open: false,
            add_event_kind: AddEventKind::Key,
            add_event_search: String::new(),
            add_event_key_usage: 0x04, // A
            add_event_mouse_button: MacroMouseButton::Left,
            add_event_pressed: true,
            add_event_delay_ms: DEFAULT_FIXED_MACRO_DELAY_MS,
            add_event_delay_input: DEFAULT_FIXED_MACRO_DELAY_MS.to_string(),
            validation_error: None,
            hovered_key: None,
        };
        if let Some(first) = library.ordered().first() {
            state.load_persisted(first);
        }
        state
    }

    pub fn selected_id(&self) -> Option<Uuid> {
        self.selected_id
    }

    pub fn working(&self) -> Option<&Macro> {
        self.working.as_ref()
    }

    pub fn is_new_unsaved(&self) -> bool {
        self.is_new_unsaved
    }

    pub fn is_dirty(&self, library: &MacroLibrary) -> bool {
        let Some(working) = &self.working else {
            return false;
        };
        if self.is_new_unsaved {
            return true;
        }
        library.get(working.id) != Some(working)
    }

    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn delay_mode(&self) -> RecordingDelayMode {
        self.delay_mode
    }

    pub fn fixed_delay_ms(&self) -> u16 {
        self.fixed_delay_ms
    }

    pub fn target_layer(&self) -> Layer {
        self.target_layer
    }

    pub fn is_picking_trigger_key(&self) -> bool {
        self.picking_trigger_key
    }

    pub fn hovered_key(&self) -> Option<PhysicalKey> {
        self.hovered_key
    }

    pub(crate) fn set_hovered_key(&mut self, key: Option<PhysicalKey>) {
        self.hovered_key = key;
    }

    pub fn validation_error(&self) -> Option<&MacroError> {
        self.validation_error.as_ref()
    }

    pub(crate) fn set_validation_error(&mut self, err: Option<MacroError>) {
        self.validation_error = err;
    }

    pub(crate) fn stop_interactive_modes(&mut self) {
        self.recording = false;
        self.last_record_instant = None;
        self.picking_trigger_key = false;
        self.hovered_key = None;
    }

    pub(crate) fn cancel_transient_ui(&mut self) -> bool {
        if self.picking_trigger_key {
            self.picking_trigger_key = false;
            self.hovered_key = None;
            return true;
        }
        if self.renaming_id.take().is_some() {
            self.rename_buffer.clear();
            return true;
        }
        if self.add_event_open {
            self.add_event_open = false;
            return true;
        }
        false
    }

    pub(crate) fn load_persisted(&mut self, macro_def: &Macro) {
        self.stop_interactive_modes();
        self.selected_id = Some(macro_def.id);
        self.working = Some(macro_def.clone());
        self.is_new_unsaved = false;
        self.renaming_id = None;
        self.rename_buffer.clear();
        self.add_event_open = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
    }

    pub(crate) fn create_new_draft(&mut self, library: &MacroLibrary) -> Uuid {
        self.stop_interactive_modes();
        let name = next_default_macro_name(library);
        let id = Uuid::new_v4();
        let draft = Macro {
            id,
            name,
            playback_mode: PlaybackMode::PlayOnce,
            events: Vec::new(),
        };
        self.selected_id = Some(id);
        self.working = Some(draft);
        self.is_new_unsaved = true;
        self.renaming_id = None;
        self.rename_buffer.clear();
        self.add_event_open = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
        id
    }

    pub(crate) fn mark_saved(&mut self, saved: &Macro) {
        self.selected_id = Some(saved.id);
        self.working = Some(saved.clone());
        self.is_new_unsaved = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
    }

    /// Reverts the working Macro to the persisted copy (or drops an unsaved `+ Nova` Macro).
    /// Returns the discarded unsaved new Macro's UUID if one was dropped.
    pub(crate) fn discard_working(&mut self, library: &MacroLibrary) -> Option<Uuid> {
        self.stop_interactive_modes();
        self.renaming_id = None;
        self.rename_buffer.clear();
        self.add_event_open = false;
        self.validation_error = None;

        if self.is_new_unsaved {
            let discarded_id = self.selected_id;
            self.select_first_or_clear(library);
            return discarded_id;
        }

        if let Some(id) = self.selected_id {
            if let Some(persisted) = library.get(id) {
                self.load_persisted(persisted);
            } else {
                self.select_first_or_clear(library);
            }
        }
        None
    }

    pub(crate) fn select_first_or_clear(&mut self, library: &MacroLibrary) {
        self.stop_interactive_modes();
        self.renaming_id = None;
        self.rename_buffer.clear();
        self.add_event_open = false;
        self.validation_error = None;

        if let Some(first) = library.ordered().first() {
            self.load_persisted(first);
        } else {
            self.selected_id = None;
            self.working = None;
            self.is_new_unsaved = false;
            self.delay_inputs.clear();
        }
    }

    pub(crate) fn sync_inputs_from_working(&mut self) {
        let Some(working) = &self.working else {
            self.delay_inputs.clear();
            return;
        };
        self.delay_inputs = working
            .events
            .iter()
            .map(|e| e.delay_ms.to_string())
            .collect();
        if let PlaybackMode::Repeat { count } = working.playback_mode {
            self.repeat_count_input = count.to_string();
        }
    }

    pub(crate) fn start_rename(&mut self, id: Uuid, current_name: &str) {
        self.renaming_id = Some(id);
        self.rename_buffer = current_name.to_string();
    }

    pub(crate) fn set_rename_buffer(&mut self, val: String) {
        self.rename_buffer = val;
    }

    pub(crate) fn take_rename(&mut self) -> Option<(Uuid, String)> {
        let id = self.renaming_id.take()?;
        let name = std::mem::take(&mut self.rename_buffer);
        Some((id, name))
    }

    pub(crate) fn cancel_rename(&mut self) {
        self.renaming_id = None;
        self.rename_buffer.clear();
    }

    pub(crate) fn apply_working_rename(&mut self, new_name: String) {
        if let Some(w) = &mut self.working {
            w.name = new_name;
            self.validation_error = None;
        }
    }

    pub(crate) fn toggle_recording(&mut self, library: &MacroLibrary) {
        if self.recording {
            self.recording = false;
            self.last_record_instant = None;
            return;
        }
        if self.working.is_none() {
            self.create_new_draft(library);
        }
        if let Some(w) = &self.working
            && w.events.len() < MAX_MACRO_EVENTS
        {
            self.picking_trigger_key = false;
            self.hovered_key = None;
            self.add_event_open = false;
            self.recording = true;
            self.last_record_instant = None;
            self.validation_error = None;
        }
    }

    pub(crate) fn stop_recording(&mut self) {
        self.recording = false;
        self.last_record_instant = None;
    }

    pub(crate) fn set_delay_mode(&mut self, mode: RecordingDelayMode) {
        self.delay_mode = mode;
    }

    pub(crate) fn set_fixed_delay_input(&mut self, raw: String) {
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
        if digits.is_empty() {
            self.fixed_delay_ms = 0;
            self.fixed_delay_input = String::new();
        } else {
            let parsed = digits.parse::<u32>().unwrap_or(0);
            let clamped = parsed.min(u32::from(MAX_MACRO_DELAY_MS)) as u16;
            self.fixed_delay_ms = clamped;
            self.fixed_delay_input = clamped.to_string();
        }
    }

    /// Appends one recorded keyboard or mouse event at timestamp `now`, auto-stopping at 62 events.
    pub fn record_event_at(&mut self, input: MacroInput, pressed: bool, now: Instant) -> bool {
        if !self.recording {
            return false;
        }
        if input.validate().is_err() {
            return false;
        }
        let Some(working) = &mut self.working else {
            self.recording = false;
            return false;
        };
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.recording = false;
            self.last_record_instant = None;
            return false;
        }

        if let Some(prev_ev) = working.events.last_mut() {
            let post_delay = match self.delay_mode {
                RecordingDelayMode::FixedDelay => MacroEvent::clamp_delay(self.fixed_delay_ms),
                RecordingDelayMode::RealTiming => self
                    .last_record_instant
                    .map(|prev| {
                        let ms = now.saturating_duration_since(prev).as_millis();
                        ms.min(u128::from(MAX_MACRO_DELAY_MS)) as u16
                    })
                    .unwrap_or(0),
            };
            prev_ev.delay_ms = post_delay;
            if let Some(last_input) = self.delay_inputs.last_mut() {
                *last_input = post_delay.to_string();
            }
        }

        working.events.push(MacroEvent {
            input,
            pressed,
            delay_ms: 0,
        });
        self.delay_inputs.push("0".to_string());
        self.last_record_instant = Some(now);
        self.validation_error = None;

        if working.events.len() >= MAX_MACRO_EVENTS {
            self.recording = false;
            self.last_record_instant = None;
        }
        true
    }

    pub(crate) fn set_target_layer(&mut self, layer: Layer) {
        self.target_layer = layer;
    }

    pub(crate) fn toggle_pick_trigger_key(&mut self, layers: &ProfileLayers) {
        if self.picking_trigger_key {
            self.picking_trigger_key = false;
            self.hovered_key = None;
            return;
        }
        if self.working.is_some() && layers.used_macro_slot_count() < MAX_MACRO_SLOTS {
            self.recording = false;
            self.last_record_instant = None;
            self.picking_trigger_key = true;
        }
    }

    pub(crate) fn set_event_delay(&mut self, index: usize, raw: String) {
        let Some(working) = &mut self.working else {
            return;
        };
        let Some(ev) = working.events.get_mut(index) else {
            return;
        };
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
        if digits.is_empty() {
            ev.delay_ms = 0;
            if let Some(slot) = self.delay_inputs.get_mut(index) {
                slot.clear();
            }
        } else {
            let clamped = digits
                .parse::<u32>()
                .unwrap_or(0)
                .min(u32::from(MAX_MACRO_DELAY_MS)) as u16;
            ev.delay_ms = clamped;
            if let Some(slot) = self.delay_inputs.get_mut(index) {
                *slot = clamped.to_string();
            }
        }
    }

    pub(crate) fn move_event_up(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index > 0 && index < working.events.len() {
            working.events.swap(index - 1, index);
            self.sync_inputs_from_working();
        }
    }

    pub(crate) fn move_event_down(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index + 1 < working.events.len() {
            working.events.swap(index, index + 1);
            self.sync_inputs_from_working();
        }
    }

    pub(crate) fn delete_event(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index < working.events.len() {
            working.events.remove(index);
            self.sync_inputs_from_working();
        }
    }

    pub(crate) fn clear_events(&mut self) {
        let Some(working) = &mut self.working else {
            return;
        };
        working.events.clear();
        self.delay_inputs.clear();
    }

    pub(crate) fn toggle_add_event(&mut self) {
        if let Some(w) = &self.working
            && w.events.len() < MAX_MACRO_EVENTS
        {
            self.add_event_open = !self.add_event_open;
        } else {
            self.add_event_open = false;
        }
    }

    pub(crate) fn set_add_event_kind(&mut self, kind: AddEventKind) {
        self.add_event_kind = kind;
    }

    pub(crate) fn set_add_event_search(&mut self, query: String) {
        self.add_event_search = query;
    }

    pub(crate) fn set_add_event_key_usage(&mut self, usage: u8) {
        if usage != 0 {
            self.add_event_key_usage = usage;
        }
    }

    pub(crate) fn set_add_event_mouse_button(&mut self, button: MacroMouseButton) {
        self.add_event_mouse_button = button;
    }

    pub(crate) fn set_add_event_pressed(&mut self, pressed: bool) {
        self.add_event_pressed = pressed;
    }

    pub(crate) fn set_add_event_delay_input(&mut self, raw: String) {
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
        if digits.is_empty() {
            self.add_event_delay_ms = 0;
            self.add_event_delay_input.clear();
        } else {
            let clamped = digits
                .parse::<u32>()
                .unwrap_or(0)
                .min(u32::from(MAX_MACRO_DELAY_MS)) as u16;
            self.add_event_delay_ms = clamped;
            self.add_event_delay_input = clamped.to_string();
        }
    }

    pub(crate) fn confirm_add_event(&mut self) {
        let Some(working) = &mut self.working else {
            return;
        };
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.add_event_open = false;
            return;
        }
        let input = match self.add_event_kind {
            AddEventKind::Key => MacroInput::Key {
                usage: self.add_event_key_usage,
            },
            AddEventKind::Mouse => MacroInput::Mouse {
                button: self.add_event_mouse_button,
            },
        };
        let delay_ms = MacroEvent::clamp_delay(self.add_event_delay_ms);
        working.events.push(MacroEvent {
            input,
            pressed: self.add_event_pressed,
            delay_ms,
        });
        self.delay_inputs.push(delay_ms.to_string());
        self.validation_error = None;
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.add_event_open = false;
        }
    }

    pub(crate) fn select_playback_mode(&mut self, choice: PlaybackModeChoice) {
        let Some(working) = &mut self.working else {
            return;
        };
        working.playback_mode = match choice {
            PlaybackModeChoice::PlayOnce => PlaybackMode::PlayOnce,
            PlaybackModeChoice::Repeat => {
                let count =
                    self.repeat_count_input
                        .parse::<u16>()
                        .unwrap_or(u16::from(MIN_MACRO_REPEAT_COUNT))
                        .clamp(u16::from(MIN_MACRO_REPEAT_COUNT), 255) as u8;
                self.repeat_count_input = count.to_string();
                PlaybackMode::Repeat { count }
            }
            PlaybackModeChoice::WhileHeld => PlaybackMode::WhileHeld,
            PlaybackModeChoice::Toggle => PlaybackMode::Toggle,
        };
    }

    pub(crate) fn set_repeat_count_input(&mut self, raw: String) {
        let Some(working) = &mut self.working else {
            return;
        };
        let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(3).collect();
        if digits.is_empty() {
            self.repeat_count_input.clear();
            working.playback_mode = PlaybackMode::Repeat {
                count: MIN_MACRO_REPEAT_COUNT,
            };
        } else {
            let parsed = digits
                .parse::<u16>()
                .unwrap_or(u16::from(MIN_MACRO_REPEAT_COUNT));
            let clamped = parsed.clamp(u16::from(MIN_MACRO_REPEAT_COUNT), 255) as u8;
            self.repeat_count_input = digits;
            working.playback_mode = PlaybackMode::Repeat { count: clamped };
        }
    }

    pub(crate) fn step_repeat_count(&mut self, delta: i16) {
        let Some(working) = &mut self.working else {
            return;
        };
        let current = match working.playback_mode {
            PlaybackMode::Repeat { count } => i16::from(count),
            _ => i16::from(MIN_MACRO_REPEAT_COUNT),
        };
        let next = (current + delta).clamp(i16::from(MIN_MACRO_REPEAT_COUNT), 255) as u8;
        working.playback_mode = PlaybackMode::Repeat { count: next };
        self.repeat_count_input = next.to_string();
    }
}

pub(crate) fn next_default_macro_name(library: &MacroLibrary) -> String {
    for n in 1usize.. {
        let candidate = format!("Macro {n}");
        if !library.0.values().any(|m| m.name == candidate) {
            return candidate;
        }
    }
    "Macro".to_string()
}

pub(crate) fn next_duplicate_name(base_name: &str, suffix: &str, library: &MacroLibrary) -> String {
    let first = format!("{base_name} ({suffix})");
    if !library.0.values().any(|m| m.name == first) {
        return first;
    }
    for n in 2usize.. {
        let candidate = format!("{base_name} ({suffix} {n})");
        if !library.0.values().any(|m| m.name == candidate) {
            return candidate;
        }
    }
    first
}

fn short_macro_label(macro_id: Uuid, working: Option<&Macro>, library: &MacroLibrary) -> String {
    let name = working
        .filter(|w| w.id == macro_id)
        .map(|w| w.name.as_str())
        .or_else(|| library.get(macro_id).map(|m| m.name.as_str()))
        .unwrap_or("Mac");
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Mac".to_string()
    } else {
        trimmed.chars().take(5).collect()
    }
}

/// Builds Screen 4 stage overlays:
/// - Bright amber (`#FBBF24`, `dimmed: false`) Variant A pills for keys bound to the selected Macro.
/// - Dimmed amber (`dimmed: true`) Variant A pills for keys bound to *other* Macros.
/// - Dimmed `LockedFn` chips on the 34 firmware-reserved keys while picking a trigger on FN Layer.
pub(crate) fn build_macro_stage_overlays(
    layers: &ProfileLayers,
    library: &MacroLibrary,
    state: &MacrosState,
) -> [KeyOverlay; PHYSICAL_KEY_COUNT] {
    let mut overlays = empty_overlays();
    let selected_id = state.selected_id();
    let picking_fn = state.is_picking_trigger_key() && state.target_layer() == Layer::Fn;

    for meta in &PHYSICAL_KEYS {
        if picking_fn && meta.factory_fn_reserved {
            overlays[meta.index] = KeyOverlay::LockedFn {
                legend: meta.factory_fn_legend,
            };
            continue;
        }

        let base_macro = match layers.base.get(meta.key) {
            Some(KeyBinding::Macro { macro_id }) => Some(*macro_id),
            _ => None,
        };
        let fn_macro = if meta.factory_fn_reserved {
            None
        } else {
            match layers.fn_layer.get(meta.key) {
                Some(KeyBinding::Macro { macro_id }) => Some(*macro_id),
                _ => None,
            }
        };

        // Highlight in bright amber if bound to selected Macro on either Layer; otherwise dimmed if bound to another Macro.
        let (matched_id, is_selected_macro) =
            if selected_id.is_some() && (base_macro == selected_id || fn_macro == selected_id) {
                (selected_id, true)
            } else if let Some(other) = base_macro.or(fn_macro) {
                (Some(other), false)
            } else {
                (None, false)
            };

        if let Some(id) = matched_id {
            overlays[meta.index] = KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Macro,
                short_label: short_macro_label(id, state.working(), library),
                dimmed: !is_selected_macro,
            });
        }
    }

    overlays
}

pub(crate) fn format_triggers_summary(
    layers: &ProfileLayers,
    selected_id: Option<Uuid>,
    s: Strings,
) -> String {
    let Some(id) = selected_id else {
        return "—".to_string();
    };
    let triggers = layers.keys_bound_to_macro(id);
    if triggers.is_empty() {
        return s.selection_none.to_string();
    }
    if triggers.len() <= 2 {
        triggers
            .into_iter()
            .map(|(layer, key)| {
                let layer_tag = match layer {
                    Layer::Base => s.kb_layer_base_short,
                    Layer::Fn => s.kb_layer_fn_short,
                };
                format!("{layer_tag} · {}", key.meta().label)
            })
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        format!("{} {}", triggers.len(), s.keys_unit)
    }
}

pub(crate) fn view_inspector<'a>(
    state: &'a MacrosState,
    library: &'a MacroLibrary,
    layers: &'a ProfileLayers,
    s: Strings,
    locked: bool,
) -> (Element<'a, MacrosEvent>, Element<'a, MacrosEvent>) {
    // 1. Header: Editor de Macros + (+ Nova) + (Gravar / Parar)
    let mut new_btn = button(text(s.mac_new).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 9]))
        .style(theme::secondary_button(!locked));
    if !locked {
        new_btn = new_btn.on_press(MacrosEvent::NewMacro);
    }

    let at_event_cap = state
        .working
        .as_ref()
        .is_some_and(|w| w.events.len() >= MAX_MACRO_EVENTS);
    let can_toggle_record = !locked && (state.recording || !at_event_cap);
    let record_label = if state.recording {
        s.mac_stop
    } else {
        s.mac_record
    };
    let recording = state.recording;
    let mut record_btn = button(text(record_label).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(move |t, st| {
            if recording {
                theme::danger_button(can_toggle_record)(t, st)
            } else {
                theme::secondary_button(can_toggle_record)(t, st)
            }
        });
    if can_toggle_record {
        record_btn = record_btn.on_press(MacrosEvent::ToggleRecording);
    }

    let header = row![
        text(s.mac_title)
            .size(16)
            .font(FONT_UI_SEMIBOLD)
            .color(AG_TEXT),
        space::horizontal(),
        new_btn,
        record_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill)
    .into();

    let mut body = column![].spacing(12).width(Fill);

    // 2. Macro Library List
    body = body.push(view_library_section(state, library, s, locked));

    if let Some(err) = &state.validation_error {
        let msg = match err {
            MacroError::EmptyEvents => s.mac_validation_empty_events,
            MacroError::EmptyName => s.mac_validation_empty_name,
            _ => s.mac_validation_empty_events,
        };
        body = body.push(
            container(text(msg).size(11).font(FONT_UI_MEDIUM).color(STATUS_ERROR))
                .width(Fill)
                .padding(Padding::from([8, 10]))
                .style(theme::error_banner_container),
        );
    }

    if let Some(working) = &state.working {
        // 3. Profile Trigger Card
        body = body.push(view_triggers_card(state, working, layers, s, locked));

        // 4. Recording Bar (when recording)
        if state.recording {
            body = body.push(view_recording_bar(state, working, s, locked));
        }

        // 5. Event Sequence Card
        body = body.push(view_event_sequence(state, working, s, locked));

        // 6. 4-Way Playback Mode Selector
        body = body.push(view_playback_mode_section(state, working, s, locked));
    }

    (header, body.into())
}

fn view_library_section<'a>(
    state: &'a MacrosState,
    library: &'a MacroLibrary,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let mut list_items: Vec<(Uuid, String, usize, bool)> = library
        .ordered()
        .into_iter()
        .map(|m| {
            if state.selected_id == Some(m.id)
                && let Some(w) = &state.working
            {
                (m.id, w.name.clone(), w.events.len(), w != m)
            } else {
                (m.id, m.name.clone(), m.events.len(), false)
            }
        })
        .collect();

    if state.is_new_unsaved
        && let Some(w) = &state.working
    {
        list_items.push((w.id, w.name.clone(), w.events.len(), true));
    }

    let mut rows = column![].spacing(4).width(Fill);
    if list_items.is_empty() {
        rows = rows.push(
            text(s.mac_library_empty)
                .size(12)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        for (id, name, event_count, dirty) in list_items {
            let is_selected = state.selected_id == Some(id);
            let is_renaming = state.renaming_id == Some(id);

            let row_el: Element<'a, MacrosEvent> = if is_renaming {
                let input = text_input("", &state.rename_buffer)
                    .id(MACRO_RENAME_INPUT_ID)
                    .on_input(MacrosEvent::RenameInputChanged)
                    .on_submit(MacrosEvent::CommitRename)
                    .size(12)
                    .font(FONT_UI)
                    .padding(Padding::from([5, 8]))
                    .style(theme::hex_text_input(
                        !state.rename_buffer.trim().is_empty(),
                    ));

                let ok_btn = button(text("✓").size(11).font(FONT_MONO))
                    .padding(Padding::from([5, 8]))
                    .style(theme::secondary_button(
                        !state.rename_buffer.trim().is_empty(),
                    ))
                    .on_press(MacrosEvent::CommitRename);

                let cancel_btn = button(text("×").size(11).font(FONT_MONO))
                    .padding(Padding::from([5, 8]))
                    .style(theme::secondary_button(true))
                    .on_press(MacrosEvent::CancelRename);

                row![input, ok_btn, cancel_btn]
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .width(Fill)
                    .into()
            } else {
                let mut select_row = row![text(name).size(12).font(if is_selected {
                    FONT_UI_MEDIUM
                } else {
                    FONT_UI
                }),]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Fill);

                if dirty {
                    select_row = select_row.push(text("●").size(9).color(STATUS_WARN));
                }
                select_row = select_row.push(space::horizontal()).push(
                    text(format!("{event_count}/{MAX_MACRO_EVENTS}"))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT_MUTED),
                );

                let mut select_btn = button(select_row)
                    .width(Fill)
                    .padding(Padding::from([7, 9]))
                    .style(theme::effect_tile_button(is_selected, locked));
                if !locked {
                    select_btn = select_btn.on_press(MacrosEvent::SelectMacro(id));
                }

                let mut rename_btn = button(text(s.mac_rename).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::secondary_button(!locked));
                let mut dup_btn = button(text(s.mac_duplicate).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::secondary_button(
                        !locked && !state.is_new_unsaved_id(id),
                    ));
                let mut del_btn = button(text(s.mac_delete).size(10).font(FONT_UI))
                    .padding(Padding::from([4, 6]))
                    .style(theme::danger_button(!locked));

                if !locked {
                    rename_btn = rename_btn.on_press(MacrosEvent::StartRename(id));
                    if !state.is_new_unsaved_id(id) {
                        dup_btn = dup_btn.on_press(MacrosEvent::DuplicateMacro(id));
                    }
                    del_btn = del_btn.on_press(MacrosEvent::RequestDeleteMacro(id));
                }

                column![
                    select_btn,
                    row![space::horizontal(), rename_btn, dup_btn, del_btn].spacing(4),
                ]
                .spacing(4)
                .width(Fill)
                .into()
            };

            rows = rows.push(row_el);
        }
    }

    column![
        text(s.mac_library_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        container(scrollable(rows).height(Length::Fixed(82.0)))
            .width(Fill)
            .padding(8)
            .style(theme::recessed_card_container),
    ]
    .spacing(6)
    .width(Fill)
    .into()
}

impl MacrosState {
    fn is_new_unsaved_id(&self, id: Uuid) -> bool {
        self.is_new_unsaved && self.selected_id == Some(id)
    }
}

fn view_triggers_card<'a>(
    state: &'a MacrosState,
    working: &Macro,
    layers: &ProfileLayers,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let used_slots = layers.used_macro_slot_count();
    let slots_full = used_slots >= MAX_MACRO_SLOTS;
    let triggers = layers.keys_bound_to_macro(working.id);

    let header = row![
        text(s.mac_assigned_label)
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        text(format!(
            "{used_slots} / {MAX_MACRO_SLOTS} {}",
            s.kb_macro_budget_suffix
        ))
        .size(11)
        .font(FONT_MONO)
        .color(if slots_full { STATUS_WARN } else { AG_TEXT }),
    ]
    .align_y(Alignment::Center)
    .width(Fill);

    let mut content = column![header].spacing(8).width(Fill);

    if triggers.is_empty() {
        content = content.push(
            text(s.mac_assigned_none)
                .size(11)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        let mut chips_col = column![].spacing(4).width(Fill);
        for chunk in triggers.chunks(2) {
            let mut r = row![].spacing(6).width(Fill);
            for &(layer, key) in chunk {
                let layer_tag = match layer {
                    Layer::Base => s.kb_layer_base_short,
                    Layer::Fn => s.kb_layer_fn_short,
                };
                let mut unbind_btn = button(text("×").size(11).font(FONT_MONO).color(STATUS_WARN))
                    .padding(Padding::from([1, 5]))
                    .style(theme::secondary_button(!locked));
                if !locked {
                    unbind_btn = unbind_btn.on_press(MacrosEvent::UnbindTriggerKey(layer, key));
                }
                let chip = container(
                    row![
                        text(format!("{layer_tag} · {}", key.meta().label))
                            .size(11)
                            .font(FONT_MONO)
                            .color(AG_TEXT),
                        space::horizontal(),
                        unbind_btn,
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center)
                    .width(Fill),
                )
                .width(Fill)
                .padding(Padding::from([4, 6]))
                .style(theme::trigger_chip_container);
                r = r.push(chip);
            }
            if chunk.len() == 1 {
                r = r.push(space::horizontal().width(Fill));
            }
            chips_col = chips_col.push(r);
        }
        content = content.push(chips_col);
    }

    // Target layer pill (Base / FN) + Assign Key button
    let mut base_btn = button(text(s.kb_layer_base_short).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 10]))
        .style(theme::segmented_button(
            state.target_layer == Layer::Base,
            locked,
        ));
    let mut fn_btn = button(text(s.kb_layer_fn_short).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 10]))
        .style(theme::segmented_button(
            state.target_layer == Layer::Fn,
            locked,
        ));
    if !locked {
        base_btn = base_btn.on_press(MacrosEvent::SetTargetLayer(Layer::Base));
        fn_btn = fn_btn.on_press(MacrosEvent::SetTargetLayer(Layer::Fn));
    }

    let can_pick = !locked && (state.picking_trigger_key || !slots_full);
    let pick_label = if state.picking_trigger_key {
        s.mac_cancel_pick
    } else {
        s.mac_assign_key
    };
    let mut pick_btn = button(text(pick_label).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 10]))
        .style(theme::capture_button(state.picking_trigger_key, !can_pick));
    if can_pick {
        pick_btn = pick_btn.on_press(MacrosEvent::TogglePickTriggerKey);
    }

    content = content.push(
        row![base_btn, fn_btn, pick_btn]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
    );

    if slots_full && !state.picking_trigger_key {
        content = content.push(
            text(s.mac_slots_full_hint)
                .size(10)
                .font(FONT_UI_MEDIUM)
                .color(STATUS_WARN),
        );
    }

    container(content)
        .width(Fill)
        .padding(10)
        .style(theme::recessed_card_container)
        .into()
}

fn view_recording_bar<'a>(
    state: &'a MacrosState,
    working: &Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let mut stop_btn = button(text(s.mac_stop_recording).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(theme::danger_button(!locked));
    if !locked {
        stop_btn = stop_btn.on_press(MacrosEvent::StopRecording);
    }

    let top_row = row![
        text("●").size(10).color(STATUS_ERROR),
        text(s.mac_recording_indicator)
            .size(12)
            .font(FONT_UI_SEMIBOLD)
            .color(STATUS_ERROR),
        text(format!(
            "{} / {MAX_MACRO_EVENTS} {}",
            working.events.len(),
            s.mac_events_unit
        ))
        .size(11)
        .font(FONT_MONO)
        .color(AG_TEXT),
        space::horizontal(),
        stop_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    // Delay mode toggle: Atraso real / Atraso fixo (+ ms input when fixed)
    let mut real_btn = button(text(s.mac_delay_real).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::segmented_button(
            state.delay_mode == RecordingDelayMode::RealTiming,
            locked,
        ));
    let mut fixed_btn = button(text(s.mac_delay_fixed).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::segmented_button(
            state.delay_mode == RecordingDelayMode::FixedDelay,
            locked,
        ));
    if !locked {
        real_btn = real_btn.on_press(MacrosEvent::SetDelayMode(RecordingDelayMode::RealTiming));
        fixed_btn = fixed_btn.on_press(MacrosEvent::SetDelayMode(RecordingDelayMode::FixedDelay));
    }

    let mut delay_row = row![real_btn, fixed_btn]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Fill);

    if state.delay_mode == RecordingDelayMode::FixedDelay {
        let fixed_input = text_input("20", &state.fixed_delay_input)
            .id(MACRO_FIXED_DELAY_INPUT_ID)
            .on_input(MacrosEvent::FixedDelayChanged)
            .width(Length::Fixed(56.0))
            .size(11)
            .font(FONT_MONO)
            .padding(Padding::from([5, 6]))
            .style(theme::hex_text_input(true));
        delay_row = delay_row
            .push(fixed_input)
            .push(text("ms").size(11).font(FONT_MONO).color(AG_TEXT_MUTED));
    }

    // Dedicated bordered Mouse Capture Box (Canvas)
    let mouse_box = container(
        Canvas::new(MouseCaptureCanvas {
            hint: s.mac_mouse_capture_hint,
            active: state.recording && !locked,
        })
        .width(Fill)
        .height(Length::Fixed(52.0)),
    )
    .id(Id::new(MACRO_MOUSE_CAPTURE_ID))
    .width(Fill);

    container(
        column![top_row, delay_row, mouse_box]
            .spacing(8)
            .width(Fill),
    )
    .width(Fill)
    .padding(10)
    .style(theme::recording_bar_container)
    .into()
}

fn view_event_sequence<'a>(
    state: &'a MacrosState,
    working: &'a Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let header = row![
        text(s.mac_sequence_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
        text(format!(
            "{} / {MAX_MACRO_EVENTS} {}",
            working.events.len(),
            s.mac_events_unit
        ))
        .size(11)
        .font(FONT_MONO)
        .color(AG_TEXT),
    ]
    .width(Fill);

    let mut list_col = column![].spacing(4).width(Fill);
    if working.events.is_empty() {
        list_col = list_col.push(
            text(s.mac_sequence_empty)
                .size(11)
                .font(FONT_UI)
                .color(AG_TEXT_MUTED),
        );
    } else {
        let total = working.events.len();
        for (idx, ev) in working.events.iter().enumerate() {
            let dir = if ev.pressed { "↓" } else { "↑" };
            let target = match ev.input {
                MacroInput::Key { usage } => hid_usage_label(usage),
                MacroInput::Mouse { button } => s.macro_mouse_name(button).to_string(),
            };
            let delay_str = state
                .delay_inputs
                .get(idx)
                .map(String::as_str)
                .unwrap_or("0");

            let mut delay_input = text_input("0", delay_str)
                .width(Length::Fixed(52.0))
                .size(11)
                .font(FONT_MONO)
                .padding(Padding::from([4, 6]))
                .style(theme::hex_text_input(true));
            if !locked {
                delay_input = delay_input.on_input(move |v| MacrosEvent::EventDelayChanged(idx, v));
            }

            let can_up = !locked && idx > 0;
            let can_down = !locked && idx + 1 < total;
            let mut up_btn = button(text("↑").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::secondary_button(can_up));
            let mut down_btn = button(text("↓").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::secondary_button(can_down));
            let mut del_btn = button(text("×").size(10).font(FONT_MONO))
                .padding(Padding::from([3, 6]))
                .style(theme::danger_button(!locked));

            if can_up {
                up_btn = up_btn.on_press(MacrosEvent::MoveEventUp(idx));
            }
            if can_down {
                down_btn = down_btn.on_press(MacrosEvent::MoveEventDown(idx));
            }
            if !locked {
                del_btn = del_btn.on_press(MacrosEvent::DeleteEvent(idx));
            }

            list_col = list_col.push(
                row![
                    text(format!("{:02} · {dir} {target}", idx + 1))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT),
                    space::horizontal(),
                    delay_input,
                    text("ms").size(10).font(FONT_MONO).color(AG_TEXT_MUTED),
                    up_btn,
                    down_btn,
                    del_btn,
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .width(Fill),
            );
        }
    }

    let can_add = !locked && working.events.len() < MAX_MACRO_EVENTS;
    let can_clear = !locked && !working.events.is_empty();

    let mut add_btn = button(text(s.mac_add_event).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([6, 8]))
        .style(theme::secondary_button(can_add));
    if can_add {
        add_btn = add_btn.on_press(MacrosEvent::ToggleAddEvent);
    }

    let mut clear_btn = button(text(s.mac_clear_events).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([6, 8]))
        .style(theme::danger_button(can_clear));
    if can_clear {
        clear_btn = clear_btn.on_press(MacrosEvent::ClearEvents);
    }

    let mut card_col = column![
        scrollable(list_col).height(Length::Fixed(92.0)),
        row![add_btn, clear_btn].spacing(6).width(Fill),
    ]
    .spacing(8)
    .width(Fill);

    if state.add_event_open && can_add {
        card_col = card_col.push(view_add_event_composer(state, s));
    }

    column![
        header,
        container(card_col)
            .width(Fill)
            .padding(8)
            .style(theme::recessed_card_container),
    ]
    .spacing(6)
    .width(Fill)
    .into()
}

fn view_add_event_composer<'a>(state: &'a MacrosState, s: Strings) -> Element<'a, MacrosEvent> {
    let key_tab = button(text(s.mac_input_key).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(
            state.add_event_kind == AddEventKind::Key,
            false,
        ))
        .on_press(MacrosEvent::SetAddEventKind(AddEventKind::Key));
    let mouse_tab = button(text(s.mac_input_mouse).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(
            state.add_event_kind == AddEventKind::Mouse,
            false,
        ))
        .on_press(MacrosEvent::SetAddEventKind(AddEventKind::Mouse));

    let mut col = column![row![key_tab, mouse_tab].spacing(6).width(Fill)]
        .spacing(6)
        .width(Fill);

    match state.add_event_kind {
        AddEventKind::Key => {
            let search = text_input(s.kb_search_placeholder, &state.add_event_search)
                .id(MACRO_ADD_EVENT_SEARCH_ID)
                .on_input(MacrosEvent::AddEventSearchChanged)
                .size(11)
                .font(FONT_UI)
                .padding(Padding::from([5, 8]))
                .style(theme::hex_text_input(true));

            let matches = search_hid_keys(&state.add_event_search);
            let mut key_rows = column![].spacing(4).width(Fill);
            for pair in matches.iter().take(24).collect::<Vec<_>>().chunks(2) {
                let mut r = row![].spacing(4).width(Fill);
                for entry in pair {
                    let selected = state.add_event_key_usage == entry.usage;
                    r = r.push(
                        button(text(entry.label).size(10).font(FONT_MONO))
                            .width(Fill)
                            .padding(Padding::from([4, 6]))
                            .style(theme::effect_tile_button(selected, false))
                            .on_press(MacrosEvent::SetAddEventKeyUsage(entry.usage)),
                    );
                }
                if pair.len() == 1 {
                    r = r.push(space::horizontal().width(Fill));
                }
                key_rows = key_rows.push(r);
            }

            col = col
                .push(search)
                .push(scrollable(key_rows).height(Length::Fixed(56.0)));
        }
        AddEventKind::Mouse => {
            let mut r = row![].spacing(6).width(Fill);
            for btn in MacroMouseButton::ALL {
                let selected = state.add_event_mouse_button == btn;
                r = r.push(
                    button(text(s.macro_mouse_name(btn)).size(11).font(FONT_UI_MEDIUM))
                        .width(Fill)
                        .padding(Padding::from([5, 6]))
                        .style(theme::segmented_button(selected, false))
                        .on_press(MacrosEvent::SetAddEventMouseButton(btn)),
                );
            }
            col = col.push(r);
        }
    }

    let down_btn = button(text(s.mac_event_down).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(state.add_event_pressed, false))
        .on_press(MacrosEvent::SetAddEventPressed(true));
    let up_btn = button(text(s.mac_event_up).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([5, 8]))
        .style(theme::segmented_button(!state.add_event_pressed, false))
        .on_press(MacrosEvent::SetAddEventPressed(false));

    let delay_input = text_input("20", &state.add_event_delay_input)
        .id(MACRO_ADD_EVENT_DELAY_ID)
        .on_input(MacrosEvent::AddEventDelayChanged)
        .width(Length::Fixed(56.0))
        .size(11)
        .font(FONT_MONO)
        .padding(Padding::from([5, 6]))
        .style(theme::hex_text_input(true));

    let confirm_btn = button(
        text(s.mac_add_event_confirm)
            .size(11)
            .font(FONT_UI_SEMIBOLD),
    )
    .padding(Padding::from([5, 10]))
    .style(theme::primary_button(true))
    .on_press(MacrosEvent::ConfirmAddEvent);

    col = col
        .push(row![down_btn, up_btn].spacing(6).width(Fill))
        .push(
            row![
                delay_input,
                text("ms").size(11).font(FONT_MONO).color(AG_TEXT_MUTED),
                space::horizontal(),
                confirm_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
        );

    container(col)
        .width(Fill)
        .padding(8)
        .style(theme::inspector_card_container)
        .into()
}

fn view_playback_mode_section<'a>(
    state: &'a MacrosState,
    working: &Macro,
    s: Strings,
    locked: bool,
) -> Element<'a, MacrosEvent> {
    let modes = [
        (
            PlaybackModeChoice::PlayOnce,
            s.mac_mode_once,
            matches!(working.playback_mode, PlaybackMode::PlayOnce),
        ),
        (
            PlaybackModeChoice::Repeat,
            s.mac_mode_repeat,
            matches!(working.playback_mode, PlaybackMode::Repeat { .. }),
        ),
        (
            PlaybackModeChoice::WhileHeld,
            s.mac_mode_hold,
            matches!(working.playback_mode, PlaybackMode::WhileHeld),
        ),
        (
            PlaybackModeChoice::Toggle,
            s.mac_mode_toggle,
            matches!(working.playback_mode, PlaybackMode::Toggle),
        ),
    ];

    let mut seg_row = row![].spacing(4).width(Fill);
    for (choice, label, selected) in modes {
        let mut btn =
            button(
                text(label)
                    .size(11)
                    .font(if selected { FONT_UI_MEDIUM } else { FONT_UI }),
            )
            .width(Fill)
            .padding(Padding::from([7, 6]))
            .style(theme::segmented_button(selected, locked));
        if !locked {
            btn = btn.on_press(MacrosEvent::SelectPlaybackMode(choice));
        }
        seg_row = seg_row.push(btn);
    }

    let mut col = column![
        text(s.mac_playback_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        seg_row,
    ]
    .spacing(6)
    .width(Fill);

    if let PlaybackMode::Repeat { count } = working.playback_mode {
        let can_dec = !locked && count > MIN_MACRO_REPEAT_COUNT;
        let can_inc = !locked && count < u8::MAX;
        let mut dec_btn = button(text("−").size(12).font(FONT_MONO))
            .padding(Padding::from([5, 10]))
            .style(theme::secondary_button(can_dec));
        let mut inc_btn = button(text("+").size(12).font(FONT_MONO))
            .padding(Padding::from([5, 10]))
            .style(theme::secondary_button(can_inc));
        if can_dec {
            dec_btn = dec_btn.on_press(MacrosEvent::StepRepeatCount(-1));
        }
        if can_inc {
            inc_btn = inc_btn.on_press(MacrosEvent::StepRepeatCount(1));
        }

        let mut count_input = text_input("2", &state.repeat_count_input)
            .id(MACRO_REPEAT_COUNT_INPUT_ID)
            .width(Length::Fixed(58.0))
            .size(12)
            .font(FONT_MONO)
            .padding(Padding::from([5, 8]))
            .style(theme::hex_text_input(true));
        if !locked {
            count_input = count_input.on_input(MacrosEvent::RepeatCountChanged);
        }

        col = col.push(
            row![
                text(s.mac_repeat_label)
                    .size(11)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                dec_btn,
                count_input,
                inc_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .width(Fill),
        );
    }

    col.into()
}

#[derive(Debug, Default)]
struct MouseCaptureCanvasState {
    hovered: bool,
    active_buttons: u8,
}

struct MouseCaptureCanvas {
    hint: &'static str,
    active: bool,
}

fn mouse_button_to_macro(button: mouse::Button) -> Option<(MacroMouseButton, u8)> {
    match button {
        mouse::Button::Left => Some((MacroMouseButton::Left, 0x01)),
        mouse::Button::Right => Some((MacroMouseButton::Right, 0x02)),
        mouse::Button::Middle => Some((MacroMouseButton::Middle, 0x04)),
        _ => None,
    }
}

impl canvas::Program<MacrosEvent> for MouseCaptureCanvas {
    type State = MouseCaptureCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<MacrosEvent>> {
        if !self.active {
            state.hovered = false;
            state.active_buttons = 0;
            return None;
        }

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                state.hovered = cursor.position_in(bounds).is_some();
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.hovered = false;
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(btn)) => {
                let _local = cursor.position_in(bounds)?;
                let (macro_btn, mask) = mouse_button_to_macro(*btn)?;
                state.active_buttons |= mask;
                Some(
                    Action::publish(MacrosEvent::RecordedMouse {
                        button: macro_btn,
                        pressed: true,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(btn)) => {
                let (macro_btn, mask) = mouse_button_to_macro(*btn)?;
                if state.active_buttons & mask != 0 {
                    state.active_buttons &= !mask;
                    return Some(
                        Action::publish(MacrosEvent::RecordedMouse {
                            button: macro_btn,
                            pressed: false,
                        })
                        .and_capture(),
                    );
                }
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if self.active && cursor.position_in(bounds).is_some() {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let rect = Rectangle::new(
            Point::new(0.5, 0.5),
            Size::new(bounds.width - 1.0, bounds.height - 1.0),
        );
        let path = rounded_box_path(rect, 8.0);
        frame.fill(&path, AG_INPUT);

        let border_col = if state.active_buttons != 0 {
            STATUS_WARN
        } else if state.hovered {
            STATUS_ERROR
        } else {
            AG_BORDER_STRONG
        };
        frame.stroke(
            &path,
            Stroke::default().with_color(border_col).with_width(1.2),
        );

        frame.fill_text(Text {
            content: self.hint.to_string(),
            position: Point::new(bounds.width * 0.5, bounds.height * 0.5),
            color: Color {
                a: if state.hovered { 1.0 } else { 0.85 },
                ..AG_TEXT_MUTED
            },
            size: iced::Pixels(11.0),
            font: FONT_UI,
            align_x: iced::widget::text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });

        vec![frame.into_geometry()]
    }
}

fn rounded_box_path(r: Rectangle, radius: f32) -> Path {
    let rad = radius.min(r.width * 0.45).min(r.height * 0.45);
    Path::new(|b| {
        b.move_to(Point::new(r.x + rad, r.y));
        b.line_to(Point::new(r.x + r.width - rad, r.y));
        b.quadratic_curve_to(
            Point::new(r.x + r.width, r.y),
            Point::new(r.x + r.width, r.y + rad),
        );
        b.line_to(Point::new(r.x + r.width, r.y + r.height - rad));
        b.quadratic_curve_to(
            Point::new(r.x + r.width, r.y + r.height),
            Point::new(r.x + r.width - rad, r.y + r.height),
        );
        b.line_to(Point::new(r.x + rad, r.y + r.height));
        b.quadratic_curve_to(
            Point::new(r.x, r.y + r.height),
            Point::new(r.x, r.y + r.height - rad),
        );
        b.line_to(Point::new(r.x, r.y + rad));
        b.quadratic_curve_to(Point::new(r.x, r.y), Point::new(r.x + rad, r.y));
        b.close();
    })
}
