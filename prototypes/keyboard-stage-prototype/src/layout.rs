//! THROWAWAY PROTOTYPE — Normalized (0.0–1.0) 69-key ABNT2 photo-overlay geometry
//! measured directly from `assets/husky-hailstorm.png` (2720×1530) and aligned to
//! `docs/hardware/abnt2-69-key-matrix.md` and `docs/hardware/wire-protocol-verified.md`.

use iced::{Point, Rectangle, Size};

pub const PHOTO_WIDTH: f32 = 2720.0;
pub const PHOTO_HEIGHT: f32 = 1530.0;
pub const PHOTO_ASPECT: f32 = PHOTO_WIDTH / PHOTO_HEIGHT;
pub const KEY_COUNT: usize = 69;

#[derive(Debug, Clone, Copy)]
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

    pub fn contains(&self, nx: f32, ny: f32) -> bool {
        nx >= self.x0 && nx <= self.x1 && ny >= self.y0 && ny <= self.y1
    }

    pub fn center(&self) -> (f32, f32) {
        ((self.x0 + self.x1) * 0.5, (self.y0 + self.y1) * 0.5)
    }

    #[allow(dead_code)]
    pub fn width(&self) -> f32 {
        self.x1 - self.x0
    }

    #[allow(dead_code)]
    pub fn height(&self) -> f32 {
        self.y1 - self.y0
    }
}

#[derive(Debug, Clone, Copy)]
pub enum KeyShape {
    Rect(NormRect),
    /// 6-vertex clockwise L-polygon for ISO Enter at (3, 14), plus its two
    /// seamless component rects for exact SDF evaluation in the WGSL shader.
    IsoEnter {
        poly: [(f32, f32); 6],
        top_rect: NormRect,
        bot_rect: NormRect,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct PhysicalKeySpec {
    pub index: usize,
    pub row: u8,
    pub col: u8,
    pub pos: u8,
    pub label: &'static str,
    pub factory_fn_legend: &'static str,
    pub factory_fn_reserved: bool,
    pub shape: KeyShape,
}

impl PhysicalKeySpec {
    pub fn contains_norm(&self, nx: f32, ny: f32) -> bool {
        match self.shape {
            KeyShape::Rect(r) => r.contains(nx, ny),
            KeyShape::IsoEnter {
                top_rect, bot_rect, ..
            } => top_rect.contains(nx, ny) || bot_rect.contains(nx, ny),
        }
    }

    pub fn bounding_rect(&self) -> NormRect {
        match self.shape {
            KeyShape::Rect(r) => r,
            KeyShape::IsoEnter {
                top_rect, bot_rect, ..
            } => NormRect::new(
                top_rect.x0.min(bot_rect.x0),
                top_rect.y0.min(bot_rect.y0),
                top_rect.x1.max(bot_rect.x1),
                top_rect.y1.max(bot_rect.y1),
            ),
        }
    }

    /// Preferred anchor rect for keycap pills/badges (for ISO Enter, the wider
    /// right-hand column spanning both rows so badges never collide with the notch).
    pub fn badge_rect(&self) -> NormRect {
        match self.shape {
            KeyShape::Rect(r) => r,
            KeyShape::IsoEnter {
                top_rect, bot_rect, ..
            } => NormRect::new(bot_rect.x0, top_rect.y0, bot_rect.x1, bot_rect.y1),
        }
    }

    pub fn is_iso_enter(&self) -> bool {
        matches!(self.shape, KeyShape::IsoEnter { .. })
    }
}

/// Shared single-source-of-truth transform mapping normalized photo space (0..1)
/// onto widget-local coordinates inside the stage panel. Used identically by:
/// 1. WGSL blend-mode shader (`shader.rs`)
/// 2. `tiny-skia` CPU software fallback (`stage_canvas.rs`)
/// 3. 69-key hit-testing, wireframes, and obsidian badges (`stage_canvas.rs`)
#[derive(Debug, Clone, Copy)]
pub struct StageTransform {
    /// Widget-local rectangle where the 16:9 keyboard photo is drawn.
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
        (
            (local.x - self.photo_rect.x) / self.photo_rect.width,
            (local.y - self.photo_rect.y) / self.photo_rect.height,
        )
    }

    pub fn hit_test(&self, local: Point) -> Option<usize> {
        let (nx, ny) = self.to_norm(local);
        if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
            return None;
        }
        KEYS.iter()
            .find(|k| k.contains_norm(nx, ny))
            .map(|k| k.index)
    }
}

pub const KEYS: [PhysicalKeySpec; KEY_COUNT] = [

    PhysicalKeySpec { index: 0, row: 1, col: 0, pos: 22, label: "Esc", factory_fn_legend: "' \"", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.115809, 0.362745, 0.162868, 0.447712)) },
    PhysicalKeySpec { index: 1, row: 1, col: 1, pos: 23, label: "1", factory_fn_legend: "F1", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.165074, 0.362745, 0.213603, 0.447712)) },
    PhysicalKeySpec { index: 2, row: 1, col: 2, pos: 24, label: "2", factory_fn_legend: "F2", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.215809, 0.362745, 0.265809, 0.447712)) },
    PhysicalKeySpec { index: 3, row: 1, col: 3, pos: 25, label: "3", factory_fn_legend: "F3", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.268015, 0.362745, 0.316912, 0.447712)) },
    PhysicalKeySpec { index: 4, row: 1, col: 4, pos: 26, label: "4", factory_fn_legend: "F4", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.319118, 0.362745, 0.368382, 0.447712)) },
    PhysicalKeySpec { index: 5, row: 1, col: 5, pos: 27, label: "5", factory_fn_legend: "F5", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.370588, 0.362745, 0.419485, 0.447712)) },
    PhysicalKeySpec { index: 6, row: 1, col: 6, pos: 28, label: "6", factory_fn_legend: "F6", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.421691, 0.362745, 0.470221, 0.447712)) },
    PhysicalKeySpec { index: 7, row: 1, col: 7, pos: 29, label: "7", factory_fn_legend: "F7", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.472426, 0.362745, 0.521691, 0.447712)) },
    PhysicalKeySpec { index: 8, row: 1, col: 8, pos: 30, label: "8", factory_fn_legend: "F8", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.523897, 0.362745, 0.572794, 0.447712)) },
    PhysicalKeySpec { index: 9, row: 1, col: 9, pos: 31, label: "9", factory_fn_legend: "F9", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.575, 0.362745, 0.623897, 0.447712)) },
    PhysicalKeySpec { index: 10, row: 1, col: 10, pos: 32, label: "0", factory_fn_legend: "F10", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.626103, 0.362745, 0.675, 0.447712)) },
    PhysicalKeySpec { index: 11, row: 1, col: 11, pos: 33, label: "-", factory_fn_legend: "F11", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.677206, 0.362745, 0.726471, 0.447712)) },
    PhysicalKeySpec { index: 12, row: 1, col: 12, pos: 34, label: "=", factory_fn_legend: "F12", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.728676, 0.362745, 0.777574, 0.447712)) },
    PhysicalKeySpec { index: 13, row: 1, col: 14, pos: 36, label: "Bksp", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.779779, 0.362745, 0.879044, 0.447712)) },
    PhysicalKeySpec { index: 14, row: 1, col: 16, pos: 38, label: "Del", factory_fn_legend: "RGB", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.88125, 0.362745, 0.929044, 0.447712)) },
    PhysicalKeySpec { index: 15, row: 2, col: 0, pos: 44, label: "Tab", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.115809, 0.451634, 0.188603, 0.538562)) },
    PhysicalKeySpec { index: 16, row: 2, col: 1, pos: 45, label: "Q", factory_fn_legend: "REC", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.190809, 0.451634, 0.238971, 0.538562)) },
    PhysicalKeySpec { index: 17, row: 2, col: 2, pos: 46, label: "W", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.241176, 0.451634, 0.291176, 0.538562)) },
    PhysicalKeySpec { index: 18, row: 2, col: 3, pos: 47, label: "E", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.293382, 0.451634, 0.342279, 0.538562)) },
    PhysicalKeySpec { index: 19, row: 2, col: 4, pos: 48, label: "R", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.344485, 0.451634, 0.394118, 0.538562)) },
    PhysicalKeySpec { index: 20, row: 2, col: 5, pos: 49, label: "T", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.396324, 0.451634, 0.445221, 0.538562)) },
    PhysicalKeySpec { index: 21, row: 2, col: 6, pos: 50, label: "Y", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.447426, 0.451634, 0.496324, 0.538562)) },
    PhysicalKeySpec { index: 22, row: 2, col: 7, pos: 51, label: "U", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.498529, 0.451634, 0.547794, 0.538562)) },
    PhysicalKeySpec { index: 23, row: 2, col: 8, pos: 52, label: "I", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.55, 0.451634, 0.598897, 0.538562)) },
    PhysicalKeySpec { index: 24, row: 2, col: 9, pos: 53, label: "O", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.601103, 0.451634, 0.650735, 0.538562)) },
    PhysicalKeySpec { index: 25, row: 2, col: 10, pos: 54, label: "P", factory_fn_legend: "PrtSc", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.652941, 0.451634, 0.701838, 0.538562)) },
    PhysicalKeySpec { index: 26, row: 2, col: 11, pos: 55, label: "´", factory_fn_legend: "ScrLk", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.704044, 0.451634, 0.752941, 0.538562)) },
    PhysicalKeySpec { index: 27, row: 2, col: 12, pos: 56, label: "[", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.755147, 0.451634, 0.802206, 0.538562)) },
    PhysicalKeySpec { index: 28, row: 2, col: 16, pos: 60, label: "Home", factory_fn_legend: "RGB", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.883824, 0.451634, 0.929044, 0.538562)) },
    PhysicalKeySpec { index: 29, row: 3, col: 0, pos: 66, label: "CapsLk", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.115809, 0.542484, 0.201103, 0.629412)) },
    PhysicalKeySpec { index: 30, row: 3, col: 2, pos: 68, label: "A", factory_fn_legend: "Play", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.203309, 0.542484, 0.252574, 0.629412)) },
    PhysicalKeySpec { index: 31, row: 3, col: 3, pos: 69, label: "S", factory_fn_legend: "Prev", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.254779, 0.542484, 0.304044, 0.629412)) },
    PhysicalKeySpec { index: 32, row: 3, col: 4, pos: 70, label: "D", factory_fn_legend: "Next", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.30625, 0.542484, 0.355515, 0.629412)) },
    PhysicalKeySpec { index: 33, row: 3, col: 5, pos: 71, label: "F", factory_fn_legend: "Mute", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.357721, 0.542484, 0.406618, 0.629412)) },
    PhysicalKeySpec { index: 34, row: 3, col: 6, pos: 72, label: "G", factory_fn_legend: "Vol-", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.408824, 0.542484, 0.458088, 0.629412)) },
    PhysicalKeySpec { index: 35, row: 3, col: 7, pos: 73, label: "H", factory_fn_legend: "Vol+", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.460294, 0.542484, 0.509559, 0.629412)) },
    PhysicalKeySpec { index: 36, row: 3, col: 8, pos: 74, label: "J", factory_fn_legend: "Ins", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.511765, 0.542484, 0.560662, 0.629412)) },
    PhysicalKeySpec { index: 37, row: 3, col: 9, pos: 75, label: "K", factory_fn_legend: "Pause", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.562868, 0.542484, 0.611765, 0.629412)) },
    PhysicalKeySpec { index: 38, row: 3, col: 10, pos: 76, label: "L", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.613971, 0.542484, 0.663235, 0.629412)) },
    PhysicalKeySpec { index: 39, row: 3, col: 11, pos: 77, label: "Ç", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.665441, 0.542484, 0.714706, 0.629412)) },
    PhysicalKeySpec { index: 40, row: 3, col: 12, pos: 78, label: "~", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.716912, 0.542484, 0.766176, 0.629412)) },
    PhysicalKeySpec { index: 41, row: 3, col: 13, pos: 79, label: "]", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.768382, 0.542484, 0.814338, 0.629412)) },
    PhysicalKeySpec { index: 42, row: 3, col: 14, pos: 80, label: "Enter", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::IsoEnter {
        poly: [(0.804412, 0.451634), (0.88125, 0.451634), (0.88125, 0.629412), (0.816544, 0.629412), (0.816544, 0.540523), (0.804412, 0.540523)],
        top_rect: NormRect::new(0.804412, 0.451634, 0.88125, 0.540523),
        bot_rect: NormRect::new(0.816544, 0.540523, 0.88125, 0.629412),
    } },
    PhysicalKeySpec { index: 43, row: 3, col: 16, pos: 82, label: "PgUp", factory_fn_legend: "FW", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.883456, 0.542484, 0.929044, 0.629412)) },
    PhysicalKeySpec { index: 44, row: 4, col: 0, pos: 88, label: "LShift", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.115809, 0.633333, 0.176838, 0.718954)) },
    PhysicalKeySpec { index: 45, row: 4, col: 1, pos: 89, label: "\\", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.179044, 0.633333, 0.227206, 0.718954)) },
    PhysicalKeySpec { index: 46, row: 4, col: 2, pos: 90, label: "Z", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.229412, 0.633333, 0.278309, 0.718954)) },
    PhysicalKeySpec { index: 47, row: 4, col: 3, pos: 91, label: "X", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.280515, 0.633333, 0.329779, 0.718954)) },
    PhysicalKeySpec { index: 48, row: 4, col: 4, pos: 92, label: "C", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.331985, 0.633333, 0.38125, 0.718954)) },
    PhysicalKeySpec { index: 49, row: 4, col: 5, pos: 93, label: "V", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.383456, 0.633333, 0.432353, 0.718954)) },
    PhysicalKeySpec { index: 50, row: 4, col: 6, pos: 94, label: "B", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.434559, 0.633333, 0.484191, 0.718954)) },
    PhysicalKeySpec { index: 51, row: 4, col: 7, pos: 95, label: "N", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.486397, 0.633333, 0.535294, 0.718954)) },
    PhysicalKeySpec { index: 52, row: 4, col: 8, pos: 96, label: "M", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.5375, 0.633333, 0.586029, 0.718954)) },
    PhysicalKeySpec { index: 53, row: 4, col: 9, pos: 97, label: ",", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.588235, 0.633333, 0.638235, 0.718954)) },
    PhysicalKeySpec { index: 54, row: 4, col: 10, pos: 98, label: ".", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.640441, 0.633333, 0.688971, 0.718954)) },
    PhysicalKeySpec { index: 55, row: 4, col: 11, pos: 99, label: "/", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.691176, 0.633333, 0.740074, 0.718954)) },
    PhysicalKeySpec { index: 56, row: 4, col: 13, pos: 101, label: "RShift", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.742279, 0.633333, 0.829412, 0.718954)) },
    PhysicalKeySpec { index: 57, row: 4, col: 15, pos: 103, label: "↑", factory_fn_legend: "Bri+", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.831618, 0.633333, 0.88125, 0.718954)) },
    PhysicalKeySpec { index: 58, row: 4, col: 16, pos: 104, label: "PgDn", factory_fn_legend: "End", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.883456, 0.633333, 0.929044, 0.718954)) },
    PhysicalKeySpec { index: 59, row: 5, col: 0, pos: 110, label: "LCtrl", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.115809, 0.722876, 0.177206, 0.811111)) },
    PhysicalKeySpec { index: 60, row: 5, col: 1, pos: 111, label: "Win", factory_fn_legend: "Lock", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.179412, 0.722876, 0.241176, 0.811111)) },
    PhysicalKeySpec { index: 61, row: 5, col: 2, pos: 112, label: "LAlt", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.243382, 0.722876, 0.305882, 0.811111)) },
    PhysicalKeySpec { index: 62, row: 5, col: 6, pos: 116, label: "Space", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.308088, 0.722876, 0.623897, 0.811111)) },
    PhysicalKeySpec { index: 63, row: 5, col: 9, pos: 119, label: "RAlt", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.626103, 0.722876, 0.675368, 0.811111)) },
    PhysicalKeySpec { index: 64, row: 5, col: 11, pos: 121, label: "Fn", factory_fn_legend: "Fn", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.677574, 0.722876, 0.727206, 0.811111)) },
    PhysicalKeySpec { index: 65, row: 5, col: 12, pos: 122, label: "RCtrl", factory_fn_legend: "", factory_fn_reserved: false, shape: KeyShape::Rect(NormRect::new(0.729412, 0.722876, 0.777574, 0.811111)) },
    PhysicalKeySpec { index: 66, row: 5, col: 14, pos: 124, label: "←", factory_fn_legend: "Spd-", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.779779, 0.722876, 0.829779, 0.811111)) },
    PhysicalKeySpec { index: 67, row: 5, col: 15, pos: 125, label: "↓", factory_fn_legend: "Bri-", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.831985, 0.722876, 0.880147, 0.811111)) },
    PhysicalKeySpec { index: 68, row: 5, col: 16, pos: 126, label: "→", factory_fn_legend: "Spd+", factory_fn_reserved: true, shape: KeyShape::Rect(NormRect::new(0.882353, 0.722876, 0.929044, 0.811111)) },
];


pub fn find_by_matrix(row: u8, col: u8) -> Option<usize> {
    KEYS.iter().find(|k| k.row == row && k.col == col).map(|k| k.index)
}

pub fn zone_wasd() -> Vec<usize> {
    [(2, 2), (3, 2), (3, 3), (3, 4)]
        .into_iter()
        .filter_map(|(r, c)| find_by_matrix(r, c))
        .collect()
}

pub fn zone_arrows() -> Vec<usize> {
    [(4, 15), (5, 14), (5, 15), (5, 16)]
        .into_iter()
        .filter_map(|(r, c)| find_by_matrix(r, c))
        .collect()
}

pub fn zone_numbers() -> Vec<usize> {
    (1..=12)
        .filter_map(|c| find_by_matrix(1, c))
        .collect()
}

pub fn zone_modifiers() -> Vec<usize> {
    [
        (1, 0), (1, 14), (2, 0), (3, 0), (3, 14),
        (4, 0), (4, 13), (5, 0), (5, 1), (5, 2),
        (5, 9), (5, 11), (5, 12),
    ]
    .into_iter()
    .filter_map(|(r, c)| find_by_matrix(r, c))
    .collect()
}
