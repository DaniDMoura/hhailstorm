//! Shared `iced_test::Simulator` harness for headless `tiny-skia` UI tests.
//!
//! Note on `iced_test::Simulator` pointer events:
//! `ui.point_at(pt)` updates the simulator's cursor position without emitting
//! `Event::Mouse(CursorMoved)`, while `ui.simulate([CursorMoved])` does not move
//! the simulator cursor. Use [`click_at`] and [`drag_across`] so both stay in sync.
//!
//! `Simulator::find("...")` matches exact text-widget content, not substrings.

use std::time::Duration;

use hhailstorm::app::{App, Message};
use hhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use hhailstorm::theme::FONT_UI;
use hhailstorm_hid::worker::HardwareEvent;
use iced::mouse;
use iced::{Event, Point, Settings, Size};
use iced_test::Simulator;
use iced_test::selector::id as widget_id;

pub fn test_settings() -> Settings {
    Settings {
        default_font: FONT_UI,
        fonts: vec![FONT_INTER_BYTES.into(), FONT_MONO_BYTES.into()],
        ..Settings::default()
    }
}

pub fn simulator_for(app: &App) -> Simulator<'_, Message> {
    Simulator::with_size(test_settings(), Size::new(1360.0, 820.0), app.view())
}

pub fn click_and_apply(app: &mut App, label: &str) {
    let mut ui = simulator_for(app);
    ui.click(label)
        .unwrap_or_else(|e| panic!("failed to click {label:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

pub fn click_id_and_apply(app: &mut App, id_str: &'static str) {
    let mut ui = simulator_for(app);
    ui.click(widget_id(id_str))
        .unwrap_or_else(|e| panic!("failed to click id {id_str:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

pub fn pump_until<F>(app: &mut App, mut predicate: F)
where
    F: FnMut(&HardwareEvent) -> bool,
{
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    while std::time::Instant::now() < deadline {
        if let Some(ev) = app.hardware().recv_event_timeout(Duration::from_millis(50)) {
            let matched = predicate(&ev);
            let _ = app.update(Message::HardwareEvent(ev));
            if matched {
                return;
            }
        }
    }
    panic!("timed out waiting for expected HardwareEvent");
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
