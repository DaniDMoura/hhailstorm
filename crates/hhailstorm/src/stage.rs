//! Normalized (`0.0..=1.0`) 69-key ABNT2 photo-overlay stage geometry and automatic
//! `tiny-skia` CPU fallback renderer.

use hhailstorm_core::domain::{Lighting, LightingEffect, RgbColor};
use hhailstorm_core::matrix::{PHYSICAL_KEY_COUNT, PHYSICAL_KEYS};
use iced::mouse;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::image;
use iced::{Color, Point, Rectangle, Size};

use crate::theme::AG_STAGE;

pub const PHOTO_WIDTH: f32 = 2080.0;
pub const PHOTO_HEIGHT: f32 = 1170.0;
pub const PHOTO_ASPECT: f32 = PHOTO_WIDTH / PHOTO_HEIGHT;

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

    pub const fn center_x(self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
}

#[derive(Debug, Clone, Copy)]
pub enum KeyShape {
    Rect(NormRect),
    /// 6-vertex clockwise L-polygon for ISO Enter at `(3, 14)` plus two seamless rects.
    IsoEnter {
        poly: [(f32, f32); 6],
        top_rect: NormRect,
        bot_rect: NormRect,
    },
}

impl KeyShape {
    pub const fn center_x(self) -> f32 {
        match self {
            Self::Rect(r) => r.center_x(),
            Self::IsoEnter {
                top_rect, bot_rect, ..
            } => (top_rect.x0 + bot_rect.x1) * 0.5,
        }
    }
}

/// Shared transform mapping normalized photo coordinates `(0..1)` onto widget-local coordinates.
#[derive(Debug, Clone, Copy)]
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
}

/// Normalized 69-key geometry anchored to `assets/husky-hailstorm-stage.png` (exact 16:9).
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

pub fn rgb_to_iced(c: RgbColor) -> Color {
    Color::from_rgb8(c.r, c.g, c.b)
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
            for meta in &PHYSICAL_KEYS {
                colors[meta.index] = lighting.per_key.get(meta.key).map(rgb_to_iced);
            }
        }
        LightingEffect::Static => {
            let c = rgb_to_iced(lighting.color);
            colors.fill(Some(c));
        }
        _ => {
            if lighting.effective_colourful() {
                for (idx, shape) in KEY_SHAPES.iter().enumerate() {
                    let t = ((shape.center_x() - 0.115) / (0.930 - 0.115)).clamp(0.0, 1.0);
                    colors[idx] = Some(hsv_to_color(t * 320.0, 0.82, 1.0));
                }
            } else {
                let c = rgb_to_iced(lighting.color);
                colors.fill(Some(c));
            }
        }
    }

    (colors, brightness)
}

fn hsv_to_color(hue_deg: f32, sat: f32, val: f32) -> Color {
    let h = (hue_deg % 360.0) / 60.0;
    let c = val * sat;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = val - c;
    Color::from_rgb(r1 + m, g1 + m, b1 + m)
}

pub struct StageCanvas<'a> {
    pub photo_handle: &'a image::Handle,
    pub colors: [Option<Color>; PHYSICAL_KEY_COUNT],
    pub brightness: f32,
}

impl<Message> canvas::Program<Message> for StageCanvas<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        // Automatic tiny-skia CPU fallback when `Renderer::Secondary` is active.
        if !matches!(renderer, iced::Renderer::Secondary(_)) {
            return Vec::new();
        }

        let mut frame = Frame::new(renderer, bounds.size());
        let local_bounds = Rectangle::new(Point::ORIGIN, bounds.size());
        let tf = StageTransform::fit(local_bounds);

        frame.fill_rectangle(Point::ORIGIN, bounds.size(), AG_STAGE);
        frame.draw_image(tf.photo_rect, self.photo_handle);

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

        vec![frame.into_geometry()]
    }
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

fn rounded_rect_path(r: Rectangle, radius: f32) -> Path {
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
