//! Core domain types for Husky Hailstorm 65% ABNT2 host-side configuration.
//!
//! Terminology strictly follows `GLOSSARY.md`.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use thiserror::Error;
use uuid::Uuid;

use crate::matrix::{PHYSICAL_KEYS, PhysicalKey};

pub const MAX_BRIGHTNESS: u8 = 4;
pub const MAX_SPEED: u8 = 4;
pub const MAX_COMBO_MODIFIERS: usize = 2;
pub const MAX_MACRO_SLOTS: usize = 10;
pub const MAX_MACRO_EVENTS: usize = 62;
pub const MAX_MACRO_DELAY_MS: u16 = 9999;
pub const DEFAULT_FIXED_MACRO_DELAY_MS: u16 = 20;
pub const MIN_MACRO_REPEAT_COUNT: u8 = 2;
pub const MAX_DRAFT_HISTORY: usize = 50;

/// RGB color serialized as `#RRGGBB` hex for clean human-readable JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub const BLACK: Self = Self::new(0, 0, 0);

    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn is_black(self) -> bool {
        self.r == 0 && self.g == 0 && self.b == 0
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() != 6 || !hex.is_ascii() {
            return None;
        }
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }
}

impl fmt::Display for RgbColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

impl Serialize for RgbColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for RgbColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        Self::from_hex(&s)
            .ok_or_else(|| de::Error::invalid_value(de::Unexpected::Str(&s), &"#RRGGBB hex color"))
    }
}

/// 6 curated preset swatches from `docs/design/ui-spec.md` §4.2.
pub const PRESET_COLORS: [RgbColor; 6] = [
    RgbColor::new(0xFF, 0xFF, 0xFF), // Pure White
    RgbColor::new(0x38, 0xBD, 0xF8), // Ice Cyan
    RgbColor::new(0x63, 0x66, 0xF1), // Electric Indigo
    RgbColor::new(0xA8, 0x55, 0xF7), // Violet
    RgbColor::new(0xF4, 0x3F, 0x5E), // Coral Red
    RgbColor::new(0xF5, 0x9E, 0x0B), // Amber
];

/// All 15 firmware-verified Lighting Effects for the Husky Hailstorm 65% ABNT2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingEffect {
    Static,
    Breath,
    Wave,
    Neon,
    Radar,
    Reactive,
    Aurora,
    Ripple,
    Twinkle,
    Custom,
    Cross,
    SpeedRespond,
    AutoRipple,
    Striation,
    Fireworks,
}

impl LightingEffect {
    pub const ALL: [LightingEffect; 15] = [
        LightingEffect::Static,
        LightingEffect::Breath,
        LightingEffect::Wave,
        LightingEffect::Neon,
        LightingEffect::Radar,
        LightingEffect::Reactive,
        LightingEffect::Aurora,
        LightingEffect::Ripple,
        LightingEffect::Twinkle,
        LightingEffect::Custom,
        LightingEffect::Cross,
        LightingEffect::SpeedRespond,
        LightingEffect::AutoRipple,
        LightingEffect::Striation,
        LightingEffect::Fireworks,
    ];

    pub const fn wire_id(self) -> u8 {
        match self {
            Self::Static => 0,
            Self::Breath => 1,
            Self::Wave => 2,
            Self::Neon => 3,
            Self::Radar => 4,
            Self::Reactive => 6,
            Self::Aurora => 7,
            Self::Ripple => 8,
            Self::Twinkle => 9,
            Self::Custom => 10,
            Self::Cross => 11,
            Self::SpeedRespond => 12,
            Self::AutoRipple => 14,
            Self::Striation => 15,
            Self::Fireworks => 16,
        }
    }

    pub const fn from_wire_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(Self::Static),
            1 => Some(Self::Breath),
            2 => Some(Self::Wave),
            3 => Some(Self::Neon),
            4 => Some(Self::Radar),
            6 => Some(Self::Reactive),
            7 => Some(Self::Aurora),
            8 => Some(Self::Ripple),
            9 => Some(Self::Twinkle),
            10 => Some(Self::Custom),
            11 => Some(Self::Cross),
            12 => Some(Self::SpeedRespond),
            14 => Some(Self::AutoRipple),
            15 => Some(Self::Striation),
            16 => Some(Self::Fireworks),
            _ => None,
        }
    }

    pub const fn supports_speed(self) -> bool {
        !matches!(self, Self::Static | Self::Custom)
    }

    pub const fn supports_color_mode(self) -> bool {
        !matches!(self, Self::Static | Self::Custom)
    }

    pub const fn supports_fixed_color(self) -> bool {
        !matches!(self, Self::Custom)
    }
}

/// Color mode for animated Lighting Effects (`Cor Fixa` vs `Arco-íris`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorMode {
    Fixed,
    Rainbow,
}

/// Sparse Per-Key Map assigning individual RGB colors to Physical Keys.
///
/// Invariant: `#000000` (unlit) keys are omitted from the map and from JSON serialization.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PerKeyMap(pub BTreeMap<PhysicalKey, RgbColor>);

impl PerKeyMap {
    pub fn get(&self, key: PhysicalKey) -> Option<RgbColor> {
        self.0.get(&key).copied().filter(|c| !c.is_black())
    }

    pub fn color_or_black(&self, key: PhysicalKey) -> RgbColor {
        self.get(key).unwrap_or(RgbColor::BLACK)
    }

    /// Sets a key's RGB color (removing it when `#000000`). Returns `true` if the map changed.
    pub fn set(&mut self, key: PhysicalKey, color: RgbColor) -> bool {
        if color.is_black() {
            self.0.remove(&key).is_some()
        } else {
            self.0.insert(key, color) != Some(color)
        }
    }

    /// Clears all keys to `#000000`. Returns `true` if any key was lit.
    pub fn clear(&mut self) -> bool {
        if self.is_empty() {
            self.0.clear();
            false
        } else {
            self.0.clear();
            true
        }
    }

    /// Paints all 69 Physical Keys with `color` (or clears when `#000000`).
    /// Returns `true` if the map changed.
    pub fn fill_all(&mut self, color: RgbColor) -> bool {
        if color.is_black() {
            return self.clear();
        }
        let mut changed = false;
        for meta in &PHYSICAL_KEYS {
            if self.0.insert(meta.key, color) != Some(color) {
                changed = true;
            }
        }
        changed
    }

    pub fn lit_count(&self) -> usize {
        self.0.values().filter(|c| !c.is_black()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.lit_count() == 0
    }
}

impl Serialize for PerKeyMap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let len = self.lit_count();
        let mut map = serializer.serialize_map(Some(len))?;
        for (&key, &color) in &self.0 {
            if !color.is_black() {
                map.serialize_entry(&key, &color)?;
            }
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for PerKeyMap {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut raw = BTreeMap::<PhysicalKey, RgbColor>::deserialize(deserializer)?;
        raw.retain(|_, color| !color.is_black());
        Ok(Self(raw))
    }
}

/// Complete visual illumination configuration of a Profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lighting {
    pub effect: LightingEffect,
    pub brightness: u8,
    pub speed: u8,
    pub color_mode: ColorMode,
    pub color: RgbColor,
    #[serde(default)]
    pub per_key: PerKeyMap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLighting {
    effect: LightingEffect,
    brightness: u8,
    speed: u8,
    color_mode: ColorMode,
    color: RgbColor,
    #[serde(default)]
    per_key: PerKeyMap,
}

impl<'de> Deserialize<'de> for Lighting {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawLighting::deserialize(deserializer)?;
        if raw.brightness > MAX_BRIGHTNESS {
            return Err(de::Error::custom(format!(
                "lighting brightness {} out of range (expected 0..={MAX_BRIGHTNESS})",
                raw.brightness
            )));
        }
        if raw.speed > MAX_SPEED {
            return Err(de::Error::custom(format!(
                "lighting speed {} out of range (expected 0..={MAX_SPEED})",
                raw.speed
            )));
        }
        Ok(Self {
            effect: raw.effect,
            brightness: raw.brightness,
            speed: raw.speed,
            color_mode: raw.color_mode,
            color: raw.color,
            per_key: raw.per_key,
        })
    }
}

impl Lighting {
    /// Verified factory baseline Lighting (`Wave`, rainbow, 75% brightness, level 3 speed).
    pub fn factory_default() -> Self {
        Self {
            effect: LightingEffect::Wave,
            brightness: 3,
            speed: 2,
            color_mode: ColorMode::Rainbow,
            color: PRESET_COLORS[0],
            per_key: PerKeyMap::default(),
        }
    }

    pub const fn is_led_on(&self) -> bool {
        self.brightness > 0
    }

    pub const fn clamped_brightness(&self) -> u8 {
        if self.brightness > MAX_BRIGHTNESS {
            MAX_BRIGHTNESS
        } else {
            self.brightness
        }
    }

    pub const fn clamped_speed(&self) -> u8 {
        if self.speed > MAX_SPEED {
            MAX_SPEED
        } else {
            self.speed
        }
    }

    /// Wire `colourful` flag: forced `false` (`0`) on `Static` and `Custom`.
    pub const fn effective_colourful(&self) -> bool {
        self.effect.supports_color_mode() && matches!(self.color_mode, ColorMode::Rainbow)
    }
}

/// Active modifier layer on the Keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    Base,
    Fn,
}

impl Layer {
    pub const fn wire_byte(self) -> u8 {
        match self {
            Self::Base => 0x00,
            Self::Fn => 0x02,
        }
    }
}

/// Domain validation errors for Key Bindings and Layer configuration.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeyBindingError {
    #[error("combo must specify at least 1 modifier")]
    EmptyComboModifiers,
    #[error("combo supports at most {MAX_COMBO_MODIFIERS} modifiers (got {count})")]
    TooManyModifiers { count: usize },
    #[error("duplicate modifier {0:?} in combo")]
    DuplicateModifier(HidModifier),
    #[error("invalid HID usage 0x{0:02X}")]
    InvalidHidUsage(u8),
    #[error("Fn binding is disallowed on the FN Layer")]
    FnDisallowedOnFnLayer,
    #[error("Physical Key {} is firmware-reserved on the FN Layer", .0.slug())]
    ReservedFnKey(PhysicalKey),
    #[error("active Profile already uses all {limit} Macro Slots")]
    MacroSlotLimitReached { limit: usize },
}

/// Standard USB HID modifier usages (`0xE0..=0xE7`) in ascending wire order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum HidModifier {
    LeftCtrl = 0xE0,
    LeftShift = 0xE1,
    LeftAlt = 0xE2,
    LeftWin = 0xE3,
    RightCtrl = 0xE4,
    RightShift = 0xE5,
    RightAlt = 0xE6,
    RightWin = 0xE7,
}

impl HidModifier {
    pub const fn usage(self) -> u8 {
        self as u8
    }

    pub const fn from_usage(usage: u8) -> Option<Self> {
        match usage {
            0xE0 => Some(Self::LeftCtrl),
            0xE1 => Some(Self::LeftShift),
            0xE2 => Some(Self::LeftAlt),
            0xE3 => Some(Self::LeftWin),
            0xE4 => Some(Self::RightCtrl),
            0xE5 => Some(Self::RightShift),
            0xE6 => Some(Self::RightAlt),
            0xE7 => Some(Self::RightWin),
            _ => None,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LeftCtrl => "LCtrl",
            Self::LeftShift => "LShift",
            Self::LeftAlt => "LAlt",
            Self::LeftWin => "LWin",
            Self::RightCtrl => "RCtrl",
            Self::RightShift => "RShift",
            Self::RightAlt => "RAlt",
            Self::RightWin => "RWin",
        }
    }

    pub const fn compact_badge(self) -> &'static str {
        match self {
            Self::LeftCtrl => "C",
            Self::LeftShift => "S",
            Self::LeftAlt => "A",
            Self::LeftWin => "W",
            Self::RightCtrl => "RC",
            Self::RightShift => "RS",
            Self::RightAlt => "RA",
            Self::RightWin => "RW",
        }
    }
}

/// Validated 1-to-2 modifier set for `0x18` Combo bindings, enforcing `mod1 < mod2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ComboModifiers {
    mod1: HidModifier,
    mod2: Option<HidModifier>,
}

impl ComboModifiers {
    pub const fn one(mod1: HidModifier) -> Self {
        Self { mod1, mod2: None }
    }

    pub fn two(a: HidModifier, b: HidModifier) -> Result<Self, KeyBindingError> {
        if a == b {
            return Err(KeyBindingError::DuplicateModifier(a));
        }
        let (mod1, mod2) = if a < b { (a, b) } else { (b, a) };
        Ok(Self {
            mod1,
            mod2: Some(mod2),
        })
    }

    pub fn from_modifiers(mods: &[HidModifier]) -> Result<Self, KeyBindingError> {
        match mods {
            [] => Err(KeyBindingError::EmptyComboModifiers),
            [m1] => Ok(Self::one(*m1)),
            [a, b] => Self::two(*a, *b),
            many => Err(KeyBindingError::TooManyModifiers { count: many.len() }),
        }
    }

    pub const fn first(self) -> HidModifier {
        self.mod1
    }

    pub const fn second(self) -> Option<HidModifier> {
        self.mod2
    }

    pub fn as_vec(self) -> Vec<HidModifier> {
        match self.mod2 {
            Some(m2) => vec![self.mod1, m2],
            None => vec![self.mod1],
        }
    }
}

impl Serialize for ComboModifiers {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.as_vec().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ComboModifiers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mods = Vec::<HidModifier>::deserialize(deserializer)?;
        if mods.len() == 2 && mods[0] >= mods[1] {
            return Err(de::Error::custom(
                "combo modifiers must be strictly ordered with mod1 < mod2",
            ));
        }
        Self::from_modifiers(&mods).map_err(de::Error::custom)
    }
}

/// All 15 verified WitMod consumer/media actions (`[0x07, code, 0x00, 0x00]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaAction {
    VolumeUp,
    VolumeDown,
    Mute,
    PlayPause,
    NextTrack,
    PrevTrack,
    Stop,
    MediaPlayer,
    Search,
    BrowserHome,
    Calculator,
    MyComputer,
    Email,
    DisplayBrightnessUp,
    DisplayBrightnessDown,
}

impl MediaAction {
    pub const ALL: [MediaAction; 15] = [
        Self::VolumeUp,
        Self::VolumeDown,
        Self::Mute,
        Self::PlayPause,
        Self::NextTrack,
        Self::PrevTrack,
        Self::Stop,
        Self::MediaPlayer,
        Self::Search,
        Self::BrowserHome,
        Self::Calculator,
        Self::MyComputer,
        Self::Email,
        Self::DisplayBrightnessUp,
        Self::DisplayBrightnessDown,
    ];

    pub const fn witmod_code(self) -> u8 {
        match self {
            Self::VolumeUp => 0x10,
            Self::VolumeDown => 0x11,
            Self::Mute => 0x12,
            Self::PlayPause => 0x13,
            Self::NextTrack => 0x14,
            Self::PrevTrack => 0x15,
            Self::Stop => 0x16,
            Self::MediaPlayer => 0x17,
            Self::Search => 0x20,
            Self::BrowserHome => 0x23,
            Self::Calculator => 0x30,
            Self::MyComputer => 0x32,
            Self::Email => 0x34,
            Self::DisplayBrightnessUp => 0x38,
            Self::DisplayBrightnessDown => 0x39,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::VolumeUp => "Vol+",
            Self::VolumeDown => "Vol-",
            Self::Mute => "Mute",
            Self::PlayPause => "Play",
            Self::NextTrack => "Next",
            Self::PrevTrack => "Prev",
            Self::Stop => "Stop",
            Self::MediaPlayer => "Media",
            Self::Search => "Srch",
            Self::BrowserHome => "Home",
            Self::Calculator => "Calc",
            Self::MyComputer => "PC",
            Self::Email => "Mail",
            Self::DisplayBrightnessUp => "Bri+",
            Self::DisplayBrightnessDown => "Bri-",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseAction {
    LeftClick,
    RightClick,
    MiddleClick,
    Back,
    Forward,
    WheelUp,
    WheelDown,
}

impl MouseAction {
    pub const ALL: [MouseAction; 7] = [
        Self::LeftClick,
        Self::RightClick,
        Self::MiddleClick,
        Self::Back,
        Self::Forward,
        Self::WheelUp,
        Self::WheelDown,
    ];

    pub const fn wire_entry(self) -> [u8; 4] {
        match self {
            Self::LeftClick => [0x12, 0x00, 0x01, 0x00],
            Self::RightClick => [0x12, 0x00, 0x02, 0x00],
            Self::MiddleClick => [0x12, 0x00, 0x04, 0x00],
            Self::Back => [0x12, 0x00, 0x08, 0x00],
            Self::Forward => [0x12, 0x00, 0x10, 0x00],
            Self::WheelUp => [0x12, 0x01, 0x01, 0x00],
            Self::WheelDown => [0x12, 0x01, 0xFF, 0x00],
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::LeftClick => "M1",
            Self::RightClick => "M2",
            Self::MiddleClick => "M3",
            Self::Back => "M4",
            Self::Forward => "M5",
            Self::WheelUp => "Whl↑",
            Self::WheelDown => "Whl↓",
        }
    }
}

/// Assigned action for a Physical Key on a Layer (all 8 firmware-verified categories).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum KeyBinding {
    Default,
    Standard {
        usage: u8,
    },
    Combo {
        modifiers: ComboModifiers,
        usage: u8,
    },
    Fn,
    Media {
        action: MediaAction,
    },
    Mouse {
        action: MouseAction,
    },
    Macro {
        macro_id: Uuid,
    },
    Disabled,
}

impl KeyBinding {
    pub fn standard(usage: u8) -> Result<Self, KeyBindingError> {
        if usage == 0 {
            return Err(KeyBindingError::InvalidHidUsage(usage));
        }
        Ok(Self::Standard { usage })
    }

    pub fn combo(modifiers: ComboModifiers, usage: u8) -> Result<Self, KeyBindingError> {
        if usage == 0 || HidModifier::from_usage(usage).is_some() {
            return Err(KeyBindingError::InvalidHidUsage(usage));
        }
        Ok(Self::Combo { modifiers, usage })
    }
}

/// Sparse non-default Key Bindings keyed by semantic Physical Key slug.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LayerMap(pub BTreeMap<PhysicalKey, KeyBinding>);

impl LayerMap {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, key: PhysicalKey) -> Option<&KeyBinding> {
        self.0.get(&key)
    }
}

/// Sparse Base Layer (`layers.base`) and FN Layer (`layers.fn`) Key Binding storage.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ProfileLayers {
    #[serde(default)]
    pub base: LayerMap,
    #[serde(default, rename = "fn")]
    pub fn_layer: LayerMap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfileLayers {
    #[serde(default)]
    base: LayerMap,
    #[serde(default, rename = "fn")]
    fn_layer: LayerMap,
}

impl<'de> Deserialize<'de> for ProfileLayers {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut raw = RawProfileLayers::deserialize(deserializer)?;
        raw.base.0.retain(|_, b| *b != KeyBinding::Default);
        raw.fn_layer.0.retain(|_, b| *b != KeyBinding::Default);
        let layers = Self {
            base: raw.base,
            fn_layer: raw.fn_layer,
        };
        layers.validate().map_err(de::Error::custom)?;
        Ok(layers)
    }
}

impl ProfileLayers {
    pub fn layer(&self, layer: Layer) -> &LayerMap {
        match layer {
            Layer::Base => &self.base,
            Layer::Fn => &self.fn_layer,
        }
    }

    fn layer_mut(&mut self, layer: Layer) -> &mut LayerMap {
        match layer {
            Layer::Base => &mut self.base,
            Layer::Fn => &mut self.fn_layer,
        }
    }

    pub fn binding(&self, layer: Layer, key: PhysicalKey) -> KeyBinding {
        self.layer(layer)
            .get(key)
            .cloned()
            .unwrap_or(KeyBinding::Default)
    }

    fn validate_entry(
        layer: Layer,
        key: PhysicalKey,
        binding: &KeyBinding,
    ) -> Result<(), KeyBindingError> {
        if layer == Layer::Fn && key.is_factory_fn_reserved() {
            return Err(KeyBindingError::ReservedFnKey(key));
        }
        if layer == Layer::Fn && matches!(binding, KeyBinding::Fn) {
            return Err(KeyBindingError::FnDisallowedOnFnLayer);
        }
        match binding {
            KeyBinding::Standard { usage: 0 } => Err(KeyBindingError::InvalidHidUsage(0)),
            KeyBinding::Combo { usage, .. }
                if *usage == 0 || HidModifier::from_usage(*usage).is_some() =>
            {
                Err(KeyBindingError::InvalidHidUsage(*usage))
            }
            _ => Ok(()),
        }
    }

    pub fn set_binding(
        &mut self,
        layer: Layer,
        key: PhysicalKey,
        binding: KeyBinding,
    ) -> Result<(), KeyBindingError> {
        Self::validate_entry(layer, key, &binding)?;
        if matches!(binding, KeyBinding::Macro { .. }) && !self.can_bind_macro(layer, key) {
            return Err(KeyBindingError::MacroSlotLimitReached {
                limit: MAX_MACRO_SLOTS,
            });
        }

        if binding == KeyBinding::Default {
            self.layer_mut(layer).0.remove(&key);
        } else {
            self.layer_mut(layer).0.insert(key, binding);
        }
        Ok(())
    }

    pub fn reset_layer(&mut self, layer: Layer) {
        self.layer_mut(layer).0.clear();
    }

    /// Returns `true` if at least one Physical Key on Base Layer resolves to `Fn`.
    pub fn has_base_fn_binding(&self) -> bool {
        PHYSICAL_KEYS
            .iter()
            .any(|meta| match self.binding(Layer::Base, meta.key) {
                KeyBinding::Fn => true,
                KeyBinding::Default => meta.key == PhysicalKey::Fn,
                _ => false,
            })
    }

    /// Deterministic Macro Slot allocation across Base Layer then FN Layer in ascending `pos` order.
    pub fn macro_slot_assignments(&self) -> Vec<(Layer, PhysicalKey, Uuid)> {
        let mut slots = Vec::new();
        for layer in [Layer::Base, Layer::Fn] {
            for meta in &PHYSICAL_KEYS {
                if layer == Layer::Fn && meta.factory_fn_reserved {
                    continue;
                }
                if let Some(KeyBinding::Macro { macro_id }) = self.layer(layer).get(meta.key) {
                    slots.push((layer, meta.key, *macro_id));
                }
            }
        }
        slots
    }

    pub fn used_macro_slot_count(&self) -> usize {
        self.macro_slot_assignments().len()
    }

    pub fn can_bind_macro(&self, layer: Layer, key: PhysicalKey) -> bool {
        if layer == Layer::Fn && key.is_factory_fn_reserved() {
            return false;
        }
        matches!(self.layer(layer).get(key), Some(KeyBinding::Macro { .. }))
            || self.used_macro_slot_count() < MAX_MACRO_SLOTS
    }

    pub fn custom_binding_count(&self) -> usize {
        self.base.len() + self.fn_layer.len()
    }

    /// Returns `true` if any Key Binding on Base Layer or FN Layer references `macro_id`.
    pub fn references_macro(&self, macro_id: Uuid) -> bool {
        self.base
            .0
            .values()
            .chain(self.fn_layer.0.values())
            .any(|b| matches!(b, KeyBinding::Macro { macro_id: id } if *id == macro_id))
    }

    /// Returns all `(Layer, PhysicalKey)` triggers bound to `macro_id` in deterministic
    /// Base Layer then FN Layer `pos` order.
    pub fn keys_bound_to_macro(&self, macro_id: Uuid) -> Vec<(Layer, PhysicalKey)> {
        self.macro_slot_assignments()
            .into_iter()
            .filter_map(|(layer, key, id)| (id == macro_id).then_some((layer, key)))
            .collect()
    }

    /// Reverts every Key Binding referencing `macro_id` across both Layers back to `Default`.
    /// Returns `true` if at least one binding was reverted.
    pub fn remove_macro_references(&mut self, macro_id: Uuid) -> bool {
        let before = self.custom_binding_count();
        self.base
            .0
            .retain(|_, b| !matches!(b, KeyBinding::Macro { macro_id: id } if *id == macro_id));
        self.fn_layer
            .0
            .retain(|_, b| !matches!(b, KeyBinding::Macro { macro_id: id } if *id == macro_id));
        self.custom_binding_count() != before
    }

    /// Reverts every Macro Key Binding whose `macro_id` is absent from `macros` back to `Default`.
    /// Returns the number of bindings reverted.
    pub fn remove_dangling_macro_references(&mut self, macros: &MacroLibrary) -> usize {
        let before = self.custom_binding_count();
        let keep = |binding: &KeyBinding| match binding {
            KeyBinding::Macro { macro_id } => macros.get(*macro_id).is_some(),
            _ => true,
        };
        self.base.0.retain(|_, binding| keep(binding));
        self.fn_layer.0.retain(|_, binding| keep(binding));
        before - self.custom_binding_count()
    }

    pub fn validate(&self) -> Result<(), KeyBindingError> {
        for (layer, map) in [(Layer::Base, &self.base), (Layer::Fn, &self.fn_layer)] {
            for (&key, binding) in &map.0 {
                Self::validate_entry(layer, key, binding)?;
            }
        }
        if self.used_macro_slot_count() > MAX_MACRO_SLOTS {
            return Err(KeyBindingError::MacroSlotLimitReached {
                limit: MAX_MACRO_SLOTS,
            });
        }
        Ok(())
    }
}

/// Domain validation and encoding errors for Macros and Macro Slots.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MacroError {
    #[error("Macro name cannot be empty")]
    EmptyName,
    #[error("Macro must contain at least 1 Macro Event (1..={MAX_MACRO_EVENTS})")]
    EmptyEvents,
    #[error("Macro supports at most {MAX_MACRO_EVENTS} Macro Events (got {count})")]
    TooManyEvents { count: usize },
    #[error("invalid keyboard HID usage 0x{0:02X} in Macro Event")]
    InvalidKeyUsage(u8),
    #[error("Repeat Playback Mode count must be in {MIN_MACRO_REPEAT_COUNT}..=255 (got {0})")]
    InvalidRepeatCount(u8),
    #[error("Macro Slot {0} out of range (must be 0..10)")]
    SlotOutOfRange(u8),
    #[error("Profile exceeds {MAX_MACRO_SLOTS} Macro Slots (got {count})")]
    TooManyMacroSlots { count: usize },
    #[error("referenced Macro {macro_id} was not found in the Macro Library")]
    MissingMacro { macro_id: Uuid },
}

/// Primary mouse buttons supported inside firmware `0x19` Macro Events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroMouseButton {
    Left,
    Right,
    Middle,
}

impl MacroMouseButton {
    pub const ALL: [MacroMouseButton; 3] = [Self::Left, Self::Right, Self::Middle];

    pub const fn wire_code(self) -> u8 {
        match self {
            Self::Left => 0x01,
            Self::Right => 0x02,
            Self::Middle => 0x04,
        }
    }
}

/// Repetition rule governing how a Macro executes on the Keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlaybackMode {
    PlayOnce,
    Repeat { count: u8 },
    Toggle,
    WhileHeld,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawPlaybackMode {
    PlayOnce,
    Repeat { count: u8 },
    Toggle,
    WhileHeld,
}

impl<'de> Deserialize<'de> for PlaybackMode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mode = match RawPlaybackMode::deserialize(deserializer)? {
            RawPlaybackMode::PlayOnce => Self::PlayOnce,
            RawPlaybackMode::Repeat { count } => Self::Repeat { count },
            RawPlaybackMode::Toggle => Self::Toggle,
            RawPlaybackMode::WhileHeld => Self::WhileHeld,
        };
        mode.validate().map_err(de::Error::custom)?;
        Ok(mode)
    }
}

impl PlaybackMode {
    pub const fn validate(self) -> Result<(), MacroError> {
        match self {
            Self::Repeat { count } if count < MIN_MACRO_REPEAT_COUNT => {
                Err(MacroError::InvalidRepeatCount(count))
            }
            _ => Ok(()),
        }
    }

    pub const fn wire_mode_and_repeat(self) -> Result<(u8, u8), MacroError> {
        match self {
            Self::PlayOnce => Ok((0x00, 1)),
            Self::Repeat { count } => {
                if count < MIN_MACRO_REPEAT_COUNT {
                    Err(MacroError::InvalidRepeatCount(count))
                } else {
                    Ok((0x01, count))
                }
            }
            Self::Toggle => Ok((0x02, 1)),
            Self::WhileHeld => Ok((0x03, 1)),
        }
    }
}

/// Single keyboard HID usage or primary mouse button target inside a Macro Event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MacroInput {
    Key { usage: u8 },
    Mouse { button: MacroMouseButton },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum RawMacroInput {
    Key { usage: u8 },
    Mouse { button: MacroMouseButton },
}

impl<'de> Deserialize<'de> for MacroInput {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let input = match RawMacroInput::deserialize(deserializer)? {
            RawMacroInput::Key { usage } => Self::Key { usage },
            RawMacroInput::Mouse { button } => Self::Mouse { button },
        };
        input.validate().map_err(de::Error::custom)?;
        Ok(input)
    }
}

impl MacroInput {
    pub const fn validate(self) -> Result<(), MacroError> {
        match self {
            Self::Key { usage: 0 } => Err(MacroError::InvalidKeyUsage(0)),
            Self::Key { .. } | Self::Mouse { .. } => Ok(()),
        }
    }
}

/// Single keyboard or primary mouse button press/release followed by a post-event delay (`0..=9999 ms`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MacroEvent {
    pub input: MacroInput,
    pub pressed: bool,
    pub delay_ms: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMacroEvent {
    input: MacroInput,
    pressed: bool,
    delay_ms: u16,
}

impl<'de> Deserialize<'de> for MacroEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawMacroEvent::deserialize(deserializer)?;
        raw.input.validate().map_err(de::Error::custom)?;
        Ok(Self {
            input: raw.input,
            pressed: raw.pressed,
            delay_ms: Self::clamp_delay(raw.delay_ms),
        })
    }
}

impl MacroEvent {
    pub const fn clamp_delay(delay_ms: u16) -> u16 {
        if delay_ms > MAX_MACRO_DELAY_MS {
            MAX_MACRO_DELAY_MS
        } else {
            delay_ms
        }
    }

    pub const fn key(usage: u8, pressed: bool, delay_ms: u16) -> Self {
        Self {
            input: MacroInput::Key { usage },
            pressed,
            delay_ms: Self::clamp_delay(delay_ms),
        }
    }

    pub const fn mouse(button: MacroMouseButton, pressed: bool, delay_ms: u16) -> Self {
        Self {
            input: MacroInput::Mouse { button },
            pressed,
            delay_ms: Self::clamp_delay(delay_ms),
        }
    }

    pub const fn validate(&self) -> Result<(), MacroError> {
        self.input.validate()
    }
}

/// Named sequence of 1..=62 Macro Events paired with a Playback Mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Macro {
    pub id: Uuid,
    pub name: String,
    pub playback_mode: PlaybackMode,
    pub events: Vec<MacroEvent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMacro {
    id: Uuid,
    name: String,
    playback_mode: PlaybackMode,
    events: Vec<MacroEvent>,
}

impl<'de> Deserialize<'de> for Macro {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawMacro::deserialize(deserializer)?;
        let m = Self {
            id: raw.id,
            name: raw.name,
            playback_mode: raw.playback_mode,
            events: raw.events,
        };
        m.validate().map_err(de::Error::custom)?;
        Ok(m)
    }
}

impl Macro {
    pub fn validate(&self) -> Result<(), MacroError> {
        if self.name.trim().is_empty() {
            return Err(MacroError::EmptyName);
        }
        self.playback_mode.validate()?;
        if self.events.is_empty() {
            return Err(MacroError::EmptyEvents);
        }
        if self.events.len() > MAX_MACRO_EVENTS {
            return Err(MacroError::TooManyEvents {
                count: self.events.len(),
            });
        }
        for ev in &self.events {
            ev.validate()?;
        }
        Ok(())
    }

    pub fn normalize_delays(&mut self) {
        for ev in &mut self.events {
            ev.delay_ms = MacroEvent::clamp_delay(ev.delay_ms);
        }
    }
}

/// Shared host-side collection of named Macros keyed by Macro UUID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroLibrary(pub BTreeMap<Uuid, Macro>);

impl MacroLibrary {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn get(&self, id: Uuid) -> Option<&Macro> {
        self.0.get(&id)
    }

    pub fn insert(&mut self, mut macro_def: Macro) -> Option<Macro> {
        macro_def.normalize_delays();
        self.0.insert(macro_def.id, macro_def)
    }

    pub fn remove(&mut self, id: Uuid) -> Option<Macro> {
        self.0.remove(&id)
    }

    /// Returns Macros in deterministic display order (case-insensitive name, tie-broken by UUID).
    pub fn ordered(&self) -> Vec<&Macro> {
        let mut items: Vec<&Macro> = self.0.values().collect();
        items.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }
}

/// Named host-side configuration bundling Lighting, Base/FN Layers, and Macro references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub id: Uuid,
    pub name: String,
    pub lighting: Lighting,
    #[serde(default)]
    pub layers: ProfileLayers,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfile {
    id: Uuid,
    name: String,
    lighting: Lighting,
    #[serde(default)]
    layers: ProfileLayers,
}

impl<'de> Deserialize<'de> for Profile {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = RawProfile::deserialize(deserializer)?;
        if raw.name.trim().is_empty() {
            return Err(de::Error::custom("Profile name cannot be empty"));
        }
        Ok(Self {
            id: raw.id,
            name: raw.name,
            lighting: raw.lighting,
            layers: raw.layers,
        })
    }
}

impl Profile {
    pub fn factory_default(name: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into(),
            lighting: Lighting::factory_default(),
            layers: ProfileLayers::default(),
        }
    }
}

/// In-memory working copy of the active Profile holding unsaved edits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    saved: Profile,
    working: Profile,
    last_nonzero_brightness: u8,
}

impl Draft {
    pub fn new(profile: Profile) -> Self {
        let last_nonzero_brightness = if profile.lighting.brightness > 0 {
            profile.lighting.clamped_brightness()
        } else {
            3
        };
        Self {
            working: profile.clone(),
            saved: profile,
            last_nonzero_brightness,
        }
    }

    pub fn saved(&self) -> &Profile {
        &self.saved
    }

    pub fn working(&self) -> &Profile {
        &self.working
    }

    pub fn working_mut(&mut self) -> &mut Profile {
        &mut self.working
    }

    pub fn is_dirty(&self) -> bool {
        self.working != self.saved
    }

    pub fn set_brightness(&mut self, brightness: u8) {
        let clamped = brightness.min(MAX_BRIGHTNESS);
        if clamped > 0 {
            self.last_nonzero_brightness = clamped;
        }
        self.working.lighting.brightness = clamped;
    }

    pub fn set_led_power(&mut self, on: bool) {
        if on {
            if self.working.lighting.brightness == 0 {
                self.working.lighting.brightness =
                    self.last_nonzero_brightness.clamp(1, MAX_BRIGHTNESS);
            }
        } else {
            if self.working.lighting.brightness > 0 {
                self.last_nonzero_brightness = self.working.lighting.clamped_brightness();
            }
            self.working.lighting.brightness = 0;
        }
    }

    pub fn discard(&mut self) {
        self.working = self.saved.clone();
        if self.working.lighting.brightness > 0 {
            self.last_nonzero_brightness = self.working.lighting.clamped_brightness();
        }
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.working.clone();
    }

    /// Reverts any Key Bindings referencing `macro_id` in both `saved` and `working`
    /// while preserving all unrelated unsaved Draft edits.
    pub fn remove_macro_references_everywhere(&mut self, macro_id: Uuid) -> bool {
        let saved_changed = self.saved.layers.remove_macro_references(macro_id);
        let working_changed = self.working.layers.remove_macro_references(macro_id);
        saved_changed || working_changed
    }

    /// Renames the Profile in both `saved` and `working` without altering dirty state.
    pub fn rename_everywhere(&mut self, name: impl Into<String>) {
        let name = name.into();
        self.saved.name.clone_from(&name);
        self.working.name = name;
    }

    pub fn snapshot(&self) -> DraftSnapshot {
        DraftSnapshot {
            lighting: self.working.lighting.clone(),
            layers: self.working.layers.clone(),
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: DraftSnapshot) {
        self.working.lighting = snapshot.lighting;
        self.working.layers = snapshot.layers;
        if self.working.lighting.brightness > 0 {
            self.last_nonzero_brightness = self.working.lighting.clamped_brightness();
        }
    }
}

/// Editable Profile state captured for in-session Draft Undo/Redo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftSnapshot {
    pub lighting: Lighting,
    pub layers: ProfileLayers,
}

/// Bounded 50-step in-session Undo/Redo stack for the active Profile Draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftHistory {
    undo_stack: VecDeque<DraftSnapshot>,
    redo_stack: Vec<DraftSnapshot>,
}

impl DraftHistory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_before_edit(&mut self, before: DraftSnapshot) {
        if self.undo_stack.len() >= MAX_DRAFT_HISTORY {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(before);
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: DraftSnapshot) -> Option<DraftSnapshot> {
        let prev = self.undo_stack.pop_back()?;
        self.redo_stack.push(current);
        Some(prev)
    }

    pub fn redo(&mut self, current: DraftSnapshot) -> Option<DraftSnapshot> {
        let next = self.redo_stack.pop()?;
        if self.undo_stack.len() >= MAX_DRAFT_HISTORY {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(current);
        Some(next)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    /// Removes references to a deleted Macro across all stored Undo/Redo snapshots so Undo
    /// never resurrects a dangling `macro_id`.
    pub fn remove_macro_references(&mut self, macro_id: Uuid) {
        for snap in &mut self.undo_stack {
            snap.layers.remove_macro_references(macro_id);
        }
        for snap in &mut self.redo_stack {
            snap.layers.remove_macro_references(macro_id);
        }
    }
}

/// Relationship between the active Profile on the host and the Keyboard's onboard memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncState {
    Disconnected,
    Unknown,
    OutOfSync,
    Synced,
}

/// Supported UI locales (`pt-BR` and `en-US`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Locale {
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en-US")]
    EnUs,
}

impl Locale {
    pub fn detect_from_env() -> Self {
        Self::detect_from_vars(
            std::env::var("LC_ALL").ok().as_deref(),
            std::env::var("LC_MESSAGES").ok().as_deref(),
            std::env::var("LANG").ok().as_deref(),
        )
    }

    pub fn detect_from_vars(
        lc_all: Option<&str>,
        lc_messages: Option<&str>,
        lang: Option<&str>,
    ) -> Self {
        let candidate = [lc_all, lc_messages, lang]
            .into_iter()
            .flatten()
            .find(|v| !v.trim().is_empty());

        match candidate {
            Some(val) if val.to_ascii_lowercase().starts_with("pt") => Self::PtBr,
            _ => Self::EnUs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LastApplied {
    pub profile_id: Uuid,
    pub applied_at: String,
}
