//! Screen 3 (`Remapeamento` / `Key Bindings`) state, live HID key capture,
//! Variant A stage overlay builder, and inspector view.

use hhailstorm_core::domain::{
    ComboModifiers, HidModifier, KeyBinding, Layer, MAX_COMBO_MODIFIERS, MAX_MACRO_SLOTS,
    MacroLibrary, MediaAction, MouseAction, ProfileLayers,
};
use hhailstorm_core::hid_keys::{
    HidKeyCategory, hid_usage_label, hid_usage_short_label, search_hid_keys,
};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location};
use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Element, Fill, Length, Padding};
use uuid::Uuid;

use crate::i18n::Strings;
use crate::stage::{BadgeCategory, KeyBadge, KeyOverlay};
use crate::theme::{
    self, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI, FONT_UI_MEDIUM, FONT_UI_SEMIBOLD, STATUS_WARN,
};

pub const KEY_SEARCH_INPUT_ID: &str = "kb-key-search";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingCategoryTab {
    KeyCombo,
    Fn,
    Media,
    Mouse,
    Macro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierSide {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModifierSlot {
    Ctrl,
    Shift,
    Alt,
    Win,
}

impl ModifierSlot {
    pub const ALL: [ModifierSlot; 4] = [Self::Ctrl, Self::Shift, Self::Alt, Self::Win];

    pub const fn hid_modifier(self, side: ModifierSide) -> HidModifier {
        match (self, side) {
            (Self::Ctrl, ModifierSide::Left) => HidModifier::LeftCtrl,
            (Self::Shift, ModifierSide::Left) => HidModifier::LeftShift,
            (Self::Alt, ModifierSide::Left) => HidModifier::LeftAlt,
            (Self::Win, ModifierSide::Left) => HidModifier::LeftWin,
            (Self::Ctrl, ModifierSide::Right) => HidModifier::RightCtrl,
            (Self::Shift, ModifierSide::Right) => HidModifier::RightShift,
            (Self::Alt, ModifierSide::Right) => HidModifier::RightAlt,
            (Self::Win, ModifierSide::Right) => HidModifier::RightWin,
        }
    }

    pub const fn matches(self, m: HidModifier) -> bool {
        matches!(
            (self, m),
            (Self::Ctrl, HidModifier::LeftCtrl | HidModifier::RightCtrl)
                | (
                    Self::Shift,
                    HidModifier::LeftShift | HidModifier::RightShift
                )
                | (Self::Alt, HidModifier::LeftAlt | HidModifier::RightAlt)
                | (Self::Win, HidModifier::LeftWin | HidModifier::RightWin)
        )
    }

    pub const fn base_label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Shift => "Shift",
            Self::Alt => "Alt",
            Self::Win => "Win",
        }
    }
}

#[derive(Debug, Clone)]
pub enum KeyBindingsEvent {
    SelectLayer(Layer),
    ResetLayer,
    SelectCategory(BindingCategoryTab),
    ToggleCaptureKey,
    CapturedUsage(u8),
    CancelCapture,
    ToggleKeyDropdown,
    SearchQueryChanged(String),
    PickStandardUsage(u8),
    SetModifierSide(ModifierSide),
    ToggleModifier(ModifierSlot),
    AssignFn,
    PickMedia(MediaAction),
    PickMouse(MouseAction),
    PickMacro(Uuid),
    DisableKey,
    ResetKey,
}

#[derive(Debug, Clone)]
pub struct KeyBindingsState {
    active_layer: Layer,
    selected_key: PhysicalKey,
    hovered_key: Option<PhysicalKey>,
    active_category: BindingCategoryTab,
    capturing_key: bool,
    dropdown_open: bool,
    search_query: String,
    modifier_side: ModifierSide,
    pending_modifiers: Vec<HidModifier>,
    pending_usage: Option<u8>,
}

impl Default for KeyBindingsState {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyBindingsState {
    pub fn new() -> Self {
        Self {
            active_layer: Layer::Base,
            selected_key: PhysicalKey::CapsLock,
            hovered_key: None,
            active_category: BindingCategoryTab::KeyCombo,
            capturing_key: false,
            dropdown_open: false,
            search_query: String::new(),
            modifier_side: ModifierSide::Left,
            pending_modifiers: Vec::new(),
            pending_usage: PhysicalKey::CapsLock.factory_hid_usage(),
        }
    }

    pub const fn active_layer(&self) -> Layer {
        self.active_layer
    }

    pub const fn selected_key(&self) -> PhysicalKey {
        self.selected_key
    }

    pub const fn hovered_key(&self) -> Option<PhysicalKey> {
        self.hovered_key
    }

    pub const fn is_capturing(&self) -> bool {
        self.capturing_key
    }

    pub const fn active_category(&self) -> BindingCategoryTab {
        self.active_category
    }

    pub const fn modifier_side(&self) -> ModifierSide {
        self.modifier_side
    }

    pub fn pending_modifiers(&self) -> &[HidModifier] {
        &self.pending_modifiers
    }

    pub const fn is_selected_key_locked(&self) -> bool {
        matches!(self.active_layer, Layer::Fn) && self.selected_key.is_factory_fn_reserved()
    }

    pub fn set_hovered(&mut self, key: Option<PhysicalKey>) {
        self.hovered_key = key;
    }

    pub fn cancel_capture(&mut self) -> bool {
        if self.capturing_key {
            self.capturing_key = false;
            true
        } else {
            false
        }
    }

    pub fn collapse_popups(&mut self) {
        self.capturing_key = false;
        self.dropdown_open = false;
    }

    pub fn select_key(&mut self, key: PhysicalKey, layers: &ProfileLayers) {
        self.selected_key = key;
        self.capturing_key = false;
        self.dropdown_open = false;
        self.sync_from_layers(layers);
    }

    pub fn sync_from_layers(&mut self, layers: &ProfileLayers) {
        let binding = layers.binding(self.active_layer, self.selected_key);
        match binding {
            KeyBinding::Default => {
                self.pending_modifiers.clear();
                self.pending_usage = self.selected_key.factory_hid_usage();
                if self.active_layer == Layer::Fn && self.active_category == BindingCategoryTab::Fn
                {
                    self.active_category = BindingCategoryTab::KeyCombo;
                }
            }
            KeyBinding::Standard { usage } => {
                self.active_category = BindingCategoryTab::KeyCombo;
                self.pending_modifiers.clear();
                self.pending_usage = Some(usage);
            }
            KeyBinding::Combo { modifiers, usage } => {
                self.active_category = BindingCategoryTab::KeyCombo;
                self.pending_modifiers = modifiers.as_vec();
                self.pending_usage = Some(usage);
            }
            KeyBinding::Fn => {
                self.active_category = if self.active_layer == Layer::Base {
                    BindingCategoryTab::Fn
                } else {
                    BindingCategoryTab::KeyCombo
                };
                self.pending_modifiers.clear();
                self.pending_usage = None;
            }
            KeyBinding::Media { .. } => {
                self.active_category = BindingCategoryTab::Media;
                self.pending_modifiers.clear();
                self.pending_usage = None;
            }
            KeyBinding::Mouse { .. } => {
                self.active_category = BindingCategoryTab::Mouse;
                self.pending_modifiers.clear();
                self.pending_usage = None;
            }
            KeyBinding::Macro { .. } => {
                self.active_category = BindingCategoryTab::Macro;
                self.pending_modifiers.clear();
                self.pending_usage = None;
            }
            KeyBinding::Disabled => {
                self.pending_modifiers.clear();
                self.pending_usage = None;
            }
        }
    }

    /// Applies an inspector event; returns `true` if `layers` changed.
    pub fn update(&mut self, event: KeyBindingsEvent, layers: &mut ProfileLayers) -> bool {
        match event {
            KeyBindingsEvent::SelectLayer(layer) => {
                if self.active_layer != layer {
                    self.active_layer = layer;
                    self.capturing_key = false;
                    self.dropdown_open = false;
                    if layer == Layer::Fn && self.active_category == BindingCategoryTab::Fn {
                        self.active_category = BindingCategoryTab::KeyCombo;
                    }
                    self.sync_from_layers(layers);
                }
                false
            }
            KeyBindingsEvent::ResetLayer => {
                self.capturing_key = false;
                self.dropdown_open = false;
                if layers.layer(self.active_layer).is_empty() {
                    return false;
                }
                layers.reset_layer(self.active_layer);
                self.sync_from_layers(layers);
                true
            }
            KeyBindingsEvent::SelectCategory(cat) => {
                if self.is_selected_key_locked() {
                    return false;
                }
                if cat == BindingCategoryTab::Fn && self.active_layer == Layer::Fn {
                    return false;
                }
                self.active_category = cat;
                self.capturing_key = false;
                self.dropdown_open = false;
                false
            }
            KeyBindingsEvent::ToggleCaptureKey => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.capturing_key = !self.capturing_key;
                if self.capturing_key {
                    self.dropdown_open = false;
                }
                false
            }
            KeyBindingsEvent::CancelCapture => {
                self.capturing_key = false;
                false
            }
            KeyBindingsEvent::CapturedUsage(usage) => {
                self.capturing_key = false;
                if self.is_selected_key_locked() || usage == 0 {
                    return false;
                }
                self.assign_key_or_combo(usage, layers)
            }
            KeyBindingsEvent::ToggleKeyDropdown => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.dropdown_open = !self.dropdown_open;
                if self.dropdown_open {
                    self.capturing_key = false;
                }
                false
            }
            KeyBindingsEvent::SearchQueryChanged(query) => {
                self.search_query = query;
                self.dropdown_open = true;
                false
            }
            KeyBindingsEvent::PickStandardUsage(usage) => {
                self.dropdown_open = false;
                self.capturing_key = false;
                if self.is_selected_key_locked() || usage == 0 {
                    return false;
                }
                self.assign_key_or_combo(usage, layers)
            }
            KeyBindingsEvent::SetModifierSide(side) => {
                self.modifier_side = side;
                false
            }
            KeyBindingsEvent::ToggleModifier(slot) => {
                if self.is_selected_key_locked() {
                    return false;
                }
                if let Some(pos) = self.pending_modifiers.iter().position(|&m| slot.matches(m)) {
                    self.pending_modifiers.remove(pos);
                } else {
                    if self.pending_modifiers.len() >= MAX_COMBO_MODIFIERS {
                        return false;
                    }
                    let modifier = slot.hid_modifier(self.modifier_side);
                    self.pending_modifiers.push(modifier);
                    self.pending_modifiers.sort();
                    self.pending_modifiers.dedup();
                }

                let target_usage = self
                    .pending_usage
                    .filter(|&u| u != 0 && HidModifier::from_usage(u).is_none())
                    .or_else(|| {
                        self.selected_key
                            .factory_hid_usage()
                            .filter(|&u| HidModifier::from_usage(u).is_none())
                    });

                let Some(usage) = target_usage else {
                    return false;
                };
                self.pending_usage = Some(usage);
                self.apply_pending_key_or_combo(usage, layers)
            }
            KeyBindingsEvent::AssignFn => {
                if self.is_selected_key_locked() || self.active_layer == Layer::Fn {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                self.pending_modifiers.clear();
                self.pending_usage = None;
                self.set_binding_if_changed(layers, KeyBinding::Fn)
            }
            KeyBindingsEvent::PickMedia(action) => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                self.pending_modifiers.clear();
                self.pending_usage = None;
                self.set_binding_if_changed(layers, KeyBinding::Media { action })
            }
            KeyBindingsEvent::PickMouse(action) => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                self.pending_modifiers.clear();
                self.pending_usage = None;
                self.set_binding_if_changed(layers, KeyBinding::Mouse { action })
            }
            KeyBindingsEvent::PickMacro(macro_id) => {
                if self.is_selected_key_locked()
                    || !layers.can_bind_macro(self.active_layer, self.selected_key)
                {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                self.pending_modifiers.clear();
                self.pending_usage = None;
                self.set_binding_if_changed(layers, KeyBinding::Macro { macro_id })
            }
            KeyBindingsEvent::DisableKey => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                self.pending_modifiers.clear();
                self.pending_usage = None;
                self.set_binding_if_changed(layers, KeyBinding::Disabled)
            }
            KeyBindingsEvent::ResetKey => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.capturing_key = false;
                self.dropdown_open = false;
                let changed = self.set_binding_if_changed(layers, KeyBinding::Default);
                self.sync_from_layers(layers);
                changed
            }
        }
    }

    fn assign_key_or_combo(&mut self, usage: u8, layers: &mut ProfileLayers) -> bool {
        if HidModifier::from_usage(usage).is_some() {
            // Bare modifier target cannot carry combo modifiers
            self.pending_modifiers.clear();
            self.pending_usage = Some(usage);
            return self.set_binding_if_changed(layers, KeyBinding::Standard { usage });
        }
        self.pending_usage = Some(usage);
        self.apply_pending_key_or_combo(usage, layers)
    }

    fn apply_pending_key_or_combo(&mut self, usage: u8, layers: &mut ProfileLayers) -> bool {
        let binding = if self.pending_modifiers.is_empty() {
            match KeyBinding::standard(usage) {
                Ok(b) => b,
                Err(_) => return false,
            }
        } else {
            let Ok(mods) = ComboModifiers::from_modifiers(&self.pending_modifiers) else {
                return false;
            };
            match KeyBinding::combo(mods, usage) {
                Ok(b) => b,
                Err(_) => return false,
            }
        };
        self.set_binding_if_changed(layers, binding)
    }

    fn set_binding_if_changed(&self, layers: &mut ProfileLayers, binding: KeyBinding) -> bool {
        if layers.binding(self.active_layer, self.selected_key) == binding {
            return false;
        }
        layers
            .set_binding(self.active_layer, self.selected_key, binding)
            .is_ok()
    }
}

/// Builds the 69-key Variant A stage overlay array for Screen 3 (`Remapeamento`).
pub fn build_stage_overlays(
    layers: &ProfileLayers,
    active_layer: Layer,
    macros: &MacroLibrary,
) -> [KeyOverlay; PHYSICAL_KEY_COUNT] {
    std::array::from_fn(|idx| {
        let meta = &PHYSICAL_KEYS[idx];
        if active_layer == Layer::Fn && meta.factory_fn_reserved {
            return KeyOverlay::LockedFn {
                legend: meta.factory_fn_legend,
            };
        }

        match layers.binding(active_layer, meta.key) {
            KeyBinding::Default => KeyOverlay::None,
            KeyBinding::Standard { usage } => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Standard,
                short_label: hid_usage_short_label(usage),
                dimmed: false,
            }),
            KeyBinding::Combo { modifiers, usage } => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Combo,
                short_label: format_combo_badge(modifiers, usage),
                dimmed: false,
            }),
            KeyBinding::Fn => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Fn,
                short_label: "Fn".to_string(),
                dimmed: false,
            }),
            KeyBinding::Media { action } => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Media,
                short_label: action.short_label().to_string(),
                dimmed: false,
            }),
            KeyBinding::Mouse { action } => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Mouse,
                short_label: action.short_label().to_string(),
                dimmed: false,
            }),
            KeyBinding::Macro { macro_id } => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Macro,
                short_label: macro_badge_label(macro_id, macros),
                dimmed: false,
            }),
            KeyBinding::Disabled => KeyOverlay::Badge(KeyBadge {
                category: BadgeCategory::Disabled,
                short_label: "Off".to_string(),
                dimmed: false,
            }),
        }
    })
}

fn format_combo_badge(modifiers: ComboModifiers, usage: u8) -> String {
    let key = hid_usage_short_label(usage);
    match modifiers.second() {
        None => format!("{}+{}", modifiers.first().compact_badge(), key),
        Some(m2) => format!(
            "{}+{}+{}",
            modifiers.first().compact_badge(),
            m2.compact_badge(),
            key
        ),
    }
}

fn format_combo_full(modifiers: ComboModifiers, usage: u8) -> String {
    let key = hid_usage_short_label(usage);
    match modifiers.second() {
        None => format!("{}+{}", modifiers.first().short_label(), key),
        Some(m2) => format!(
            "{}+{}+{}",
            modifiers.first().short_label(),
            m2.short_label(),
            key
        ),
    }
}

fn macro_badge_label(macro_id: Uuid, macros: &MacroLibrary) -> String {
    if let Some(m) = macros.0.iter().find(|m| m.id == macro_id) {
        let trimmed = m.name.trim();
        if !trimmed.is_empty() {
            let short: String = trimmed.chars().take(5).collect();
            return short;
        }
    }
    "Mac".to_string()
}

pub fn binding_summary(
    key: PhysicalKey,
    layer: Layer,
    binding: &KeyBinding,
    macros: &MacroLibrary,
    s: Strings,
) -> String {
    let meta = key.meta();
    if layer == Layer::Fn && meta.factory_fn_reserved {
        let fn_target = if meta.factory_fn_legend.is_empty() {
            "FW"
        } else {
            meta.factory_fn_legend
        };
        return format!("Fn + {} → {fn_target}", meta.label);
    }

    match binding {
        KeyBinding::Default => format!("{} ({})", s.kb_default_prefix, meta.label),
        KeyBinding::Standard { usage } => hid_usage_label(*usage),
        KeyBinding::Combo { modifiers, usage } => format_combo_full(*modifiers, *usage),
        KeyBinding::Fn => "Fn".to_string(),
        KeyBinding::Media { action } => s.media_name(*action).to_string(),
        KeyBinding::Mouse { action } => s.mouse_name(*action).to_string(),
        KeyBinding::Macro { macro_id } => macros
            .0
            .iter()
            .find(|m| m.id == *macro_id)
            .map(|m| format!("Macro: {}", m.name))
            .unwrap_or_else(|| "Macro".to_string()),
        KeyBinding::Disabled => s.kb_disabled_label.to_string(),
    }
}

/// Maps an `iced::keyboard` press event to a USB HID Keyboard/Keypad Page (`0x07`) usage byte.
pub fn iced_key_to_hid_usage(physical: Physical, logical: &Key, location: Location) -> Option<u8> {
    if let Physical::Code(code) = physical
        && let Some(usage) = code_to_hid_usage(code)
    {
        return Some(usage);
    }
    logical_key_to_hid_usage(logical, location)
}

const fn code_to_hid_usage(code: Code) -> Option<u8> {
    match code {
        Code::KeyA => Some(0x04),
        Code::KeyB => Some(0x05),
        Code::KeyC => Some(0x06),
        Code::KeyD => Some(0x07),
        Code::KeyE => Some(0x08),
        Code::KeyF => Some(0x09),
        Code::KeyG => Some(0x0A),
        Code::KeyH => Some(0x0B),
        Code::KeyI => Some(0x0C),
        Code::KeyJ => Some(0x0D),
        Code::KeyK => Some(0x0E),
        Code::KeyL => Some(0x0F),
        Code::KeyM => Some(0x10),
        Code::KeyN => Some(0x11),
        Code::KeyO => Some(0x12),
        Code::KeyP => Some(0x13),
        Code::KeyQ => Some(0x14),
        Code::KeyR => Some(0x15),
        Code::KeyS => Some(0x16),
        Code::KeyT => Some(0x17),
        Code::KeyU => Some(0x18),
        Code::KeyV => Some(0x19),
        Code::KeyW => Some(0x1A),
        Code::KeyX => Some(0x1B),
        Code::KeyY => Some(0x1C),
        Code::KeyZ => Some(0x1D),
        Code::Digit1 => Some(0x1E),
        Code::Digit2 => Some(0x1F),
        Code::Digit3 => Some(0x20),
        Code::Digit4 => Some(0x21),
        Code::Digit5 => Some(0x22),
        Code::Digit6 => Some(0x23),
        Code::Digit7 => Some(0x24),
        Code::Digit8 => Some(0x25),
        Code::Digit9 => Some(0x26),
        Code::Digit0 => Some(0x27),
        Code::Enter => Some(0x28),
        Code::Escape => Some(0x29),
        Code::Backspace => Some(0x2A),
        Code::Tab => Some(0x2B),
        Code::Space => Some(0x2C),
        Code::Minus => Some(0x2D),
        Code::Equal => Some(0x2E),
        Code::BracketLeft => Some(0x2F),
        Code::BracketRight => Some(0x30),
        Code::Backslash => Some(0x32), // ABNT2 `]` live-verified usage
        Code::Semicolon => Some(0x33), // ABNT2 `Ç`
        Code::Quote => Some(0x34),     // ABNT2 `~`
        Code::Backquote => Some(0x35),
        Code::Comma => Some(0x36),
        Code::Period => Some(0x37),
        Code::Slash => Some(0x38),
        Code::CapsLock => Some(0x39),
        Code::F1 => Some(0x3A),
        Code::F2 => Some(0x3B),
        Code::F3 => Some(0x3C),
        Code::F4 => Some(0x3D),
        Code::F5 => Some(0x3E),
        Code::F6 => Some(0x3F),
        Code::F7 => Some(0x40),
        Code::F8 => Some(0x41),
        Code::F9 => Some(0x42),
        Code::F10 => Some(0x43),
        Code::F11 => Some(0x44),
        Code::F12 => Some(0x45),
        Code::PrintScreen => Some(0x46),
        Code::ScrollLock => Some(0x47),
        Code::Pause => Some(0x48),
        Code::Insert => Some(0x49),
        Code::Home => Some(0x4A),
        Code::PageUp => Some(0x4B),
        Code::Delete => Some(0x4C),
        Code::End => Some(0x4D),
        Code::PageDown => Some(0x4E),
        Code::ArrowRight => Some(0x4F),
        Code::ArrowLeft => Some(0x50),
        Code::ArrowDown => Some(0x51),
        Code::ArrowUp => Some(0x52),
        Code::NumLock => Some(0x53),
        Code::NumpadDivide => Some(0x54),
        Code::NumpadMultiply => Some(0x55),
        Code::NumpadSubtract => Some(0x56),
        Code::NumpadAdd => Some(0x57),
        Code::NumpadEnter => Some(0x58),
        Code::Numpad1 => Some(0x59),
        Code::Numpad2 => Some(0x5A),
        Code::Numpad3 => Some(0x5B),
        Code::Numpad4 => Some(0x5C),
        Code::Numpad5 => Some(0x5D),
        Code::Numpad6 => Some(0x5E),
        Code::Numpad7 => Some(0x5F),
        Code::Numpad8 => Some(0x60),
        Code::Numpad9 => Some(0x61),
        Code::Numpad0 => Some(0x62),
        Code::NumpadDecimal => Some(0x63),
        Code::IntlBackslash => Some(0x64),
        Code::ContextMenu => Some(0x65),
        Code::F13 => Some(0x68),
        Code::F14 => Some(0x69),
        Code::F15 => Some(0x6A),
        Code::F16 => Some(0x6B),
        Code::F17 => Some(0x6C),
        Code::F18 => Some(0x6D),
        Code::F19 => Some(0x6E),
        Code::F20 => Some(0x6F),
        Code::F21 => Some(0x70),
        Code::F22 => Some(0x71),
        Code::F23 => Some(0x72),
        Code::F24 => Some(0x73),
        Code::IntlRo => Some(0x87), // ABNT2 `/` live-verified usage
        Code::ControlLeft => Some(0xE0),
        Code::ShiftLeft => Some(0xE1),
        Code::AltLeft => Some(0xE2),
        Code::SuperLeft => Some(0xE3),
        Code::ControlRight => Some(0xE4),
        Code::ShiftRight => Some(0xE5),
        Code::AltRight => Some(0xE6),
        Code::SuperRight => Some(0xE7),
        _ => None,
    }
}

fn logical_key_to_hid_usage(logical: &Key, location: Location) -> Option<u8> {
    match logical {
        Key::Character(c) => {
            let s = c.as_str();
            if s.len() == 1 {
                let b = s.as_bytes()[0].to_ascii_lowercase();
                if b.is_ascii_lowercase() {
                    return Some(0x04 + (b - b'a'));
                }
                return match b {
                    b'1' => Some(0x1E),
                    b'2' => Some(0x1F),
                    b'3' => Some(0x20),
                    b'4' => Some(0x21),
                    b'5' => Some(0x22),
                    b'6' => Some(0x23),
                    b'7' => Some(0x24),
                    b'8' => Some(0x25),
                    b'9' => Some(0x26),
                    b'0' => Some(0x27),
                    b'-' => Some(0x2D),
                    b'=' => Some(0x2E),
                    b'[' => Some(0x30),
                    b']' => Some(0x32),
                    b',' => Some(0x36),
                    b'.' => Some(0x37),
                    b'/' => Some(0x87),
                    b'\\' => Some(0x64),
                    _ => None,
                };
            }
            match s {
                "ç" | "Ç" => Some(0x33),
                "´" | "`" => Some(0x2F),
                "~" | "^" => Some(0x34),
                _ => None,
            }
        }
        Key::Named(named) => match named {
            Named::Enter => Some(0x28),
            Named::Escape => Some(0x29),
            Named::Backspace => Some(0x2A),
            Named::Tab => Some(0x2B),
            Named::Space => Some(0x2C),
            Named::CapsLock => Some(0x39),
            Named::F1 => Some(0x3A),
            Named::F2 => Some(0x3B),
            Named::F3 => Some(0x3C),
            Named::F4 => Some(0x3D),
            Named::F5 => Some(0x3E),
            Named::F6 => Some(0x3F),
            Named::F7 => Some(0x40),
            Named::F8 => Some(0x41),
            Named::F9 => Some(0x42),
            Named::F10 => Some(0x43),
            Named::F11 => Some(0x44),
            Named::F12 => Some(0x45),
            Named::F13 => Some(0x68),
            Named::F14 => Some(0x69),
            Named::F15 => Some(0x6A),
            Named::F16 => Some(0x6B),
            Named::F17 => Some(0x6C),
            Named::F18 => Some(0x6D),
            Named::F19 => Some(0x6E),
            Named::F20 => Some(0x6F),
            Named::F21 => Some(0x70),
            Named::F22 => Some(0x71),
            Named::F23 => Some(0x72),
            Named::F24 => Some(0x73),
            Named::PrintScreen => Some(0x46),
            Named::ScrollLock => Some(0x47),
            Named::Pause => Some(0x48),
            Named::Insert => Some(0x49),
            Named::Home => Some(0x4A),
            Named::PageUp => Some(0x4B),
            Named::Delete => Some(0x4C),
            Named::End => Some(0x4D),
            Named::PageDown => Some(0x4E),
            Named::ArrowRight => Some(0x4F),
            Named::ArrowLeft => Some(0x50),
            Named::ArrowDown => Some(0x51),
            Named::ArrowUp => Some(0x52),
            Named::Control => Some(if location == Location::Right {
                0xE4
            } else {
                0xE0
            }),
            Named::Shift => Some(if location == Location::Right {
                0xE5
            } else {
                0xE1
            }),
            Named::Alt => Some(if location == Location::Right {
                0xE6
            } else {
                0xE2
            }),
            Named::Super => Some(if location == Location::Right {
                0xE7
            } else {
                0xE3
            }),
            _ => None,
        },
        Key::Unidentified => None,
    }
}

/// Renders the header + scrollable body for Screen 3 (`Remapeamento`).
pub fn view_inspector<'a>(
    state: &'a KeyBindingsState,
    layers: &'a ProfileLayers,
    macros: &'a MacroLibrary,
    s: Strings,
    locked_by_apply: bool,
) -> (Element<'a, KeyBindingsEvent>, Element<'a, KeyBindingsEvent>) {
    let active_layer = state.active_layer();
    let has_layer_overrides = !layers.layer(active_layer).is_empty();

    // 1. Header: title + Restaurar Camada
    let can_reset_layer = has_layer_overrides && !locked_by_apply;
    let mut reset_layer_btn = button(text(s.kb_reset_layer).size(11).font(FONT_UI_MEDIUM))
        .padding(Padding::from([5, 10]))
        .style(theme::secondary_button(can_reset_layer));
    if can_reset_layer {
        reset_layer_btn = reset_layer_btn.on_press(KeyBindingsEvent::ResetLayer);
    }

    let header = row![
        text(s.kb_title)
            .size(16)
            .font(FONT_UI_SEMIBOLD)
            .color(AG_TEXT),
        space::horizontal(),
        reset_layer_btn,
    ]
    .align_y(Alignment::Center)
    .width(Fill)
    .into();

    // 2. Layer Switcher (Camada Base / Camada FN)
    let base_sel = active_layer == Layer::Base;
    let fn_sel = active_layer == Layer::Fn;

    let mut base_btn = button(text(s.kb_layer_base).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::segmented_button(base_sel, locked_by_apply));
    let mut fn_btn = button(text(s.kb_layer_fn).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::segmented_button(fn_sel, locked_by_apply));
    if !locked_by_apply {
        base_btn = base_btn.on_press(KeyBindingsEvent::SelectLayer(Layer::Base));
        fn_btn = fn_btn.on_press(KeyBindingsEvent::SelectLayer(Layer::Fn));
    }

    let layer_switcher = column![
        text(s.kb_layer_label)
            .size(12)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        row![base_btn, fn_btn].spacing(6).width(Fill),
    ]
    .spacing(6)
    .width(Fill);

    // 3. Selected Key Card
    let key = state.selected_key();
    let meta = key.meta();
    let binding = layers.binding(active_layer, key);
    let key_locked = state.is_selected_key_locked();
    let usage_readout = match meta.factory_hid_usage {
        Some(u) => format!("0x{u:02X}"),
        None => "Fn".to_string(),
    };
    let summary = binding_summary(key, active_layer, &binding, macros, s);

    let selected_card = container(
        column![
            row![
                text(s.kb_selected_key_header)
                    .size(11)
                    .font(FONT_UI_MEDIUM)
                    .color(AG_TEXT_MUTED),
                space::horizontal(),
                text(format!("R{}·C{} · {usage_readout}", meta.row, meta.col))
                    .size(11)
                    .font(FONT_MONO)
                    .color(AG_TEXT_MUTED),
            ]
            .width(Fill)
            .align_y(Alignment::Center),
            row![
                text(meta.label)
                    .size(14)
                    .font(FONT_UI_SEMIBOLD)
                    .color(AG_TEXT),
                text("→").size(13).color(AG_TEXT_MUTED),
                text(summary).size(13).font(FONT_MONO).color(if key_locked {
                    STATUS_WARN
                } else {
                    AG_TEXT
                }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(6)
        .width(Fill),
    )
    .width(Fill)
    .padding(Padding::from([10, 12]))
    .style(theme::recessed_card_container);

    let mut body = column![layer_switcher, selected_card]
        .spacing(12)
        .width(Fill);

    // Firmware-reserved FN Layer key -> read-only info card (sections 4-5 disabled)
    if key_locked {
        let fn_target = if meta.factory_fn_legend.is_empty() {
            "FW"
        } else {
            meta.factory_fn_legend
        };
        let locked_card = container(
            column![
                text(format!(
                    "Fn + {} → {fn_target} — {}",
                    meta.label, s.kb_locked_fn_suffix
                ))
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(STATUS_WARN),
                text(s.kb_locked_fn_hint)
                    .size(12)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
            ]
            .spacing(6)
            .width(Fill),
        )
        .width(Fill)
        .padding(Padding::from([10, 12]))
        .style(theme::warning_banner_container);

        body = body.push(locked_card);
        return (header, body.into());
    }

    // 4. Target Category (5 selectable categories)
    let fn_tab_disabled = locked_by_apply || active_layer == Layer::Fn;
    let cat_row_1 = row![
        category_button(
            s.kb_cat_key_combo,
            BindingCategoryTab::KeyCombo,
            state.active_category(),
            locked_by_apply,
        ),
        category_button(
            s.kb_cat_fn,
            BindingCategoryTab::Fn,
            state.active_category(),
            fn_tab_disabled,
        ),
        category_button(
            s.kb_cat_media,
            BindingCategoryTab::Media,
            state.active_category(),
            locked_by_apply,
        ),
    ]
    .spacing(6)
    .width(Fill);

    let cat_row_2 = row![
        category_button(
            s.kb_cat_mouse,
            BindingCategoryTab::Mouse,
            state.active_category(),
            locked_by_apply,
        ),
        category_button(
            s.kb_cat_macro,
            BindingCategoryTab::Macro,
            state.active_category(),
            locked_by_apply,
        ),
    ]
    .spacing(6)
    .width(Fill);

    body = body.push(
        column![
            text(s.kb_category_label)
                .size(12)
                .font(FONT_UI_MEDIUM)
                .color(AG_TEXT_MUTED),
            cat_row_1,
            cat_row_2,
        ]
        .spacing(6)
        .width(Fill),
    );

    // Category-specific controls
    let category_body = match state.active_category() {
        BindingCategoryTab::KeyCombo => view_key_combo_section(state, &binding, s, locked_by_apply),
        BindingCategoryTab::Fn => view_fn_section(&binding, active_layer, s, locked_by_apply),
        BindingCategoryTab::Media => view_media_section(&binding, s, locked_by_apply),
        BindingCategoryTab::Mouse => view_mouse_section(&binding, s, locked_by_apply),
        BindingCategoryTab::Macro => view_macro_section(
            &binding,
            layers,
            active_layer,
            key,
            macros,
            s,
            locked_by_apply,
        ),
    };
    body = body.push(category_body);

    // 5. Quick Key Actions (Desativar Tecla / Restaurar Padrão)
    let is_disabled = matches!(binding, KeyBinding::Disabled);
    let is_default = matches!(binding, KeyBinding::Default);

    let can_disable = !locked_by_apply && !is_disabled;
    let mut disable_btn = button(text(s.kb_disable_key).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::danger_button(can_disable));
    if can_disable {
        disable_btn = disable_btn.on_press(KeyBindingsEvent::DisableKey);
    }

    let can_reset = !locked_by_apply && !is_default;
    let mut reset_btn = button(text(s.kb_reset_key).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::secondary_button(can_reset));
    if can_reset {
        reset_btn = reset_btn.on_press(KeyBindingsEvent::ResetKey);
    }

    body = body.push(row![disable_btn, reset_btn].spacing(8).width(Fill));

    (header, body.into())
}

fn category_button<'a>(
    label: &'static str,
    tab: BindingCategoryTab,
    active: BindingCategoryTab,
    disabled: bool,
) -> Element<'a, KeyBindingsEvent> {
    let selected = tab == active && !disabled;
    let mut btn = button(text(label).size(11).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([7, 8]))
        .style(theme::segmented_button(selected, disabled));
    if !disabled {
        btn = btn.on_press(KeyBindingsEvent::SelectCategory(tab));
    }
    btn.into()
}

fn view_key_combo_section<'a>(
    state: &'a KeyBindingsState,
    binding: &KeyBinding,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let capture_label = if state.is_capturing() {
        s.kb_capturing_hint
    } else {
        s.kb_capture_key
    };
    let mut capture_btn = button(text(capture_label).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([8, 12]))
        .style(theme::capture_button(state.is_capturing(), locked));
    if !locked {
        capture_btn = capture_btn.on_press(KeyBindingsEvent::ToggleCaptureKey);
    }

    let current_usage = match binding {
        KeyBinding::Standard { usage } | KeyBinding::Combo { usage, .. } => Some(*usage),
        _ => state.pending_usage,
    };
    let dropdown_label = match current_usage {
        Some(u) => format!("{} (0x{u:02X}) ▾", hid_usage_label(u)),
        None => format!("{} ▾", s.kb_choose_key_placeholder),
    };
    let mut dropdown_btn = button(text(dropdown_label).size(12).font(FONT_MONO))
        .width(Fill)
        .padding(Padding::from([8, 10]))
        .style(theme::secondary_button(!locked));
    if !locked {
        dropdown_btn = dropdown_btn.on_press(KeyBindingsEvent::ToggleKeyDropdown);
    }

    let mut section = column![capture_btn, dropdown_btn].spacing(8).width(Fill);

    if state.dropdown_open && !locked {
        let search_input = text_input(s.kb_search_placeholder, &state.search_query)
            .id(KEY_SEARCH_INPUT_ID)
            .on_input(KeyBindingsEvent::SearchQueryChanged)
            .size(12)
            .font(FONT_UI)
            .padding(Padding::from([7, 10]))
            .style(theme::hex_text_input(true));

        let matches = search_hid_keys(&state.search_query);
        let mut results_col = column![].spacing(6).width(Fill);
        for cat in HidKeyCategory::ALL {
            let cat_items: Vec<_> = matches.iter().filter(|k| k.category == cat).collect();
            if cat_items.is_empty() {
                continue;
            }
            results_col = results_col.push(
                text(s.hid_category_name(cat))
                    .size(10)
                    .font(FONT_UI_SEMIBOLD)
                    .color(AG_TEXT_MUTED),
            );
            for pair in cat_items.chunks(2) {
                let mut r = row![].spacing(4).width(Fill);
                for entry in pair {
                    let selected = current_usage == Some(entry.usage);
                    let btn = button(
                        row![
                            text(entry.label).size(11).font(FONT_UI),
                            space::horizontal(),
                            text(format!("0x{:02X}", entry.usage))
                                .size(10)
                                .font(FONT_MONO)
                                .color(AG_TEXT_MUTED),
                        ]
                        .align_y(Alignment::Center)
                        .width(Fill),
                    )
                    .width(Fill)
                    .padding(Padding::from([5, 8]))
                    .style(theme::effect_tile_button(selected, false))
                    .on_press(KeyBindingsEvent::PickStandardUsage(entry.usage));
                    r = r.push(btn);
                }
                if pair.len() == 1 {
                    r = r.push(space::horizontal().width(Fill));
                }
                results_col = results_col.push(r);
            }
        }

        let dropdown_well = container(
            column![
                search_input,
                scrollable(results_col).height(Length::Fixed(180.0)),
            ]
            .spacing(8)
            .width(Fill),
        )
        .width(Fill)
        .padding(8)
        .style(theme::recessed_card_container);

        section = section.push(dropdown_well);
    }

    // Combined Modifiers (max 2) + Left/Right side toggle
    let mod_count = state.pending_modifiers().len();
    let cap_reached = mod_count >= MAX_COMBO_MODIFIERS;

    let mut left_side_btn = button(text(s.kb_side_left).size(10).font(FONT_UI_MEDIUM))
        .padding(Padding::from([3, 8]))
        .style(theme::segmented_button(
            state.modifier_side() == ModifierSide::Left,
            locked,
        ));
    let mut right_side_btn = button(text(s.kb_side_right).size(10).font(FONT_UI_MEDIUM))
        .padding(Padding::from([3, 8]))
        .style(theme::segmented_button(
            state.modifier_side() == ModifierSide::Right,
            locked,
        ));
    if !locked {
        left_side_btn =
            left_side_btn.on_press(KeyBindingsEvent::SetModifierSide(ModifierSide::Left));
        right_side_btn =
            right_side_btn.on_press(KeyBindingsEvent::SetModifierSide(ModifierSide::Right));
    }

    let mut mods_header = row![
        text(s.kb_modifiers_label)
            .size(11)
            .font(FONT_UI_MEDIUM)
            .color(AG_TEXT_MUTED),
        space::horizontal(),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .width(Fill);

    if cap_reached {
        mods_header = mods_header.push(
            text(s.kb_modifiers_max_hint)
                .size(10)
                .font(FONT_MONO)
                .color(STATUS_WARN),
        );
    }
    mods_header = mods_header.push(left_side_btn).push(right_side_btn);

    let mut mods_row = row![].spacing(6).width(Fill);
    for slot in ModifierSlot::ALL {
        let active_mod = state
            .pending_modifiers()
            .iter()
            .copied()
            .find(|&m| slot.matches(m));
        let is_selected = active_mod.is_some();
        let disabled = locked || (!is_selected && cap_reached);
        let label = match active_mod {
            Some(m) => m.short_label(),
            None => slot.base_label(),
        };
        let mut btn = button(text(label).size(11).font(FONT_MONO))
            .width(Fill)
            .padding(Padding::from([7, 6]))
            .style(theme::segmented_button(is_selected, disabled));
        if !disabled {
            btn = btn.on_press(KeyBindingsEvent::ToggleModifier(slot));
        }
        mods_row = mods_row.push(btn);
    }

    section = section.push(column![mods_header, mods_row].spacing(6).width(Fill));
    section.into()
}

fn view_fn_section<'a>(
    binding: &KeyBinding,
    active_layer: Layer,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let is_fn = matches!(binding, KeyBinding::Fn);
    let disabled = locked || active_layer == Layer::Fn;

    let mut btn = button(text(s.kb_fn_assign_cta).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([9, 12]))
        .style(theme::segmented_button(is_fn, disabled));
    if !disabled {
        btn = btn.on_press(KeyBindingsEvent::AssignFn);
    }

    let hint = if active_layer == Layer::Fn {
        s.kb_fn_disabled_hint
    } else {
        s.kb_fn_description
    };

    container(
        column![text(hint).size(12).font(FONT_UI).color(AG_TEXT_MUTED), btn,]
            .spacing(8)
            .width(Fill),
    )
    .width(Fill)
    .padding(10)
    .style(theme::recessed_card_container)
    .into()
}

fn view_media_section<'a>(
    binding: &KeyBinding,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let mut grid = column![].spacing(6).width(Fill);
    for pair in MediaAction::ALL.chunks(2) {
        let mut r = row![].spacing(6).width(Fill);
        for &action in pair {
            let selected = matches!(binding, KeyBinding::Media { action: cur } if *cur == action);
            let mut btn = button(text(s.media_name(action)).size(11).font(if selected {
                FONT_UI_MEDIUM
            } else {
                FONT_UI
            }))
            .width(Fill)
            .padding(Padding::from([7, 8]))
            .style(theme::effect_tile_button(selected, locked));
            if !locked {
                btn = btn.on_press(KeyBindingsEvent::PickMedia(action));
            }
            r = r.push(btn);
        }
        if pair.len() == 1 {
            r = r.push(space::horizontal().width(Fill));
        }
        grid = grid.push(r);
    }
    grid.into()
}

fn view_mouse_section<'a>(
    binding: &KeyBinding,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let mut grid = column![].spacing(6).width(Fill);
    for pair in MouseAction::ALL.chunks(2) {
        let mut r = row![].spacing(6).width(Fill);
        for &action in pair {
            let selected = matches!(binding, KeyBinding::Mouse { action: cur } if *cur == action);
            let mut btn = button(text(s.mouse_name(action)).size(11).font(if selected {
                FONT_UI_MEDIUM
            } else {
                FONT_UI
            }))
            .width(Fill)
            .padding(Padding::from([7, 8]))
            .style(theme::effect_tile_button(selected, locked));
            if !locked {
                btn = btn.on_press(KeyBindingsEvent::PickMouse(action));
            }
            r = r.push(btn);
        }
        if pair.len() == 1 {
            r = r.push(space::horizontal().width(Fill));
        }
        grid = grid.push(r);
    }
    grid.into()
}

fn view_macro_section<'a>(
    binding: &KeyBinding,
    layers: &ProfileLayers,
    active_layer: Layer,
    selected_key: PhysicalKey,
    macros: &'a MacroLibrary,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let used_slots = layers.used_macro_slot_count();
    let can_bind = layers.can_bind_macro(active_layer, selected_key);

    let budget_header = row![
        text(s.kb_cat_macro)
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
        .color(if used_slots >= MAX_MACRO_SLOTS {
            STATUS_WARN
        } else {
            AG_TEXT
        }),
    ]
    .width(Fill);

    let mut col = column![budget_header].spacing(8).width(Fill);

    if !can_bind {
        col = col.push(
            container(
                text(s.kb_macro_limit_reached)
                    .size(11)
                    .font(FONT_UI_MEDIUM)
                    .color(STATUS_WARN),
            )
            .width(Fill)
            .padding(Padding::from([8, 10]))
            .style(theme::warning_banner_container),
        );
    }

    if macros.is_empty() {
        col = col.push(
            container(
                text(s.kb_macro_empty)
                    .size(12)
                    .font(FONT_UI)
                    .color(AG_TEXT_MUTED),
            )
            .width(Fill)
            .padding(10)
            .style(theme::recessed_card_container),
        );
    } else {
        for m in &macros.0 {
            let selected = matches!(binding, KeyBinding::Macro { macro_id } if *macro_id == m.id);
            let disabled = locked || !can_bind;
            let mut btn = button(
                row![
                    text(&m.name)
                        .size(12)
                        .font(if selected { FONT_UI_MEDIUM } else { FONT_UI }),
                    space::horizontal(),
                    text(format!("{}/62", m.events.len()))
                        .size(11)
                        .font(FONT_MONO)
                        .color(AG_TEXT_MUTED),
                ]
                .align_y(Alignment::Center)
                .width(Fill),
            )
            .width(Fill)
            .padding(Padding::from([8, 10]))
            .style(theme::effect_tile_button(selected, disabled));
            if !disabled {
                btn = btn.on_press(KeyBindingsEvent::PickMacro(m.id));
            }
            col = col.push(btn);
        }
    }

    col.into()
}
