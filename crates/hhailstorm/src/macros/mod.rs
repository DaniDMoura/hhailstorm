//! Screen 4 (`Macros`) state machine, Wayland-safe Macro recorder, and stage overlays.
//!
//! Matches `docs/design/ui-spec.md` §5 Screen 4.

mod view;

use std::collections::BTreeSet;
use std::time::Instant;

use hhailstorm_core::domain::{
    DEFAULT_FIXED_MACRO_DELAY_MS, KeyBinding, Layer, MAX_MACRO_DELAY_MS, MAX_MACRO_EVENTS,
    MAX_MACRO_SLOTS, MIN_MACRO_REPEAT_COUNT, Macro, MacroError, MacroEvent, MacroInput,
    MacroLibrary, MacroMouseButton, PlaybackMode, ProfileLayers,
};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};
use uuid::Uuid;

use crate::i18n::Strings;
use crate::stage::{BadgeCategory, KeyBadge, KeyOverlay, empty_overlays, truncate_macro_badge};

pub use view::MACRO_MOUSE_CAPTURE_ID;
pub(crate) use view::view_inspector;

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
        consumed: bool,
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

/// High-level action requested by `MacrosState` that requires `App` / `ProfileStore` coordination.
#[derive(Debug, Clone)]
pub(crate) enum MacrosEffect {
    None,
    RefreshStage,
    RequestNewMacro,
    RequestSelectMacro(Uuid),
    RequestDuplicateMacro(Uuid),
    StartRename(Uuid),
    CommitRename { id: Uuid, name: String },
    RequestDeleteMacro(Uuid),
    ToggleRecording,
    TogglePickTriggerKey,
    UnbindTriggerKey(Layer, PhysicalKey),
}

#[derive(Debug, Clone)]
pub(super) struct RenameState {
    pub id: Uuid,
    pub buffer: String,
}

#[derive(Debug, Clone)]
pub(super) struct MacroRecorder {
    pub active: bool,
    pub delay_mode: RecordingDelayMode,
    pub fixed_delay_ms: u16,
    pub fixed_delay_input: String,
    pub last_instant: Option<Instant>,
    /// Key usages whose press was consumed by a focused text input (e.g. `Atraso fixo`),
    /// so their subsequent release is also suppressed instead of recording an orphan release.
    pub suppressed_keys: BTreeSet<u8>,
}

impl Default for MacroRecorder {
    fn default() -> Self {
        Self {
            active: false,
            delay_mode: RecordingDelayMode::FixedDelay,
            fixed_delay_ms: DEFAULT_FIXED_MACRO_DELAY_MS,
            fixed_delay_input: DEFAULT_FIXED_MACRO_DELAY_MS.to_string(),
            last_instant: None,
            suppressed_keys: BTreeSet::new(),
        }
    }
}

impl MacroRecorder {
    fn stop(&mut self) {
        self.active = false;
        self.last_instant = None;
        self.suppressed_keys.clear();
    }
}

#[derive(Debug, Clone)]
pub(super) struct AddEventComposer {
    pub open: bool,
    pub kind: AddEventKind,
    pub search: String,
    pub key_usage: u8,
    pub mouse_button: MacroMouseButton,
    pub pressed: bool,
    pub delay_ms: u16,
    pub delay_input: String,
}

impl Default for AddEventComposer {
    fn default() -> Self {
        Self {
            open: false,
            kind: AddEventKind::Key,
            search: String::new(),
            key_usage: 0x04, // A
            mouse_button: MacroMouseButton::Left,
            pressed: true,
            delay_ms: DEFAULT_FIXED_MACRO_DELAY_MS,
            delay_input: DEFAULT_FIXED_MACRO_DELAY_MS.to_string(),
        }
    }
}

/// Cohesive Screen 4 (`Macros`) UI state owned by `App`.
#[derive(Debug, Clone)]
pub struct MacrosState {
    pub(super) selected_id: Option<Uuid>,
    pub(super) working: Option<Macro>,
    pub(super) is_new_unsaved: bool,
    pub(super) rename: Option<RenameState>,
    pub(super) target_layer: Layer,
    pub(super) picking_trigger_key: bool,
    pub(super) recorder: MacroRecorder,
    pub(super) delay_inputs: Vec<String>,
    pub(super) repeat_count_input: String,
    pub(super) add_event: AddEventComposer,
    pub(super) validation_error: Option<MacroError>,
    pub(super) hovered_key: Option<PhysicalKey>,
}

impl MacrosState {
    pub(crate) fn new(library: &MacroLibrary) -> Self {
        let mut state = Self {
            selected_id: None,
            working: None,
            is_new_unsaved: false,
            rename: None,
            target_layer: Layer::Base,
            picking_trigger_key: false,
            recorder: MacroRecorder::default(),
            delay_inputs: Vec::new(),
            repeat_count_input: MIN_MACRO_REPEAT_COUNT.to_string(),
            add_event: AddEventComposer::default(),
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

    pub(crate) fn is_dirty(&self, library: &MacroLibrary) -> bool {
        let Some(working) = &self.working else {
            return false;
        };
        if self.is_new_unsaved {
            return true;
        }
        library.get(working.id) != Some(working)
    }

    pub fn is_recording(&self) -> bool {
        self.recorder.active
    }

    pub(crate) fn is_renaming(&self) -> bool {
        self.rename.is_some()
    }

    pub fn delay_mode(&self) -> RecordingDelayMode {
        self.recorder.delay_mode
    }

    pub fn fixed_delay_ms(&self) -> u16 {
        self.recorder.fixed_delay_ms
    }

    pub(crate) fn target_layer(&self) -> Layer {
        self.target_layer
    }

    pub fn is_picking_trigger_key(&self) -> bool {
        self.picking_trigger_key
    }

    pub(crate) fn hovered_key(&self) -> Option<PhysicalKey> {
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

    pub(super) fn is_new_unsaved_id(&self, id: Uuid) -> bool {
        self.is_new_unsaved && self.selected_id == Some(id)
    }

    pub(crate) fn stop_interactive_modes(&mut self) {
        self.recorder.stop();
        self.picking_trigger_key = false;
        self.hovered_key = None;
    }

    pub(crate) fn cancel_transient_ui(&mut self) -> bool {
        if self.picking_trigger_key {
            self.picking_trigger_key = false;
            self.hovered_key = None;
            return true;
        }
        if self.rename.take().is_some() {
            return true;
        }
        if self.add_event.open {
            self.add_event.open = false;
            return true;
        }
        false
    }

    pub(crate) fn load_persisted(&mut self, macro_def: &Macro) {
        self.stop_interactive_modes();
        self.selected_id = Some(macro_def.id);
        self.working = Some(macro_def.clone());
        self.is_new_unsaved = false;
        self.rename = None;
        self.add_event.open = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
    }

    pub(crate) fn create_new_draft(&mut self, library: &MacroLibrary) {
        self.stop_interactive_modes();
        let name = next_default_macro_name(library);
        let id = Uuid::new_v4();
        self.selected_id = Some(id);
        self.working = Some(Macro {
            id,
            name,
            playback_mode: PlaybackMode::PlayOnce,
            events: Vec::new(),
        });
        self.is_new_unsaved = true;
        self.rename = None;
        self.add_event.open = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
    }

    pub(crate) fn mark_saved(&mut self, saved: &Macro) {
        self.selected_id = Some(saved.id);
        self.working = Some(saved.clone());
        self.is_new_unsaved = false;
        self.validation_error = None;
        self.sync_inputs_from_working();
    }

    /// Reverts the working Macro to the persisted copy (or drops an unsaved `+ Nova` Macro).
    pub(crate) fn discard_working(&mut self, library: &MacroLibrary) {
        self.stop_interactive_modes();
        self.rename = None;
        self.add_event.open = false;
        self.validation_error = None;

        if self.is_new_unsaved {
            self.select_first_or_clear(library);
            return;
        }

        if let Some(id) = self.selected_id {
            if let Some(persisted) = library.get(id) {
                self.load_persisted(persisted);
            } else {
                self.select_first_or_clear(library);
            }
        }
    }

    pub(crate) fn select_first_or_clear(&mut self, library: &MacroLibrary) {
        self.stop_interactive_modes();
        self.rename = None;
        self.add_event.open = false;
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

    fn sync_inputs_from_working(&mut self) {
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
        self.rename = Some(RenameState {
            id,
            buffer: current_name.to_string(),
        });
    }

    pub(crate) fn apply_working_rename(&mut self, new_name: String) {
        if let Some(w) = &mut self.working {
            w.name = new_name;
            self.validation_error = None;
        }
    }

    pub(crate) fn toggle_recording(&mut self, library: &MacroLibrary) {
        if self.recorder.active {
            self.recorder.stop();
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
            self.add_event.open = false;
            self.rename = None;
            self.recorder.active = true;
            self.recorder.last_instant = None;
            self.recorder.suppressed_keys.clear();
            self.validation_error = None;
        }
    }

    pub(crate) fn toggle_pick_trigger_key(&mut self, layers: &ProfileLayers) {
        if self.picking_trigger_key {
            self.picking_trigger_key = false;
            self.hovered_key = None;
            return;
        }
        if self.working.is_some() && layers.used_macro_slot_count() < MAX_MACRO_SLOTS {
            self.recorder.stop();
            self.picking_trigger_key = true;
        }
    }

    /// Processes a `MacrosEvent` locally, returning a `MacrosEffect` only when `App` / `ProfileStore`
    /// coordination is required.
    pub(crate) fn update(&mut self, ev: MacrosEvent) -> MacrosEffect {
        match ev {
            MacrosEvent::NewMacro => MacrosEffect::RequestNewMacro,
            MacrosEvent::SelectMacro(id) => MacrosEffect::RequestSelectMacro(id),
            MacrosEvent::DuplicateMacro(id) => MacrosEffect::RequestDuplicateMacro(id),
            MacrosEvent::StartRename(id) => MacrosEffect::StartRename(id),
            MacrosEvent::RenameInputChanged(val) => {
                if let Some(rename) = &mut self.rename {
                    rename.buffer = val;
                }
                MacrosEffect::None
            }
            MacrosEvent::CancelRename => {
                self.rename = None;
                MacrosEffect::None
            }
            MacrosEvent::CommitRename => match self.rename.take() {
                Some(rename) => MacrosEffect::CommitRename {
                    id: rename.id,
                    name: rename.buffer,
                },
                None => MacrosEffect::None,
            },
            MacrosEvent::RequestDeleteMacro(id) => MacrosEffect::RequestDeleteMacro(id),
            MacrosEvent::ToggleRecording => MacrosEffect::ToggleRecording,
            MacrosEvent::StopRecording => {
                self.recorder.stop();
                MacrosEffect::None
            }
            MacrosEvent::SetDelayMode(mode) => {
                self.recorder.delay_mode = mode;
                MacrosEffect::None
            }
            MacrosEvent::FixedDelayChanged(raw) => {
                let (ms, text) = parse_delay_input(&raw);
                self.recorder.fixed_delay_ms = ms;
                self.recorder.fixed_delay_input = text;
                MacrosEffect::None
            }
            MacrosEvent::RecordedKey {
                usage,
                pressed,
                consumed,
            } => {
                self.handle_recorded_key(usage, pressed, consumed, Instant::now());
                MacrosEffect::None
            }
            MacrosEvent::RecordedMouse { button, pressed } => {
                self.record_event_at(MacroInput::Mouse { button }, pressed, Instant::now());
                MacrosEffect::None
            }
            MacrosEvent::SetTargetLayer(layer) => {
                self.target_layer = layer;
                MacrosEffect::RefreshStage
            }
            MacrosEvent::TogglePickTriggerKey => MacrosEffect::TogglePickTriggerKey,
            MacrosEvent::UnbindTriggerKey(layer, key) => MacrosEffect::UnbindTriggerKey(layer, key),
            MacrosEvent::EventDelayChanged(idx, raw) => {
                self.set_event_delay(idx, &raw);
                MacrosEffect::None
            }
            MacrosEvent::MoveEventUp(idx) => {
                self.move_event_up(idx);
                MacrosEffect::None
            }
            MacrosEvent::MoveEventDown(idx) => {
                self.move_event_down(idx);
                MacrosEffect::None
            }
            MacrosEvent::DeleteEvent(idx) => {
                self.delete_event(idx);
                MacrosEffect::None
            }
            MacrosEvent::ClearEvents => {
                if let Some(working) = &mut self.working {
                    working.events.clear();
                    self.delay_inputs.clear();
                }
                MacrosEffect::None
            }
            MacrosEvent::ToggleAddEvent => {
                if let Some(w) = &self.working
                    && w.events.len() < MAX_MACRO_EVENTS
                {
                    self.add_event.open = !self.add_event.open;
                } else {
                    self.add_event.open = false;
                }
                MacrosEffect::None
            }
            MacrosEvent::SetAddEventKind(kind) => {
                self.add_event.kind = kind;
                MacrosEffect::None
            }
            MacrosEvent::AddEventSearchChanged(query) => {
                self.add_event.search = query;
                MacrosEffect::None
            }
            MacrosEvent::SetAddEventKeyUsage(usage) => {
                if usage != 0 {
                    self.add_event.key_usage = usage;
                }
                MacrosEffect::None
            }
            MacrosEvent::SetAddEventMouseButton(button) => {
                self.add_event.mouse_button = button;
                MacrosEffect::None
            }
            MacrosEvent::SetAddEventPressed(pressed) => {
                self.add_event.pressed = pressed;
                MacrosEffect::None
            }
            MacrosEvent::AddEventDelayChanged(raw) => {
                let (ms, text) = parse_delay_input(&raw);
                self.add_event.delay_ms = ms;
                self.add_event.delay_input = text;
                MacrosEffect::None
            }
            MacrosEvent::ConfirmAddEvent => {
                self.confirm_add_event();
                MacrosEffect::None
            }
            MacrosEvent::SelectPlaybackMode(choice) => {
                self.select_playback_mode(choice);
                MacrosEffect::None
            }
            MacrosEvent::RepeatCountChanged(raw) => {
                self.set_repeat_count_input(&raw);
                MacrosEffect::None
            }
            MacrosEvent::StepRepeatCount(delta) => {
                self.step_repeat_count(delta);
                MacrosEffect::None
            }
        }
    }

    fn handle_recorded_key(&mut self, usage: u8, pressed: bool, consumed: bool, now: Instant) {
        if !self.recorder.active {
            return;
        }
        if pressed {
            if consumed {
                self.recorder.suppressed_keys.insert(usage);
                return;
            }
            self.recorder.suppressed_keys.remove(&usage);
        } else if consumed || self.recorder.suppressed_keys.remove(&usage) {
            return;
        }
        self.record_event_at(MacroInput::Key { usage }, pressed, now);
    }

    /// Appends one recorded keyboard or mouse event at timestamp `now`, auto-stopping at 62 events.
    pub fn record_event_at(&mut self, input: MacroInput, pressed: bool, now: Instant) -> bool {
        if !self.recorder.active {
            return false;
        }
        if input.validate().is_err() {
            return false;
        }
        let Some(working) = &mut self.working else {
            self.recorder.stop();
            return false;
        };
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.recorder.stop();
            return false;
        }

        if let Some(prev_ev) = working.events.last_mut() {
            let next_delay = match self.recorder.delay_mode {
                RecordingDelayMode::FixedDelay => {
                    Some(MacroEvent::clamp_delay(self.recorder.fixed_delay_ms))
                }
                RecordingDelayMode::RealTiming => self.recorder.last_instant.map(|prev| {
                    let ms = now.saturating_duration_since(prev).as_millis();
                    ms.min(u128::from(MAX_MACRO_DELAY_MS)) as u16
                }),
            };
            if let Some(post_delay) = next_delay {
                prev_ev.delay_ms = post_delay;
                if let Some(last_input) = self.delay_inputs.last_mut() {
                    *last_input = post_delay.to_string();
                }
            }
        }

        working.events.push(MacroEvent {
            input,
            pressed,
            delay_ms: 0,
        });
        self.delay_inputs.push("0".to_string());
        self.recorder.last_instant = Some(now);
        self.validation_error = None;

        if working.events.len() >= MAX_MACRO_EVENTS {
            self.recorder.stop();
        }
        true
    }

    fn set_event_delay(&mut self, index: usize, raw: &str) {
        let Some(working) = &mut self.working else {
            return;
        };
        let Some(ev) = working.events.get_mut(index) else {
            return;
        };
        let (ms, text) = parse_delay_input(raw);
        ev.delay_ms = ms;
        if let Some(slot) = self.delay_inputs.get_mut(index) {
            *slot = text;
        }
    }

    fn move_event_up(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index > 0 && index < working.events.len() {
            working.events.swap(index - 1, index);
            self.sync_inputs_from_working();
        }
    }

    fn move_event_down(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index + 1 < working.events.len() {
            working.events.swap(index, index + 1);
            self.sync_inputs_from_working();
        }
    }

    fn delete_event(&mut self, index: usize) {
        let Some(working) = &mut self.working else {
            return;
        };
        if index < working.events.len() {
            working.events.remove(index);
            self.sync_inputs_from_working();
        }
    }

    fn confirm_add_event(&mut self) {
        let Some(working) = &mut self.working else {
            return;
        };
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.add_event.open = false;
            return;
        }
        let input = match self.add_event.kind {
            AddEventKind::Key => MacroInput::Key {
                usage: self.add_event.key_usage,
            },
            AddEventKind::Mouse => MacroInput::Mouse {
                button: self.add_event.mouse_button,
            },
        };
        let delay_ms = MacroEvent::clamp_delay(self.add_event.delay_ms);
        working.events.push(MacroEvent {
            input,
            pressed: self.add_event.pressed,
            delay_ms,
        });
        self.delay_inputs.push(delay_ms.to_string());
        self.validation_error = None;
        if working.events.len() >= MAX_MACRO_EVENTS {
            self.add_event.open = false;
        }
    }

    fn select_playback_mode(&mut self, choice: PlaybackModeChoice) {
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

    fn set_repeat_count_input(&mut self, raw: &str) {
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

    fn step_repeat_count(&mut self, delta: i16) {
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

fn parse_delay_input(raw: &str) -> (u16, String) {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(5).collect();
    if digits.is_empty() {
        (0, String::new())
    } else {
        let clamped = digits
            .parse::<u32>()
            .unwrap_or(0)
            .min(u32::from(MAX_MACRO_DELAY_MS)) as u16;
        (clamped, clamped.to_string())
    }
}

fn next_default_macro_name(library: &MacroLibrary) -> String {
    for n in 1usize.. {
        let candidate = format!("Macro {n}");
        if !library.0.values().any(|m| m.name == candidate) {
            return candidate;
        }
    }
    "Macro".to_string()
}

pub(crate) fn next_duplicate_label(
    base_name: &str,
    suffix: &str,
    mut exists: impl FnMut(&str) -> bool,
) -> String {
    let first = format!("{base_name} ({suffix})");
    if !exists(&first) {
        return first;
    }
    for n in 2usize.. {
        let candidate = format!("{base_name} ({suffix} {n})");
        if !exists(&candidate) {
            return candidate;
        }
    }
    first
}

pub(crate) fn next_duplicate_name(base_name: &str, suffix: &str, library: &MacroLibrary) -> String {
    next_duplicate_label(base_name, suffix, |candidate| {
        library.0.values().any(|m| m.name == candidate)
    })
}

fn short_macro_label(macro_id: Uuid, working: Option<&Macro>, library: &MacroLibrary) -> String {
    let name = working
        .filter(|w| w.id == macro_id)
        .map(|w| w.name.as_str())
        .or_else(|| library.get(macro_id).map(|m| m.name.as_str()))
        .unwrap_or("Mac");
    truncate_macro_badge(name)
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
