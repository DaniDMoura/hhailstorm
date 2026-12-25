//! Embedded runtime assets (`include_bytes!`) for single-binary distribution (ADR-0004).

pub const APP_ID: &str = "io.github.danidmoura.hhailstorm";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const APP_REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// Optimized `2080×1170` (exact 16:9) studio photo of the Husky Hailstorm 65% ABNT2.
pub const STAGE_PHOTO_PNG: &[u8] = include_bytes!("../../../assets/husky-hailstorm-stage.png");

/// Embedded OFL-1.1 `Inter` variable TTF font.
pub const FONT_INTER_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Inter-Variable.ttf");

/// Embedded OFL-1.1 `Spline Sans Mono` variable TTF font.
pub const FONT_MONO_BYTES: &[u8] =
    include_bytes!("../../../assets/fonts/SplineSansMono-Variable.ttf");
