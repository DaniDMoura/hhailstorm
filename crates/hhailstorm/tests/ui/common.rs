//! Shared `iced_test::Simulator` harness for headless `tiny-skia` UI tests.
//!
//! Note on `iced_test::Simulator` pointer events:
//! `ui.point_at(pt)` updates the simulator's cursor position without emitting
//! `Event::Mouse(CursorMoved)`, while `ui.simulate([CursorMoved])` does not move
//! the simulator cursor. Use [`click_at`] and [`drag_across`] so both stay in sync.
//!
//! `Simulator::find("...")` matches exact text-widget content, not substrings.

use std::time::Duration;

use hhailstorm::app::{App, Message, STAGE_CANVAS_ID};
use hhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use hhailstorm::stage::{StageTransform, key_shape};
use hhailstorm::theme::FONT_UI;
use hhailstorm_core::domain::Locale;
use hhailstorm_core::matrix::PhysicalKey;
use hhailstorm_core::storage::ProfileStore;
use hhailstorm_hid::mock::{
    MockHidTransport, MockHotplug, MockHotplugController, MockObserver, NoopClock,
};
use hhailstorm_hid::transport::HardwareConnection;
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
use iced::mouse;
use iced::widget::Id;
use iced::{Event, Point, Rectangle, Settings, Size};
use iced_test::Simulator;
use iced_test::selector::id as widget_id;
use tempfile::TempDir;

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

pub fn click_and_apply(app: &mut App, label: &str) -> usize {
    let mut ui = simulator_for(app);
    ui.click(label)
        .unwrap_or_else(|e| panic!("failed to click {label:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    msgs.into_iter().map(|msg| app.update(msg).units()).sum()
}

pub fn click_id_and_apply(app: &mut App, id_val: impl Into<Id>) -> usize {
    let id = id_val.into();
    let mut ui = simulator_for(app);
    ui.click(widget_id(id.clone()))
        .unwrap_or_else(|e| panic!("failed to click id {id:?}: {e:?}"));
    let msgs: Vec<Message> = ui.into_messages().collect();
    msgs.into_iter().map(|msg| app.update(msg).units()).sum()
}

pub fn pump_until<F>(app: &mut App, mut predicate: F) -> usize
where
    F: FnMut(&HardwareEvent) -> bool,
{
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let mut units = 0;
    while std::time::Instant::now() < deadline {
        if let Some(ev) = app.hardware().recv_event_timeout(Duration::from_millis(50)) {
            let matched = predicate(&ev);
            units += app.update(Message::HardwareEvent(ev)).units();
            if matched {
                return units;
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

pub fn stage_key_point(stage_bounds: Rectangle, key: PhysicalKey) -> Point {
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, stage_bounds.size()));
    let (nx, ny) = key_shape(key).bounding_rect().center();
    let local = tf.to_local(nx, ny);
    Point::new(stage_bounds.x + local.x, stage_bounds.y + local.y)
}

pub fn click_stage_key(app: &mut App, key: PhysicalKey) {
    let mut ui = simulator_for(app);
    let stage_bounds = ui
        .find(widget_id(STAGE_CANVAS_ID))
        .unwrap()
        .visible_bounds()
        .unwrap();
    click_at(
        &mut ui,
        mouse::Button::Left,
        stage_key_point(stage_bounds, key),
    );
    let msgs: Vec<Message> = ui.into_messages().collect();
    for msg in msgs {
        let _ = app.update(msg);
    }
}

pub fn connect_mock_app(
    store: ProfileStore,
    epoch_ms: u16,
) -> (App, MockObserver, NoopClock, MockHotplugController) {
    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(epoch_ms);
    let (hotplug, hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    (app, observer, clock, hp_ctrl)
}

pub fn setup_connected_app_with_store(
    epoch_ms: u16,
    init_store: impl FnOnce(&mut ProfileStore),
) -> (TempDir, App, MockObserver, NoopClock) {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();
    init_store(&mut store);

    let (app, observer, clock, _hp_ctrl) = connect_mock_app(store, epoch_ms);
    (dir, app, observer, clock)
}
