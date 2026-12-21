//! Shared `iced_test::Simulator` harness for headless `tiny-skia` UI tests.
//!
//! Note on `iced_test::Simulator` pointer events:
//! `ui.point_at(pt)` updates the simulator's cursor position without emitting
//! `Event::Mouse(CursorMoved)`, while `ui.simulate([CursorMoved])` does not move
//! the simulator cursor. Use [`click_at`] and [`drag_across`] so both stay in sync.

use hhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use hhailstorm::theme::FONT_UI;
use iced::mouse;
use iced::{Event, Point, Settings};
use iced_test::Simulator;

pub fn test_settings() -> Settings {
    Settings {
        default_font: FONT_UI,
        fonts: vec![FONT_INTER_BYTES.into(), FONT_MONO_BYTES.into()],
        ..Settings::default()
    }
}

pub fn click_at<M>(ui: &mut Simulator<'_, M>, button: mouse::Button, pt: Point) {
    ui.point_at(pt);
    ui.simulate([
        Event::Mouse(mouse::Event::ButtonPressed(button)),
        Event::Mouse(mouse::Event::ButtonReleased(button)),
    ]);
}

pub fn drag_across<M>(ui: &mut Simulator<'_, M>, button: mouse::Button, points: &[Point]) {
    let Some((&first, rest)) = points.split_first() else {
        return;
    };
    ui.point_at(first);
    ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(button))]);
    for &pt in rest {
        ui.point_at(pt);
        ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: pt })]);
    }
    ui.simulate([Event::Mouse(mouse::Event::ButtonReleased(button))]);
}
