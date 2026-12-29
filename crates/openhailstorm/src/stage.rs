//! Normalized (`0.0..=1.0`) 69-key ABNT2 photo-overlay stage geometry, reusable Variant A
//! interactive overlay canvas, and automatic `tiny-skia` CPU fallback renderer.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text};
use iced::widget::image;
use iced::{Color, Point, Rectangle, Size};
use openhailstorm_core::domain::{Lighting, LightingEffect, PerKeyMap, RgbColor};
use openhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey};

use crate::color_picker::HsvColor;
use crate::theme::{
    AG_CARD, AG_INPUT, AG_STAGE, AG_TEXT, AG_TEXT_MUTED, BADGE_COMBO, BADGE_MEDIA, BADGE_MOUSE,
    FONT_MONO, STATUS_ERROR, STATUS_SYNCED, STATUS_WARN,
};

pub const PHOTO_WIDTH: f32 = 2080.0;
pub const PHOTO_HEIGHT: f32 = 1170.0;
pub const PHOTO_ASPECT: f32 = PHOTO_WIDTH / PHOTO_HEIGHT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormRect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl NormRect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn contains(self, nx: f32, ny: f32) -> bool {
        nx >= self.x0 && nx <= self.x1 && ny >= self.y0 && ny <= self.y1
    }

    pub const fn center(self) -> (f32, f32) {
        ((self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5)
    }

    pub const fn center_x(self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }

    pub const fn width(self) -> f32 {
        self.x1 - self.x0
    }

    pub const fn height(self) -> f32 {
        self.y1 - self.y0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyShape {
    Rect(NormRect),
    /// 6-vertex clockwise L-polygon for ISO Enter at `(3, 14)`, plus two seamless
    /// component rects for exact hit-testing and WGSL 2-rect SDF union.
    IsoEnter {
        poly: [(f32, f32); 6],
        top_rect: NormRect,
        bot_rect: NormRect,
    },
}

impl KeyShape {
    pub fn contains_norm(self, nx: f32, ny: f32) -> bool {
        match self {
            Self::Rect(r) => r.contains(nx, ny),
            Self::IsoEnter {
                top_rect, bot_rect, ..
            } => top_rect.contains(nx, ny) || bot_rect.contains(nx, ny),
        }
    }

    pub fn bounding_rect(self) -> NormRect {
        match self {
            Self::Rect(r) => r,
            Self::IsoEnter {
                top_rect, bot_rect, ..
            } => NormRect::new(
                top_rect.x0.min(bot_rect.x0),
                top_rect.y0.min(bot_rect.y0),
                top_rect.x1.max(bot_rect.x1),
                top_rect.y1.max(bot_rect.y1),
            ),
        }
    }

    /// Preferred anchor rect for keycap pills/badges.
    /// For ISO Enter, uses the right-hand vertical body spanning both rows so badges
    /// never collide with the left L-notch.
    pub fn badge_rect(self) -> NormRect {
        match self {
            Self::Rect(r) => r,
            Self::IsoEnter {
                top_rect, bot_rect, ..
            } => NormRect::new(bot_rect.x0, top_rect.y0, bot_rect.x1, bot_rect.y1),
        }
    }

    pub const fn center_x(self) -> f32 {
        match self {
            Self::Rect(r) => r.center_x(),
            Self::IsoEnter {
                top_rect, bot_rect, ..
            } => (top_rect.x0 + bot_rect.x1) * 0.5,
        }
    }

    pub const fn is_iso_enter(self) -> bool {
        matches!(self, Self::IsoEnter { .. })
    }
}

/// Returns the normalized hitbox shape for any verified Physical Key.
pub const fn key_shape(key: PhysicalKey) -> KeyShape {
    KEY_SHAPES[key.index()]
}

/// Shared single-source-of-truth transform mapping normalized photo coordinates `(0..1)`
/// onto widget-local coordinates. Drives WGSL UVs, `tiny-skia` fallback drawing,
/// hit-testing, and Variant A badge placement identically across resizes and HiDPI viewports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StageTransform {
    pub photo_rect: Rectangle,
}

impl StageTransform {
    pub fn fit(bounds: Rectangle) -> Self {
        let pad_x = (bounds.width * 0.03).clamp(12.0, 40.0);
        let pad_y = (bounds.height * 0.04).clamp(12.0, 36.0);
        let avail_w = (bounds.width - pad_x * 2.0).max(1.0);
        let avail_h = (bounds.height - pad_y * 2.0).max(1.0);

        let (fit_w, fit_h) = if avail_w / avail_h > PHOTO_ASPECT {
            (avail_h * PHOTO_ASPECT, avail_h)
        } else {
            (avail_w, avail_w / PHOTO_ASPECT)
        };

        let x = (bounds.width - fit_w) * 0.5;
        let y = (bounds.height - fit_h) * 0.5;

        Self {
            photo_rect: Rectangle::new(Point::new(x, y), Size::new(fit_w, fit_h)),
        }
    }

    pub fn to_local(&self, nx: f32, ny: f32) -> Point {
        Point::new(
            self.photo_rect.x + nx * self.photo_rect.width,
            self.photo_rect.y + ny * self.photo_rect.height,
        )
    }

    pub fn rect_to_local(&self, r: NormRect) -> Rectangle {
        let tl = self.to_local(r.x0, r.y0);
        let br = self.to_local(r.x1, r.y1);
        Rectangle::new(tl, Size::new(br.x - tl.x, br.y - tl.y))
    }

    pub fn to_norm(&self, local: Point) -> (f32, f32) {
        let w = self.photo_rect.width.max(1.0);
        let h = self.photo_rect.height.max(1.0);
        (
            (local.x - self.photo_rect.x) / w,
            (local.y - self.photo_rect.y) / h,
        )
    }

    /// Normalized `[ox, oy, sw, sh]` UV rectangle inside the widget viewport for WGSL.
    pub fn photo_uv(&self, bounds_size: Size) -> [f32; 4] {
        let bw = bounds_size.width.max(1.0);
        let bh = bounds_size.height.max(1.0);
        [
            self.photo_rect.x / bw,
            self.photo_rect.y / bh,
            self.photo_rect.width / bw,
            self.photo_rect.height / bh,
        ]
    }

    pub fn hit_test_norm(nx: f32, ny: f32) -> Option<PhysicalKey> {
        if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
            return None;
        }
        for meta in &PHYSICAL_KEYS {
            if KEY_SHAPES[meta.index].contains_norm(nx, ny) {
                return Some(meta.key);
            }
        }
        None
    }

    pub fn hit_test(&self, local: Point) -> Option<PhysicalKey> {
        let (nx, ny) = self.to_norm(local);
        Self::hit_test_norm(nx, ny)
    }
}

/// Normalized 69-key geometry anchored to `assets/husky-hailstorm-stage.png` (`2080×1170`, 16:9).
pub const KEY_SHAPES: [KeyShape; PHYSICAL_KEY_COUNT] = [
    // Row 1 (15 keys)
    KeyShape::Rect(NormRect::new(0.115809, 0.362745, 0.162868, 0.447712)),
    KeyShape::Rect(NormRect::new(0.165074, 0.362745, 0.213603, 0.447712)),
    KeyShape::Rect(NormRect::new(0.215809, 0.362745, 0.265809, 0.447712)),
    KeyShape::Rect(NormRect::new(0.268015, 0.362745, 0.316912, 0.447712)),
    KeyShape::Rect(NormRect::new(0.319118, 0.362745, 0.368382, 0.447712)),
    KeyShape::Rect(NormRect::new(0.370588, 0.362745, 0.419485, 0.447712)),
    KeyShape::Rect(NormRect::new(0.421691, 0.362745, 0.470221, 0.447712)),
    KeyShape::Rect(NormRect::new(0.472426, 0.362745, 0.521691, 0.447712)),
    KeyShape::Rect(NormRect::new(0.523897, 0.362745, 0.572794, 0.447712)),
    KeyShape::Rect(NormRect::new(0.575, 0.362745, 0.623897, 0.447712)),
    KeyShape::Rect(NormRect::new(0.626103, 0.362745, 0.675, 0.447712)),
    KeyShape::Rect(NormRect::new(0.677206, 0.362745, 0.726471, 0.447712)),
    KeyShape::Rect(NormRect::new(0.728676, 0.362745, 0.777574, 0.447712)),
    KeyShape::Rect(NormRect::new(0.779779, 0.362745, 0.879044, 0.447712)),
    KeyShape::Rect(NormRect::new(0.88125, 0.362745, 0.929044, 0.447712)),
    // Row 2 (14 keys)
    KeyShape::Rect(NormRect::new(0.115809, 0.451634, 0.188603, 0.538562)),
    KeyShape::Rect(NormRect::new(0.190809, 0.451634, 0.238971, 0.538562)),
    KeyShape::Rect(NormRect::new(0.241176, 0.451634, 0.291176, 0.538562)),
    KeyShape::Rect(NormRect::new(0.293382, 0.451634, 0.342279, 0.538562)),
    KeyShape::Rect(NormRect::new(0.344485, 0.451634, 0.394118, 0.538562)),
    KeyShape::Rect(NormRect::new(0.396324, 0.451634, 0.445221, 0.538562)),
    KeyShape::Rect(NormRect::new(0.447426, 0.451634, 0.496324, 0.538562)),
    KeyShape::Rect(NormRect::new(0.498529, 0.451634, 0.547794, 0.538562)),
    KeyShape::Rect(NormRect::new(0.55, 0.451634, 0.598897, 0.538562)),
    KeyShape::Rect(NormRect::new(0.601103, 0.451634, 0.650735, 0.538562)),
    KeyShape::Rect(NormRect::new(0.652941, 0.451634, 0.701838, 0.538562)),
    KeyShape::Rect(NormRect::new(0.704044, 0.451634, 0.752941, 0.538562)),
    KeyShape::Rect(NormRect::new(0.755147, 0.451634, 0.802206, 0.538562)),
    KeyShape::Rect(NormRect::new(0.883824, 0.451634, 0.929044, 0.538562)),
    // Row 3 (15 keys incl. ISO Enter)
    KeyShape::Rect(NormRect::new(0.115809, 0.542484, 0.201103, 0.629412)),
    KeyShape::Rect(NormRect::new(0.203309, 0.542484, 0.252574, 0.629412)),
    KeyShape::Rect(NormRect::new(0.254779, 0.542484, 0.304044, 0.629412)),
    KeyShape::Rect(NormRect::new(0.30625, 0.542484, 0.355515, 0.629412)),
    KeyShape::Rect(NormRect::new(0.357721, 0.542484, 0.406618, 0.629412)),
    KeyShape::Rect(NormRect::new(0.408824, 0.542484, 0.458088, 0.629412)),
    KeyShape::Rect(NormRect::new(0.460294, 0.542484, 0.509559, 0.629412)),
    KeyShape::Rect(NormRect::new(0.511765, 0.542484, 0.560662, 0.629412)),
    KeyShape::Rect(NormRect::new(0.562868, 0.542484, 0.611765, 0.629412)),
    KeyShape::Rect(NormRect::new(0.613971, 0.542484, 0.663235, 0.629412)),
    KeyShape::Rect(NormRect::new(0.665441, 0.542484, 0.714706, 0.629412)),
    KeyShape::Rect(NormRect::new(0.716912, 0.542484, 0.766176, 0.629412)),
    KeyShape::Rect(NormRect::new(0.768382, 0.542484, 0.814338, 0.629412)),
    KeyShape::IsoEnter {
        poly: [
            (0.804412, 0.451634),
            (0.88125, 0.451634),
            (0.88125, 0.629412),
            (0.816544, 0.629412),
            (0.816544, 0.540523),
            (0.804412, 0.540523),
        ],
        top_rect: NormRect::new(0.804412, 0.451634, 0.88125, 0.540523),
        bot_rect: NormRect::new(0.816544, 0.540523, 0.88125, 0.629412),
    },
    KeyShape::Rect(NormRect::new(0.883456, 0.542484, 0.929044, 0.629412)),
    // Row 4 (15 keys)
    KeyShape::Rect(NormRect::new(0.115809, 0.633333, 0.176838, 0.718954)),
    KeyShape::Rect(NormRect::new(0.179044, 0.633333, 0.227206, 0.718954)),
    KeyShape::Rect(NormRect::new(0.229412, 0.633333, 0.278309, 0.718954)),
    KeyShape::Rect(NormRect::new(0.280515, 0.633333, 0.329779, 0.718954)),
    KeyShape::Rect(NormRect::new(0.331985, 0.633333, 0.38125, 0.718954)),
    KeyShape::Rect(NormRect::new(0.383456, 0.633333, 0.432353, 0.718954)),
    KeyShape::Rect(NormRect::new(0.434559, 0.633333, 0.484191, 0.718954)),
    KeyShape::Rect(NormRect::new(0.486397, 0.633333, 0.535294, 0.718954)),
    KeyShape::Rect(NormRect::new(0.5375, 0.633333, 0.586029, 0.718954)),
    KeyShape::Rect(NormRect::new(0.588235, 0.633333, 0.638235, 0.718954)),
    KeyShape::Rect(NormRect::new(0.640441, 0.633333, 0.688971, 0.718954)),
    KeyShape::Rect(NormRect::new(0.691176, 0.633333, 0.740074, 0.718954)),
    KeyShape::Rect(NormRect::new(0.742279, 0.633333, 0.829412, 0.718954)),
    KeyShape::Rect(NormRect::new(0.831618, 0.633333, 0.88125, 0.718954)),
    KeyShape::Rect(NormRect::new(0.883456, 0.633333, 0.929044, 0.718954)),
    // Row 5 (10 keys)
    KeyShape::Rect(NormRect::new(0.115809, 0.722876, 0.177206, 0.811111)),
    KeyShape::Rect(NormRect::new(0.179412, 0.722876, 0.241176, 0.811111)),
    KeyShape::Rect(NormRect::new(0.243382, 0.722876, 0.305882, 0.811111)),
    KeyShape::Rect(NormRect::new(0.308088, 0.722876, 0.623897, 0.811111)),
    KeyShape::Rect(NormRect::new(0.626103, 0.722876, 0.675368, 0.811111)),
    KeyShape::Rect(NormRect::new(0.677574, 0.722876, 0.727206, 0.811111)),
    KeyShape::Rect(NormRect::new(0.729412, 0.722876, 0.777574, 0.811111)),
    KeyShape::Rect(NormRect::new(0.779779, 0.722876, 0.829779, 0.811111)),
    KeyShape::Rect(NormRect::new(0.831985, 0.722876, 0.880147, 0.811111)),
    KeyShape::Rect(NormRect::new(0.882353, 0.722876, 0.929044, 0.811111)),
];

pub const fn zone_wasd() -> &'static [PhysicalKey] {
    &[
        PhysicalKey::W,
        PhysicalKey::A,
        PhysicalKey::S,
        PhysicalKey::D,
    ]
}

pub const fn zone_arrows() -> &'static [PhysicalKey] {
    &[
        PhysicalKey::Up,
        PhysicalKey::Left,
        PhysicalKey::Down,
        PhysicalKey::Right,
    ]
}

pub const fn zone_numbers() -> &'static [PhysicalKey] {
    &[
        PhysicalKey::Num1,
        PhysicalKey::Num2,
        PhysicalKey::Num3,
        PhysicalKey::Num4,
        PhysicalKey::Num5,
        PhysicalKey::Num6,
        PhysicalKey::Num7,
        PhysicalKey::Num8,
        PhysicalKey::Num9,
        PhysicalKey::Num0,
        PhysicalKey::Minus,
        PhysicalKey::Equal,
    ]
}

pub const fn zone_modifiers() -> &'static [PhysicalKey] {
    &[
        PhysicalKey::Esc,
        PhysicalKey::Tab,
        PhysicalKey::CapsLock,
        PhysicalKey::LeftShift,
        PhysicalKey::RightShift,
        PhysicalKey::LeftCtrl,
        PhysicalKey::Win,
        PhysicalKey::LeftAlt,
        PhysicalKey::RightAlt,
        PhysicalKey::Fn,
        PhysicalKey::RightCtrl,
        PhysicalKey::Backspace,
        PhysicalKey::Enter,
    ]
}

/// Reusable single and `Shift+Click` multi-key selection state for interactive stage screens.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageSelection {
    keys: BTreeSet<PhysicalKey>,
    primary: Option<PhysicalKey>,
}

impl StageSelection {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn keys(&self) -> &BTreeSet<PhysicalKey> {
        &self.keys
    }

    pub fn primary(&self) -> Option<PhysicalKey> {
        self.primary
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn contains(&self, key: PhysicalKey) -> bool {
        self.keys.contains(&key)
    }

    pub fn click(&mut self, key: PhysicalKey, shift: bool) {
        if shift {
            if !self.keys.remove(&key) {
                self.keys.insert(key);
                self.primary = Some(key);
            } else if self.primary == Some(key) {
                self.primary = self.keys.iter().next_back().copied();
            }
        } else {
            self.keys.clear();
            self.keys.insert(key);
            self.primary = Some(key);
        }
    }

    pub fn select_keys(&mut self, keys: impl IntoIterator<Item = PhysicalKey>) {
        self.keys.clear();
        self.primary = None;
        for key in keys {
            if self.primary.is_none() {
                self.primary = Some(key);
            }
            self.keys.insert(key);
        }
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.primary = None;
    }
}

/// Interaction mode governing how `StageCanvas` responds to pointer input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageInteractionMode {
    /// Non-interactive passive preview.
    Passive,
    /// Passive preview where clicking the keyboard jumps to `RGB per-key`.
    ClickToEdit,
    /// Interactive key inspection/selection (`Click` and `Shift+Click` multi-selection).
    Select,
    /// Interactive per-key painting (left click/drag paint, right click/drag erase, `Shift+Click` select).
    PaintDrag,
    /// Interactive color sampling (left click samples without starting a drag; right click/drag still erases).
    Eyedropper,
}

/// High-level pointer events emitted by `StageCanvas`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageEvent {
    HoverChanged(Option<PhysicalKey>),
    KeyClicked {
        key: PhysicalKey,
        shift: bool,
        right_button: bool,
    },
    DragKey {
        key: PhysicalKey,
        erase: bool,
    },
    DragEnded,
    BackgroundClicked,
    StageClicked,
    RendererDetected {
        is_tiny_skia: bool,
    },
}

/// Variant A `2px` left category bar accent categories (`docs/design/ui-spec.md` §1.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeCategory {
    Standard,
    Combo,
    Media,
    Mouse,
    Macro,
    Fn,
    Disabled,
}

impl BadgeCategory {
    pub const fn accent_color(self) -> Color {
        match self {
            Self::Standard => AG_TEXT,
            Self::Combo => BADGE_COMBO,
            Self::Media => BADGE_MEDIA,
            Self::Mouse => BADGE_MOUSE,
            Self::Macro => STATUS_WARN,
            Self::Fn => STATUS_SYNCED,
            Self::Disabled => STATUS_ERROR,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyBadge {
    pub category: BadgeCategory,
    pub short_label: String,
    pub dimmed: bool,
}

/// Per-key Variant A stage overlay drawn in the lower half of a keycap, leaving stock top
/// ABNT2 legends unobstructed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum KeyOverlay {
    #[default]
    None,
    Badge(KeyBadge),
    /// Dimmed read-only lock chip for firmware-reserved factory `Fn` keys (`· <sub-legend>`).
    LockedFn {
        legend: &'static str,
    },
}

pub fn empty_overlays() -> [KeyOverlay; PHYSICAL_KEY_COUNT] {
    std::array::from_fn(|_| KeyOverlay::None)
}

#[allow(clippy::disallowed_methods)]
pub fn rgb_to_iced(c: RgbColor) -> Color {
    Color::from_rgb8(c.r, c.g, c.b)
}

fn rgb_to_lit_iced(c: RgbColor) -> Option<Color> {
    if c == RgbColor::new(0, 0, 0) {
        None
    } else {
        Some(rgb_to_iced(c))
    }
}

fn per_key_colors(map: &PerKeyMap) -> [Option<Color>; PHYSICAL_KEY_COUNT] {
    let mut colors = [None; PHYSICAL_KEY_COUNT];
    for meta in &PHYSICAL_KEYS {
        colors[meta.index] = map.get(meta.key).and_then(rgb_to_lit_iced);
    }
    colors
}

/// Per-Key RGB stage preview colors for Screen 2 (`RGB per-key`).
///
/// Always renders the Profile's saved `PerKeyMap` (even while another Lighting Effect is
/// active for passive inspection). When `brightness == 0`, renders a `35%` dimmed preview
/// so users can continue editing while physical LEDs are off.
pub fn per_key_preview_colors(lighting: &Lighting) -> ([Option<Color>; PHYSICAL_KEY_COUNT], f32) {
    let colors = per_key_colors(&lighting.per_key);
    let brightness = if lighting.brightness == 0 {
        0.35
    } else {
        f32::from(lighting.clamped_brightness()) / 4.0
    };
    (colors, brightness)
}

/// Representative static preview colors for Screen 1 (`Iluminação`, zero idle animation ticks).
pub fn preview_colors(lighting: &Lighting) -> ([Option<Color>; PHYSICAL_KEY_COUNT], f32) {
    if lighting.brightness == 0 {
        return ([None; PHYSICAL_KEY_COUNT], 0.0);
    }

    let brightness = f32::from(lighting.clamped_brightness()) / 4.0;
    let mut colors = [None; PHYSICAL_KEY_COUNT];

    match lighting.effect {
        LightingEffect::Custom => {
            colors = per_key_colors(&lighting.per_key);
        }
        LightingEffect::Static => {
            colors.fill(rgb_to_lit_iced(lighting.color));
        }
        _ => {
            if lighting.effective_colourful() {
                for (idx, shape) in KEY_SHAPES.iter().enumerate() {
                    let t = ((shape.center_x() - 0.115) / (0.930 - 0.115)).clamp(0.0, 1.0);
                    colors[idx] = Some(HsvColor::new(t * 320.0, 0.82, 1.0).to_iced());
                }
            } else {
                colors.fill(rgb_to_lit_iced(lighting.color));
            }
        }
    }

    (colors, brightness)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DragMode {
    Paint,
    Erase,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StageBaseCacheKey {
    size_bits: (u32, u32),
    photo: Option<image::Handle>,
    colors: [Option<[u32; 4]>; PHYSICAL_KEY_COUNT],
    brightness_bits: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StageBadgesCacheKey {
    size_bits: (u32, u32),
    overlays: Vec<(usize, KeyOverlay)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StageInteractionCacheKey {
    size_bits: (u32, u32),
    selected: Vec<PhysicalKey>,
    active_hover: Option<PhysicalKey>,
    is_dragging: bool,
}

const fn color_bits(c: Color) -> [u32; 4] {
    [c.r.to_bits(), c.g.to_bits(), c.b.to_bits(), c.a.to_bits()]
}

fn build_base_cache_key(
    size_bits: (u32, u32),
    photo: Option<&image::Handle>,
    colors: &[Option<Color>; PHYSICAL_KEY_COUNT],
    brightness: f32,
) -> StageBaseCacheKey {
    StageBaseCacheKey {
        size_bits,
        photo: photo.cloned(),
        colors: colors.map(|c| c.map(color_bits)),
        brightness_bits: brightness.to_bits(),
    }
}

fn build_badges_cache_key(
    size_bits: (u32, u32),
    overlays: &[KeyOverlay; PHYSICAL_KEY_COUNT],
) -> Option<StageBadgesCacheKey> {
    let sparse: Vec<(usize, KeyOverlay)> = overlays
        .iter()
        .enumerate()
        .filter(|(_, o)| !matches!(o, KeyOverlay::None))
        .map(|(idx, o)| (idx, o.clone()))
        .collect();
    if sparse.is_empty() {
        None
    } else {
        Some(StageBadgesCacheKey {
            size_bits,
            overlays: sparse,
        })
    }
}

fn build_interaction_cache_key(
    size_bits: (u32, u32),
    selected: &BTreeSet<PhysicalKey>,
    active_hover: Option<PhysicalKey>,
    is_dragging: bool,
) -> Option<StageInteractionCacheKey> {
    if selected.is_empty() && active_hover.is_none() {
        None
    } else {
        Some(StageInteractionCacheKey {
            size_bits,
            selected: selected.iter().copied().collect(),
            active_hover,
            is_dragging,
        })
    }
}

#[derive(Debug, Default)]
pub struct StageCanvasState {
    active_drag: Option<(DragMode, PhysicalKey)>,
    last_hovered: Option<PhysicalKey>,
    shift_held: bool,
    observed_is_tiny_skia: Cell<Option<bool>>,
    reported_is_tiny_skia: Option<bool>,
    base_cache: canvas::Cache,
    base_key: RefCell<Option<StageBaseCacheKey>>,
    badges_cache: canvas::Cache,
    badges_key: RefCell<Option<StageBadgesCacheKey>>,
    interaction_cache: canvas::Cache,
    interaction_key: RefCell<Option<StageInteractionCacheKey>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StagePhotoCacheKey {
    size_bits: (u32, u32),
    photo: image::Handle,
}

#[derive(Debug, Default)]
pub struct StagePhotoLayerState {
    cache: canvas::Cache,
    key: RefCell<Option<StagePhotoCacheKey>>,
}

/// CPU (`tiny-skia`) backdrop + keyboard photograph placed in its own `stack!` layer
/// beneath [`StageCanvas`]. Within a single renderer layer, `iced_tiny_skia` flushes
/// `layer.images` after `layer.primitives`, so keeping the photo in a separate layer
/// prevents it from painting over LED glow, Variant A badges, FN lock chips, and outlines.
/// The `2080×1170` photo draw is cached in [`StagePhotoLayerState`] keyed by `(size, handle)`
/// so CPU fallback redraws do not re-submit the backdrop image every frame.
pub struct StagePhotoLayer<'a> {
    pub photo_handle: &'a image::Handle,
}

impl<M> canvas::Program<M> for StagePhotoLayer<'_> {
    type State = StagePhotoLayerState;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        if !matches!(renderer, iced::Renderer::Secondary(_)) {
            if state.key.borrow().is_some() {
                state.cache.clear();
                *state.key.borrow_mut() = None;
            }
            return Vec::new();
        }
        let size = bounds.size();
        let key = StagePhotoCacheKey {
            size_bits: (size.width.to_bits(), size.height.to_bits()),
            photo: self.photo_handle.clone(),
        };
        {
            let mut cached = state.key.borrow_mut();
            if cached.as_ref() != Some(&key) {
                state.cache.clear();
                *cached = Some(key);
            }
        }
        let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, size));
        vec![state.cache.draw(renderer, size, |frame| {
            frame.fill_rectangle(Point::ORIGIN, size, AG_STAGE);
            frame.draw_image(tf.photo_rect, self.photo_handle);
        })]
    }
}

pub struct StageCanvas<'a> {
    /// Optional photo rendered inline on `tiny-skia` (pass `None` when [`StagePhotoLayer`]
    /// already renders the photo in a lower `stack!` layer).
    pub photo_handle: Option<&'a image::Handle>,
    pub colors: [Option<Color>; PHYSICAL_KEY_COUNT],
    pub brightness: f32,
    pub mode: StageInteractionMode,
    pub hovered: Option<PhysicalKey>,
    pub selected: &'a BTreeSet<PhysicalKey>,
    pub overlays: &'a [KeyOverlay; PHYSICAL_KEY_COUNT],
}

impl canvas::Program<StageEvent> for StageCanvas<'_> {
    type State = StageCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<StageEvent>> {
        if let Event::Window(iced::window::Event::RedrawRequested(_)) = event {
            if let Some(is_tiny_skia) = state.observed_is_tiny_skia.get()
                && state.reported_is_tiny_skia != Some(is_tiny_skia)
            {
                state.reported_is_tiny_skia = Some(is_tiny_skia);
                return Some(Action::publish(StageEvent::RendererDetected {
                    is_tiny_skia,
                }));
            }
            return None;
        }

        if let Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) = event {
            state.shift_held = mods.shift();
            return None;
        }

        let invalid_drag = !matches!(
            self.mode,
            StageInteractionMode::PaintDrag | StageInteractionMode::Eyedropper
        ) || (self.mode == StageInteractionMode::Eyedropper
            && matches!(state.active_drag, Some((DragMode::Paint, _))));
        if invalid_drag {
            state.active_drag = None;
        }

        if self.mode == StageInteractionMode::Passive {
            state.last_hovered = None;
            return None;
        }

        let local_bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        let tf = StageTransform::fit(local_bounds);

        if self.mode == StageInteractionMode::ClickToEdit {
            state.last_hovered = None;
            if let Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
                let local_pos = cursor.position_in(bounds)?;
                if tf.photo_rect.contains(local_pos) {
                    return Some(Action::publish(StageEvent::StageClicked).and_capture());
                }
            }
            return None;
        }

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let local_pos = cursor.position_in(bounds);
                let hit = local_pos.and_then(|p| tf.hit_test(p));

                if let Some((drag_mode, last_key)) = state.active_drag {
                    if let Some(key) = hit
                        && last_key != key
                    {
                        state.active_drag = Some((drag_mode, key));
                        state.last_hovered = Some(key);
                        return Some(
                            Action::publish(StageEvent::DragKey {
                                key,
                                erase: drag_mode == DragMode::Erase,
                            })
                            .and_capture(),
                        );
                    }
                    if hit != state.last_hovered {
                        state.last_hovered = hit;
                        return Some(Action::publish(StageEvent::HoverChanged(hit)));
                    }
                    return None;
                }

                if hit != state.last_hovered {
                    state.last_hovered = hit;
                    return Some(Action::publish(StageEvent::HoverChanged(hit)));
                }
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.last_hovered.is_some() {
                    state.last_hovered = None;
                    return Some(Action::publish(StageEvent::HoverChanged(None)));
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let local_pos = cursor.position_in(bounds)?;
                let Some(key) = tf.hit_test(local_pos) else {
                    return Some(Action::publish(StageEvent::BackgroundClicked).and_capture());
                };
                if self.mode == StageInteractionMode::PaintDrag && !state.shift_held {
                    state.active_drag = Some((DragMode::Paint, key));
                }
                Some(
                    Action::publish(StageEvent::KeyClicked {
                        key,
                        shift: state.shift_held,
                        right_button: false,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                let local_pos = cursor.position_in(bounds)?;
                let key = tf.hit_test(local_pos)?;
                if matches!(
                    self.mode,
                    StageInteractionMode::PaintDrag | StageInteractionMode::Eyedropper
                ) {
                    state.active_drag = Some((DragMode::Erase, key));
                }
                Some(
                    Action::publish(StageEvent::KeyClicked {
                        key,
                        shift: false,
                        right_button: true,
                    })
                    .and_capture(),
                )
            }
            Event::Mouse(mouse::Event::ButtonReleased(btn)) => {
                let matches_drag = matches!(
                    (btn, state.active_drag),
                    (mouse::Button::Left, Some((DragMode::Paint, _)))
                        | (mouse::Button::Right, Some((DragMode::Erase, _)))
                );
                if matches_drag {
                    state.active_drag = None;
                    return Some(Action::publish(StageEvent::DragEnded));
                }
                None
            }
            _ => None,
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        match self.mode {
            StageInteractionMode::Passive => mouse::Interaction::default(),
            StageInteractionMode::ClickToEdit => {
                if let Some(local_pos) = cursor.position_in(bounds) {
                    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, bounds.size()));
                    if tf.photo_rect.contains(local_pos) {
                        return mouse::Interaction::Pointer;
                    }
                }
                mouse::Interaction::default()
            }
            StageInteractionMode::Select
            | StageInteractionMode::PaintDrag
            | StageInteractionMode::Eyedropper => {
                if matches!(
                    self.mode,
                    StageInteractionMode::PaintDrag | StageInteractionMode::Eyedropper
                ) && state.active_drag.is_some()
                {
                    return mouse::Interaction::Crosshair;
                }
                if let Some(local_pos) = cursor.position_in(bounds) {
                    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, bounds.size()));
                    if tf.hit_test(local_pos).is_some() {
                        return mouse::Interaction::Pointer;
                    }
                }
                mouse::Interaction::default()
            }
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
        let size = bounds.size();
        let size_bits = (size.width.to_bits(), size.height.to_bits());
        let local_bounds = Rectangle::new(Point::ORIGIN, size);
        let tf = StageTransform::fit(local_bounds);
        let mut geometries = Vec::with_capacity(3);

        // 1. Automatic tiny-skia CPU fallback when `Renderer::Secondary` is active.
        let is_tiny_skia = matches!(renderer, iced::Renderer::Secondary(_));
        state.observed_is_tiny_skia.set(Some(is_tiny_skia));
        if is_tiny_skia {
            let key =
                build_base_cache_key(size_bits, self.photo_handle, &self.colors, self.brightness);
            {
                let mut cached = state.base_key.borrow_mut();
                if cached.as_ref() != Some(&key) {
                    state.base_cache.clear();
                    *cached = Some(key);
                }
            }
            geometries.push(state.base_cache.draw(renderer, size, |frame| {
                if let Some(photo) = self.photo_handle {
                    frame.fill_rectangle(Point::ORIGIN, size, AG_STAGE);
                    frame.draw_image(tf.photo_rect, photo);
                }

                if self.brightness > 0.001 {
                    let stroke_w = (tf.photo_rect.width * 0.0055).clamp(2.5, 6.0);
                    for (idx, shape) in KEY_SHAPES.iter().enumerate() {
                        if let Some(c) = self.colors[idx] {
                            let path = key_path(&tf, *shape);
                            frame.stroke(
                                &path,
                                Stroke::default()
                                    .with_color(Color {
                                        a: 0.42 * self.brightness,
                                        ..c
                                    })
                                    .with_width(stroke_w),
                            );
                            frame.fill(
                                &path,
                                Color {
                                    a: 0.24 * self.brightness,
                                    ..c
                                },
                            );
                        }
                    }
                }
            }));
        } else if state.base_key.borrow().is_some() {
            state.base_cache.clear();
            *state.base_key.borrow_mut() = None;
        }

        // 2. Variant A lower-half obsidian pills & dimmed FN lock chips (drawn on both wgpu & tiny-skia)
        if let Some(key) = build_badges_cache_key(size_bits, self.overlays) {
            {
                let mut cached = state.badges_key.borrow_mut();
                if cached.as_ref() != Some(&key) {
                    state.badges_cache.clear();
                    *cached = Some(key);
                }
            }
            geometries.push(state.badges_cache.draw(renderer, size, |frame| {
                for (idx, overlay) in self.overlays.iter().enumerate() {
                    let shape = KEY_SHAPES[idx];
                    match overlay {
                        KeyOverlay::None => {}
                        KeyOverlay::Badge(badge) => {
                            draw_variant_a_badge(frame, &tf, shape, badge);
                        }
                        KeyOverlay::LockedFn { legend } => {
                            draw_fn_locked_chip(frame, &tf, shape, legend);
                        }
                    }
                }
            }));
        } else if state.badges_key.borrow().is_some() {
            state.badges_cache.clear();
            *state.badges_key.borrow_mut() = None;
        }

        // 3. Variant A selection and hover outlines
        let is_dragging = matches!(
            self.mode,
            StageInteractionMode::PaintDrag | StageInteractionMode::Eyedropper
        ) && state.active_drag.is_some();
        let active_hover = if matches!(
            self.mode,
            StageInteractionMode::Select
                | StageInteractionMode::PaintDrag
                | StageInteractionMode::Eyedropper
        ) {
            if is_dragging {
                state.active_drag.map(|(_, k)| k).or(self.hovered)
            } else {
                self.hovered
            }
        } else {
            None
        };

        if let Some(key) =
            build_interaction_cache_key(size_bits, self.selected, active_hover, is_dragging)
        {
            {
                let mut cached = state.interaction_key.borrow_mut();
                if cached.as_ref() != Some(&key) {
                    state.interaction_cache.clear();
                    *cached = Some(key);
                }
            }
            geometries.push(state.interaction_cache.draw(renderer, size, |frame| {
                for &sel_key in self.selected {
                    draw_selection(frame, &tf, key_shape(sel_key));
                }
                if let Some(hov_key) = active_hover {
                    let already_selected = self.selected.contains(&hov_key);
                    draw_hover(
                        frame,
                        &tf,
                        key_shape(hov_key),
                        already_selected,
                        is_dragging,
                    );
                }
            }));
        } else if state.interaction_key.borrow().is_some() {
            state.interaction_cache.clear();
            *state.interaction_key.borrow_mut() = None;
        }

        geometries
    }
}

const fn with_alpha(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

fn draw_variant_a_badge(frame: &mut Frame, tf: &StageTransform, shape: KeyShape, badge: &KeyBadge) {
    let kr = tf.rect_to_local(shape.badge_rect());
    let alpha_scale = if badge.dimmed { 0.55 } else { 1.0 };

    let obsidian_bg = with_alpha(AG_INPUT, 0.88 * alpha_scale);
    let accent = with_alpha(badge.category.accent_color(), alpha_scale);

    let pad_x = (kr.width * 0.08).clamp(2.5, 6.0);
    let pill_w = (kr.width - pad_x * 2.0).max(16.0);
    let pill_h = (kr.height * 0.37).clamp(13.0, 22.0);
    let pill = Rectangle::new(
        Point::new(
            kr.x + (kr.width - pill_w) * 0.5,
            kr.y + kr.height - pill_h - 3.5,
        ),
        Size::new(pill_w, pill_h),
    );
    let path = rounded_rect_path(pill, 4.0);
    frame.fill(&path, obsidian_bg);

    // 2px left category accent bar inside pill
    let bar = Rectangle::new(
        Point::new(pill.x + 2.5, pill.y + 3.0),
        Size::new(2.0, (pill.height - 6.0).max(4.0)),
    );
    frame.fill_rectangle(bar.position(), bar.size(), accent);

    let font_px = (pill.height * 0.58).clamp(8.0, 11.5);
    frame.fill_text(Text {
        content: badge.short_label.clone(),
        position: Point::new(pill.x + pill.width * 0.5 + 1.5, pill.y + pill.height * 0.5),
        color: with_alpha(AG_TEXT, alpha_scale),
        size: iced::Pixels(font_px),
        font: FONT_MONO,
        align_x: iced::widget::text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

fn draw_fn_locked_chip(frame: &mut Frame, tf: &StageTransform, shape: KeyShape, legend: &str) {
    let kr = tf.rect_to_local(shape.badge_rect());
    let path = key_path(tf, shape);

    // Subtle dark veil signaling firmware-reserved factory Fn precedence (read-only)
    frame.fill(&path, with_alpha(AG_INPUT, 0.38));

    let label = if legend.is_empty() { "FW" } else { legend };
    let pill_h = (kr.height * 0.30).clamp(11.0, 17.0);
    let pill_w = (kr.width * 0.80).clamp(18.0, 56.0);
    let pill = Rectangle::new(
        Point::new(
            kr.x + (kr.width - pill_w) * 0.5,
            kr.y + kr.height - pill_h - 3.5,
        ),
        Size::new(pill_w, pill_h),
    );
    let pill_path = rounded_rect_path(pill, 4.0);
    frame.fill(&pill_path, with_alpha(AG_CARD, 0.88));

    let font_px = (pill.height * 0.58).clamp(7.5, 10.0);
    frame.fill_text(Text {
        content: format!("· {label}"),
        position: Point::new(pill.x + pill.width * 0.5, pill.y + pill.height * 0.5),
        color: with_alpha(AG_TEXT_MUTED, 0.55), // #8A8C94 @ 55%
        size: iced::Pixels(font_px),
        font: FONT_MONO,
        align_x: iced::widget::text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

fn draw_selection(frame: &mut Frame, tf: &StageTransform, shape: KeyShape) {
    let path = key_path(tf, shape);
    frame.fill(&path, with_alpha(Color::WHITE, 0.10));
    frame.stroke(
        &path,
        Stroke::default().with_color(Color::WHITE).with_width(2.0),
    );
}

fn draw_hover(
    frame: &mut Frame,
    tf: &StageTransform,
    shape: KeyShape,
    already_selected: bool,
    is_dragging: bool,
) {
    let path = key_path(tf, shape);
    let stroke_col = if is_dragging {
        BadgeCategory::Media.accent_color()
    } else if already_selected {
        Color::WHITE
    } else {
        with_alpha(AG_TEXT, 0.78)
    };

    if !already_selected {
        frame.fill(&path, with_alpha(Color::WHITE, 0.08));
    }

    frame.stroke(
        &path,
        Stroke::default()
            .with_color(stroke_col)
            .with_width(if is_dragging { 2.4 } else { 1.5 }),
    );
}

fn key_path(tf: &StageTransform, shape: KeyShape) -> Path {
    match shape {
        KeyShape::Rect(r) => {
            let lr = tf.rect_to_local(r);
            rounded_rect_path(lr, (lr.height * 0.10).clamp(2.5, 6.0))
        }
        KeyShape::IsoEnter { poly, .. } => Path::new(|b| {
            b.move_to(tf.to_local(poly[0].0, poly[0].1));
            for &(nx, ny) in &poly[1..] {
                b.line_to(tf.to_local(nx, ny));
            }
            b.close();
        }),
    }
}

pub(crate) fn truncate_macro_badge(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Mac".to_string()
    } else {
        trimmed.chars().take(5).collect()
    }
}

pub(crate) fn rounded_rect_path(r: Rectangle, radius: f32) -> Path {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::STAGE_PHOTO_PNG;

    #[test]
    fn stage_cache_keys_isolate_base_badges_and_interaction_layers() {
        let photo = image::Handle::from_bytes(STAGE_PHOTO_PNG);
        let size_a = (800.0f32.to_bits(), 600.0f32.to_bits());
        let size_b = (1000.0f32.to_bits(), 600.0f32.to_bits());
        let mut colors_a = [None; PHYSICAL_KEY_COUNT];
        colors_a[PhysicalKey::W.index()] = Some(BADGE_MEDIA);
        let mut colors_b = colors_a;
        colors_b[PhysicalKey::W.index()] = Some(STATUS_SYNCED);

        let base_a = build_base_cache_key(size_a, Some(&photo), &colors_a, 0.75);
        let base_a_same = build_base_cache_key(size_a, Some(&photo), &colors_a, 0.75);
        let base_color_changed = build_base_cache_key(size_a, Some(&photo), &colors_b, 0.75);
        let base_bright_changed = build_base_cache_key(size_a, Some(&photo), &colors_a, 0.5);
        let base_resized = build_base_cache_key(size_b, Some(&photo), &colors_a, 0.75);

        assert_eq!(base_a, base_a_same);
        assert_ne!(base_a, base_color_changed);
        assert_ne!(base_a, base_bright_changed);
        assert_ne!(base_a, base_resized);

        let empty = empty_overlays();
        assert_eq!(build_badges_cache_key(size_a, &empty), None);

        let mut overlays = empty_overlays();
        overlays[PhysicalKey::CapsLock.index()] = KeyOverlay::Badge(KeyBadge {
            category: BadgeCategory::Fn,
            short_label: "FN".to_string(),
            dimmed: false,
        });
        let badges_a = build_badges_cache_key(size_a, &overlays).unwrap();
        let badges_resized = build_badges_cache_key(size_b, &overlays).unwrap();
        assert_ne!(badges_a, badges_resized);

        let sel_empty = BTreeSet::new();
        assert_eq!(
            build_interaction_cache_key(size_a, &sel_empty, None, false),
            None
        );

        let mut sel = BTreeSet::new();
        sel.insert(PhysicalKey::W);
        let inter_a = build_interaction_cache_key(size_a, &sel, None, false).unwrap();
        let inter_hover =
            build_interaction_cache_key(size_a, &sel, Some(PhysicalKey::A), false).unwrap();
        let inter_drag =
            build_interaction_cache_key(size_a, &sel, Some(PhysicalKey::A), true).unwrap();
        let inter_resized = build_interaction_cache_key(size_b, &sel, None, false).unwrap();

        assert_ne!(inter_a, inter_hover);
        assert_ne!(inter_hover, inter_drag);
        assert_ne!(inter_a, inter_resized);
    }
}
