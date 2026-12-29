//! Shared `iced_test::Simulator` harness for headless `tiny-skia` UI tests.
//!
//! Note on `iced_test::Simulator` pointer events:
//! `ui.point_at(pt)` updates the simulator's cursor position without emitting
//! `Event::Mouse(CursorMoved)`, while `ui.simulate([CursorMoved])` does not move
//! the simulator cursor. Use [`click_at`] and [`drag_across`] so both stay in sync.
//!
//! `Simulator::find("...")` matches exact text-widget content, not substrings.

use std::time::Duration;

use iced::mouse;
use iced::widget::Id;
use iced::{Color, Event, Point, Rectangle, Settings, Size};
use iced_test::Simulator;
use iced_test::selector::id as widget_id;
use image::RgbaImage;
use openhailstorm::app::{App, Message, STAGE_CANVAS_ID};
use openhailstorm::assets::{FONT_INTER_BYTES, FONT_MONO_BYTES};
use openhailstorm::stage::{StageTransform, key_shape};
use openhailstorm::theme::{self, FONT_UI};
use openhailstorm_core::domain::Locale;
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::mock::{
    MockHidTransport, MockHotplug, MockHotplugController, MockObserver, NoopClock,
};
use openhailstorm_hid::transport::HardwareConnection;
use openhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
use tempfile::TempDir;

pub const DEFAULT_SIZE: Size = Size::new(1360.0, 820.0);
pub const MIN_SIZE: Size = Size::new(1120.0, 680.0);
/// `iced_test::Simulator::snapshot` hardcodes `scale_factor = 2.0`.
pub const SNAPSHOT_SCALE: f32 = 2.0;

pub fn inspector_rect(size: Size) -> Rectangle {
    Rectangle::new(
        Point::new(size.width - 14.0 - 20.0 - 376.0, 34.0),
        Size::new(376.0, size.height - 68.0),
    )
}

pub fn scroll_inspector(ui: &mut Simulator<'_, Message>, size: Size, dy: f32) {
    ui.point_at(Point::new(size.width - 200.0, size.height * 0.5));
    ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
        delta: mouse::ScrollDelta::Pixels { x: 0.0, y: dy },
    })]);
}

pub fn test_settings() -> Settings {
    Settings {
        default_font: FONT_UI,
        fonts: vec![FONT_INTER_BYTES.into(), FONT_MONO_BYTES.into()],
        ..Settings::default()
    }
}

pub fn simulator_for(app: &App) -> Simulator<'_, Message> {
    simulator_for_size(app, DEFAULT_SIZE)
}

pub fn simulator_for_size(app: &App, size: Size) -> Simulator<'_, Message> {
    Simulator::with_size(test_settings(), size, app.view())
}

pub fn capture_rgba(ui: &mut Simulator<'_, Message>) -> RgbaImage {
    let dir = TempDir::new().expect("temp dir for snapshot");
    let snap_base = dir.path().join("frame");
    let snap = ui
        .snapshot(&theme::hailstorm_theme())
        .expect("capture tiny-skia snapshot");
    assert!(
        snap.matches_image(&snap_base)
            .expect("write tiny-skia snapshot PNG"),
        "fresh temp snapshot should always match on first write"
    );
    let png_path = dir.path().join("frame-tiny-skia.png");
    image::open(&png_path)
        .unwrap_or_else(|e| panic!("failed to decode snapshot {}: {e}", png_path.display()))
        .to_rgba8()
}

pub fn color_to_rgb8(color: Color) -> [u8; 3] {
    [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

pub fn sample_rgba(img: &RgbaImage, logical: Point) -> [u8; 4] {
    let px = (logical.x * SNAPSHOT_SCALE).round() as i32;
    let py = (logical.y * SNAPSHOT_SCALE).round() as i32;
    let x = px.clamp(0, img.width() as i32 - 1) as u32;
    let y = py.clamp(0, img.height() as i32 - 1) as u32;
    img.get_pixel(x, y).0
}

pub fn pixel_close(actual: [u8; 4], expected: [u8; 3], tol: u8) -> bool {
    actual[0].abs_diff(expected[0]) <= tol
        && actual[1].abs_diff(expected[1]) <= tol
        && actual[2].abs_diff(expected[2]) <= tol
}

pub fn assert_pixel_rgb(img: &RgbaImage, logical: Point, expected: Color, tol: u8, label: &str) {
    let actual = sample_rgba(img, logical);
    let exp = color_to_rgb8(expected);
    assert!(
        pixel_close(actual, exp, tol),
        "{label} at logical ({:.1}, {:.1}): expected rgb{exp:?} (±{tol}), got rgba{actual:?}",
        logical.x,
        logical.y
    );
}

pub fn assert_no_border_color_along_rect(
    img: &RgbaImage,
    rect: Rectangle,
    forbidden: &[Color],
    tol: u8,
    label: &str,
) {
    // Sample along all 4 edges (inset 0..=2 logical px) skipping rounded corners.
    let margin = 18.0_f32.min(rect.width * 0.2).min(rect.height * 0.2);
    let x_start = (rect.x + margin) as i32;
    let x_end = (rect.x + rect.width - margin) as i32;
    let y_start = (rect.y + margin) as i32;
    let y_end = (rect.y + rect.height - margin) as i32;

    for &f in forbidden {
        let target = color_to_rgb8(f);
        for d in -2_i32..=2 {
            let y_top = rect.y + d as f32;
            let y_bot = rect.y + rect.height + d as f32;
            for x in (x_start..=x_end).step_by(4) {
                for y in [y_top, y_bot] {
                    let px = sample_rgba(img, Point::new(x as f32, y));
                    assert!(
                        !pixel_close(px, target, tol),
                        "{label}: found forbidden border color rgb{target:?} (±{tol}) as rgba{px:?} at ({x}, {y:.1})"
                    );
                }
            }
            let x_left = rect.x + d as f32;
            let x_right = rect.x + rect.width + d as f32;
            for y in (y_start..=y_end).step_by(4) {
                for x in [x_left, x_right] {
                    let px = sample_rgba(img, Point::new(x, y as f32));
                    assert!(
                        !pixel_close(px, target, tol),
                        "{label}: found forbidden border color rgb{target:?} (±{tol}) as rgba{px:?} at ({x:.1}, {y})"
                    );
                }
            }
        }
    }
}

pub fn has_color_in_rect(img: &RgbaImage, rect: Rectangle, target: Color, tol: u8) -> bool {
    let exp = color_to_rgb8(target);
    let x0 = (rect.x * SNAPSHOT_SCALE).floor().max(0.0) as u32;
    let y0 = (rect.y * SNAPSHOT_SCALE).floor().max(0.0) as u32;
    let x1 = ((rect.x + rect.width) * SNAPSHOT_SCALE)
        .ceil()
        .min(img.width() as f32) as u32;
    let y1 = ((rect.y + rect.height) * SNAPSHOT_SCALE)
        .ceil()
        .min(img.height() as f32) as u32;
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel_close(img.get_pixel(x, y).0, exp, tol) {
                return true;
            }
        }
    }
    false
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
