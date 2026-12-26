//! Screen 3 (`Remapeamento` / `Key Bindings`) state, Variant A stage overlay builder,
//! and inspector view.

use hhailstorm_core::domain::{
    ComboModifiers, HidModifier, KeyBinding, Layer, MAX_COMBO_MODIFIERS, MAX_MACRO_SLOTS,
    MacroLibrary, MediaAction, MouseAction, ProfileLayers,
};
use hhailstorm_core::hid_keys::{
    HidKeyCategory, hid_usage_label, hid_usage_short_label, search_hid_keys,
};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};
use iced::widget::{button, column, container, row, scrollable, space, text, text_input};
use iced::{Alignment, Border, Color, Element, Fill, Length, Padding, Shadow, Theme};
use uuid::Uuid;

pub use crate::hid_capture::iced_key_to_hid_usage;
use crate::i18n::Strings;
use crate::stage::{BadgeCategory, KeyBadge, KeyOverlay};
use crate::theme::{
    self, AG_CARD, AG_ELEVATED, AG_HOVER, AG_TEXT, AG_TEXT_MUTED, FONT_MONO, FONT_UI,
    FONT_UI_MEDIUM, FONT_UI_SEMIBOLD, STATUS_WARN,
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
    pub(crate) const ALL: [ModifierSlot; 4] = [Self::Ctrl, Self::Shift, Self::Alt, Self::Win];

    pub(crate) const fn hid_modifier(self, side: ModifierSide) -> HidModifier {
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

    pub(crate) const fn matches(self, m: HidModifier) -> bool {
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

    pub(crate) const fn base_label(self) -> &'static str {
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

    pub(crate) const fn hovered_key(&self) -> Option<PhysicalKey> {
        self.hovered_key
    }

    pub const fn is_capturing(&self) -> bool {
        self.capturing_key
    }

    pub(crate) const fn active_category(&self) -> BindingCategoryTab {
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

    pub(crate) fn set_hovered(&mut self, key: Option<PhysicalKey>) {
        self.hovered_key = key;
    }

    pub(crate) fn cancel_capture(&mut self) -> bool {
        if self.capturing_key {
            self.capturing_key = false;
            true
        } else {
            false
        }
    }

    pub(crate) fn collapse_popups(&mut self) {
        self.capturing_key = false;
        self.dropdown_open = false;
    }

    pub(crate) fn select_key(&mut self, key: PhysicalKey, layers: &ProfileLayers) {
        self.selected_key = key;
        self.collapse_popups();
        self.sync_from_layers(layers);
    }

    pub(crate) fn sync_from_layers(&mut self, layers: &ProfileLayers) {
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
    pub(crate) fn update(&mut self, event: KeyBindingsEvent, layers: &mut ProfileLayers) -> bool {
        match event {
            KeyBindingsEvent::SelectLayer(layer) => {
                if self.active_layer != layer {
                    self.active_layer = layer;
                    self.collapse_popups();
                    if layer == Layer::Fn && self.active_category == BindingCategoryTab::Fn {
                        self.active_category = BindingCategoryTab::KeyCombo;
                    }
                    self.sync_from_layers(layers);
                }
                false
            }
            KeyBindingsEvent::ResetLayer => {
                self.collapse_popups();
                if layers.layer(self.active_layer).is_empty() {
                    return false;
                }
                layers.reset_layer(self.active_layer);
                self.sync_from_layers(layers);
                true
            }
            KeyBindingsEvent::SelectCategory(cat) => {
                if self.is_selected_key_locked()
                    || (cat == BindingCategoryTab::Fn && self.active_layer == Layer::Fn)
                {
                    return false;
                }
                self.active_category = cat;
                self.collapse_popups();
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
                self.collapse_popups();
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

                // Only fall back to the key's factory usage when the key is currently Default;
                // if a bare modifier or non-key action is bound, wait for a target key pick.
                let current_is_default =
                    layers.binding(self.active_layer, self.selected_key) == KeyBinding::Default;
                let target_usage = self
                    .pending_usage
                    .filter(|&u| u != 0 && HidModifier::from_usage(u).is_none())
                    .or_else(|| {
                        current_is_default
                            .then(|| self.selected_key.factory_hid_usage())
                            .flatten()
                            .filter(|&u| HidModifier::from_usage(u).is_none())
                    });

                let Some(usage) = target_usage else {
                    return false;
                };
                self.pending_usage = Some(usage);
                self.apply_pending_key_or_combo(usage, layers)
            }
            KeyBindingsEvent::AssignFn => {
                if self.active_layer == Layer::Fn {
                    return false;
                }
                self.commit_non_key_binding(layers, KeyBinding::Fn)
            }
            KeyBindingsEvent::PickMedia(action) => {
                self.commit_non_key_binding(layers, KeyBinding::Media { action })
            }
            KeyBindingsEvent::PickMouse(action) => {
                self.commit_non_key_binding(layers, KeyBinding::Mouse { action })
            }
            KeyBindingsEvent::PickMacro(macro_id) => {
                if !layers.can_bind_macro(self.active_layer, self.selected_key) {
                    return false;
                }
                self.commit_non_key_binding(layers, KeyBinding::Macro { macro_id })
            }
            KeyBindingsEvent::DisableKey => {
                self.commit_non_key_binding(layers, KeyBinding::Disabled)
            }
            KeyBindingsEvent::ResetKey => {
                if self.is_selected_key_locked() {
                    return false;
                }
                self.collapse_popups();
                let changed = self.set_binding_if_changed(layers, KeyBinding::Default);
                self.sync_from_layers(layers);
                changed
            }
        }
    }

    fn commit_non_key_binding(&mut self, layers: &mut ProfileLayers, binding: KeyBinding) -> bool {
        if self.is_selected_key_locked() {
            return false;
        }
        self.collapse_popups();
        self.pending_modifiers.clear();
        self.pending_usage = None;
        self.set_binding_if_changed(layers, binding)
    }

    fn assign_key_or_combo(&mut self, usage: u8, layers: &mut ProfileLayers) -> bool {
        if HidModifier::from_usage(usage).is_some() {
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
pub(crate) fn build_stage_overlays(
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
    macros
        .get(macro_id)
        .map(|m| crate::stage::truncate_macro_badge(&m.name))
        .unwrap_or_else(|| "Mac".to_string())
}

pub(crate) fn binding_summary(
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
            .get(*macro_id)
            .map(|m| format!("Macro: {}", m.name))
            .unwrap_or_else(|| "Macro".to_string()),
        KeyBinding::Disabled => s.kb_disabled_label.to_string(),
    }
}

/// Renders the header + scrollable body for Screen 3 (`Remapeamento`).
pub(crate) fn view_inspector<'a>(
    state: &'a KeyBindingsState,
    layers: &'a ProfileLayers,
    macros: &'a MacroLibrary,
    s: Strings,
    locked_by_apply: bool,
) -> (Element<'a, KeyBindingsEvent>, Element<'a, KeyBindingsEvent>) {
    let active_layer = state.active_layer();
    let has_custom_bindings = !layers.layer(active_layer).is_empty();

    // 1. Header: title + Restaurar Camada
    let can_reset_layer = has_custom_bindings && !locked_by_apply;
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
        BindingCategoryTab::Media => view_action_grid(
            &MediaAction::ALL,
            |action| matches!(&binding, KeyBinding::Media { action: cur } if *cur == action),
            |action| s.media_name(action),
            KeyBindingsEvent::PickMedia,
            locked_by_apply,
        ),
        BindingCategoryTab::Mouse => view_action_grid(
            &MouseAction::ALL,
            |action| matches!(&binding, KeyBinding::Mouse { action: cur } if *cur == action),
            |action| s.mouse_name(action),
            KeyBindingsEvent::PickMouse,
            locked_by_apply,
        ),
        BindingCategoryTab::Macro => {
            view_macro_section(state, &binding, layers, macros, s, locked_by_apply)
        }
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
            .style(theme::nested_text_input(true));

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
                    .style(nested_row_button(selected, false))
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
                scrollable(results_col)
                    .height(Length::Fixed(180.0))
                    .style(theme::dark_scrollable),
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
    _binding: &KeyBinding,
    active_layer: Layer,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let disabled = locked || active_layer == Layer::Fn;

    let mut btn = button(text(s.kb_fn_assign_cta).size(12).font(FONT_UI_MEDIUM))
        .width(Fill)
        .padding(Padding::from([9, 12]))
        .style(theme::nested_button(!disabled));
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

fn view_action_grid<'a, T: Copy>(
    items: &[T],
    is_selected: impl Fn(T) -> bool,
    label_of: impl Fn(T) -> &'static str,
    on_pick: impl Fn(T) -> KeyBindingsEvent,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let mut grid = column![].spacing(6).width(Fill);
    for pair in items.chunks(2) {
        let mut r = row![].spacing(6).width(Fill);
        for &item in pair {
            let selected = is_selected(item);
            let mut btn = button(text(label_of(item)).size(11).font(if selected {
                FONT_UI_MEDIUM
            } else {
                FONT_UI
            }))
            .width(Fill)
            .padding(Padding::from([7, 8]))
            .style(theme::effect_tile_button(selected, locked));
            if !locked {
                btn = btn.on_press(on_pick(item));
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
    state: &KeyBindingsState,
    binding: &KeyBinding,
    layers: &ProfileLayers,
    macros: &'a MacroLibrary,
    s: Strings,
    locked: bool,
) -> Element<'a, KeyBindingsEvent> {
    let used_slots = layers.used_macro_slot_count();
    let can_bind = layers.can_bind_macro(state.active_layer(), state.selected_key());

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
        let mut rows_col = column![].spacing(6).width(Fill);
        for m in macros.ordered() {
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
            .style(nested_row_button(selected, disabled));
            if !disabled {
                btn = btn.on_press(KeyBindingsEvent::PickMacro(m.id));
            }
            rows_col = rows_col.push(btn);
        }
        col = col.push(
            container(rows_col)
                .width(Fill)
                .padding(8)
                .style(theme::recessed_card_container),
        );
    }

    col.into()
}

/// Level-3 borderless row/tile button nested inside a `#08080A` card (`#131316` rest, `#1A1B20` selected).
fn nested_row_button(
    selected: bool,
    disabled: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let bg = if selected {
            AG_ELEVATED
        } else if disabled {
            Color { a: 0.50, ..AG_CARD }
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            AG_HOVER
        } else {
            AG_CARD
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if disabled { AG_TEXT_MUTED } else { AG_TEXT },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}
