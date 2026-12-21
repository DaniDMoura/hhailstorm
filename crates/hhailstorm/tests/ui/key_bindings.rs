use std::time::Duration;

use hhailstorm::app::{App, Message, STAGE_CANVAS_ID, Screen, Shortcut};
use hhailstorm::key_bindings::{
    KEY_SEARCH_INPUT_ID, KeyBindingsEvent, ModifierSide, ModifierSlot, iced_key_to_hid_usage,
};
use hhailstorm::stage::{BadgeCategory, KeyOverlay, StageEvent, StageTransform, key_shape};
use hhailstorm_core::domain::{
    ComboModifiers, HidModifier, KeyBinding, Layer, Locale, MediaAction, MouseAction, SyncState,
};
use hhailstorm_core::matrix::{PHYSICAL_KEYS, PhysicalKey, RESERVED_FN_KEY_COUNT};
use hhailstorm_core::protocol::{
    LAYER_PACKETS_PER_LAYER, LAYER_TOTAL_PACKETS, MACRO_TOTAL_PACKETS, Opcode,
};
use hhailstorm_core::storage::ProfileStore;
use hhailstorm_hid::mock::{MockHidTransport, MockHotplug, NoopClock};
use hhailstorm_hid::transport::HardwareConnection;
use hhailstorm_hid::worker::{HardwareEvent, HardwareWorker};
use iced::keyboard::key::{Code, Physical};
use iced::keyboard::{Key, Location};
use iced::{Point, Rectangle, mouse};
use iced_test::selector::id as widget_id;
use tempfile::TempDir;
use uuid::Uuid;

use super::common::{click_and_apply, click_at, pump_until, simulator_for};

fn stage_key_point(stage_bounds: Rectangle, key: PhysicalKey) -> Point {
    let tf = StageTransform::fit(Rectangle::new(Point::ORIGIN, stage_bounds.size()));
    let (nx, ny) = key_shape(key).bounding_rect().center();
    let local = tf.to_local(nx, ny);
    Point::new(stage_bounds.x + local.x, stage_bounds.y + local.y)
}

fn extract_0x18_entry(packets: &[[u8; 64]], layer_offset: usize, pos: u8) -> [u8; 4] {
    let pos = usize::from(pos);
    let pkt_idx = pos / 14;
    let slot_in_pkt = pos % 14;
    let offset = 6 + slot_in_pkt * 4;
    let bytes = &packets[layer_offset + pkt_idx];
    [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]
}

fn setup_connected_app() -> (TempDir, App, hhailstorm_hid::mock::MockObserver, NoopClock) {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    let mock = MockHidTransport::connected_hailstorm("/dev/hidraw6");
    let observer = mock.observer();
    let clock = NoopClock::new(0x3141);
    let (hotplug, _hp_ctrl) = MockHotplug::new();
    let handle = HardwareWorker::spawn(mock, clock.clone(), hotplug);

    let mut app = App::new(store, handle);
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    (dir, app, observer, clock)
}

#[test]
fn fn_layer_enforces_read_only_lockout_on_all_34_firmware_reserved_keys_and_disallows_fn() {
    let (_dir, mut app, _observer, _clock) = setup_connected_app();

    // Navigate to Screen 3 (Remapeamento) and click PhysicalKey::W via real Simulator pointer event
    click_and_apply(&mut app, "Remapeamento");
    assert_eq!(app.screen(), Screen::KeyBindings);
    {
        let mut ui = simulator_for(&app);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        click_at(
            &mut ui,
            mouse::Button::Left,
            stage_key_point(stage_bounds, PhysicalKey::W),
        );
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    assert_eq!(app.key_bindings().selected_key(), PhysicalKey::W);

    click_and_apply(&mut app, "Camada FN");
    assert_eq!(app.key_bindings().active_layer(), Layer::Fn);

    // Exactly 34 keys render as dimmed LockedFn chips on FN Layer
    let locked_overlays = app
        .stage_overlays()
        .iter()
        .filter(|ov| matches!(ov, KeyOverlay::LockedFn { .. }))
        .count();
    assert_eq!(locked_overlays, RESERVED_FN_KEY_COUNT);

    // Every one of the 34 reserved keys opens read-only and ignores edit mutations
    let mut checked_reserved = 0;
    for meta in &PHYSICAL_KEYS {
        let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
            key: meta.key,
            shift: false,
            right_button: false,
        }));
        if meta.factory_fn_reserved {
            checked_reserved += 1;
            assert!(app.key_bindings().is_selected_key_locked());

            // Attempt mutations -> all ignored
            let _ = app.update(Message::KeyBindings(KeyBindingsEvent::DisableKey));
            let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMedia(
                MediaAction::PlayPause,
            )));
            let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMouse(
                MouseAction::WheelUp,
            )));
            let _ = app.update(Message::KeyBindings(KeyBindingsEvent::CapturedUsage(0x68)));
            assert_eq!(
                app.draft().working().layers.binding(Layer::Fn, meta.key),
                KeyBinding::Default
            );
        } else {
            assert!(!app.key_bindings().is_selected_key_locked());
        }
    }
    assert_eq!(checked_reserved, RESERVED_FN_KEY_COUNT);

    // Inspect a locked key (Num1 -> Fn + 1 -> F1) in Simulator: read-only notice shown, edit actions absent
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Num1,
        shift: false,
        right_button: false,
    }));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Fn + 1 → F1 — reservado pelo firmware").is_ok());
        assert!(ui.find("Desativar Tecla").is_err());
        assert!(ui.find("Capturar tecla").is_err());
    }

    // Select an editable FN Layer key (L): Fn binding is disallowed, Mouse Wheel Up succeeds
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::L,
        shift: false,
        right_button: false,
    }));
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::AssignFn));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Fn, PhysicalKey::L),
        KeyBinding::Default
    );

    click_and_apply(&mut app, "Mouse");
    click_and_apply(&mut app, "Roda ↑");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Fn, PhysicalKey::L),
        KeyBinding::Mouse {
            action: MouseAction::WheelUp
        }
    );
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::L.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Mouse && b.short_label == "Whl↑"
    ));

    app.hardware().shutdown();
}

#[test]
fn live_key_capture_searchable_dropdown_and_two_modifier_lockout_with_left_right_toggle() {
    let (_dir, mut app, _observer, _clock) = setup_connected_app();

    // Verify ABNT2 physical HID capture mapping directly
    assert_eq!(
        iced_key_to_hid_usage(
            Physical::Code(Code::Backslash),
            &Key::Unidentified,
            Location::Standard
        ),
        Some(0x32)
    );
    assert_eq!(
        iced_key_to_hid_usage(
            Physical::Code(Code::IntlRo),
            &Key::Unidentified,
            Location::Standard
        ),
        Some(0x87)
    );
    assert_eq!(
        iced_key_to_hid_usage(
            Physical::Code(Code::F13),
            &Key::Unidentified,
            Location::Standard
        ),
        Some(0x68)
    );
    assert_eq!(
        iced_key_to_hid_usage(
            Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
            &Key::Character(";".into()),
            Location::Standard
        ),
        Some(0x38)
    );
    assert_eq!(
        iced_key_to_hid_usage(
            Physical::Unidentified(iced::keyboard::key::NativeCode::Unidentified),
            &Key::Character("'".into()),
            Location::Standard
        ),
        Some(0x35)
    );

    click_and_apply(&mut app, "Remapeamento");
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::W,
        shift: false,
        right_button: false,
    }));

    // Live capture: arm -> Esc cancels without changing binding
    click_and_apply(&mut app, "Capturar tecla");
    assert!(app.key_bindings().is_capturing());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Pressione uma tecla… (Esc cancela)").is_ok());
    }
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.key_bindings().is_capturing());
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Default
    );

    // Live capture: arm -> capture F13 (0x68)
    click_and_apply(&mut app, "Capturar tecla");
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::CapturedUsage(0x68)));
    assert!(!app.key_bindings().is_capturing());
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Standard { usage: 0x68 }
    );
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::W.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Standard && b.short_label == "F13"
    ));

    // 2-modifier combo with Left/Right side toggle and automatic lockout at 2 modifiers
    click_and_apply(&mut app, "Ctrl"); // LeftCtrl (0xE0)
    click_and_apply(&mut app, "Dir");
    assert_eq!(app.key_bindings().modifier_side(), ModifierSide::Right);
    click_and_apply(&mut app, "Shift"); // RightShift (0xE5)

    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Combo {
            modifiers: ComboModifiers::two(HidModifier::LeftCtrl, HidModifier::RightShift).unwrap(),
            usage: 0x68,
        }
    );
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::W.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Combo
    ));

    // Inline "máx. 2" indicator visible and 3rd modifier locked out
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("máx. 2").is_ok());
        assert!(ui.find("LCtrl").is_ok());
        assert!(ui.find("RShift").is_ok());
    }
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleModifier(
        ModifierSlot::Alt,
    )));
    assert_eq!(app.key_bindings().pending_modifiers().len(), 2);

    // Unselecting LCtrl unlocks the 2-mod cap
    click_and_apply(&mut app, "LCtrl");
    assert_eq!(
        app.key_bindings().pending_modifiers(),
        &[HidModifier::RightShift]
    );

    // Searchable categorized dropdown: search "cedilha" and pick Ç (0x33)
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleKeyDropdown));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find(widget_id(KEY_SEARCH_INPUT_ID)).is_ok());
    }
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::SearchQueryChanged(
        "cedilha".to_string(),
    )));
    click_and_apply(&mut app, "Ç (Cedilha)");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Combo {
            modifiers: ComboModifiers::one(HidModifier::RightShift),
            usage: 0x33,
        }
    );

    // Toggling a combo modifier when a bare modifier is bound holds pending modifiers without
    // silently overwriting with the Physical Key's factory usage
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickStandardUsage(
        0xE0,
    )));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Standard { usage: 0xE0 }
    );
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::ToggleModifier(
        ModifierSlot::Shift,
    )));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Standard { usage: 0xE0 }
    );

    // Quick actions: Disable Key -> Reset Key -> Reset Layer
    click_and_apply(&mut app, "Desativar Tecla");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Disabled
    );
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::W.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Disabled && b.short_label == "Off"
    ));

    click_and_apply(&mut app, "Restaurar Padrão");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::W),
        KeyBinding::Default
    );
    assert_eq!(
        app.stage_overlays()[PhysicalKey::W.index()],
        KeyOverlay::None
    );

    app.hardware().shutdown();
}

#[test]
fn media_mouse_and_macro_budget_ui_controls_work_end_to_end() {
    let (_dir, mut app, _observer, _clock) = setup_connected_app();

    click_and_apply(&mut app, "Remapeamento");
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::E,
        shift: false,
        right_button: false,
    }));

    // Media category lists all 15 verified WitMod actions
    click_and_apply(&mut app, "Mídia");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Reproduzir / Pausar").is_ok());
        assert!(ui.find("Brilho da Tela −").is_ok());
        assert!(ui.find("Calculadora").is_ok());
    }
    click_and_apply(&mut app, "Reproduzir / Pausar");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::E),
        KeyBinding::Media {
            action: MediaAction::PlayPause
        }
    );
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::E.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Media && b.short_label == "Play"
    ));

    // Macro category shows X / 10 budget and enforces 10-slot limit
    click_and_apply(&mut app, "Macro");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("0 / 10 slots").is_ok());
    }

    // Occupy 10 macro slots on other keys -> 11th key shows limit warning and blocks binding
    let macro_id = Uuid::new_v4();
    let ten_keys = [
        PhysicalKey::Q,
        PhysicalKey::W,
        PhysicalKey::R,
        PhysicalKey::T,
        PhysicalKey::Y,
        PhysicalKey::U,
        PhysicalKey::I,
        PhysicalKey::O,
        PhysicalKey::P,
        PhysicalKey::L,
    ];
    for &k in &ten_keys {
        let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
            key: k,
            shift: false,
            right_button: false,
        }));
        let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMacro(macro_id)));
    }
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Z,
        shift: false,
        right_button: false,
    }));
    click_and_apply(&mut app, "Macro");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("10 / 10 slots").is_ok());
        assert!(
            ui.find("Limite de 10 slots de macro atingido neste perfil.")
                .is_ok()
        );
    }
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::PickMacro(macro_id)));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::Z),
        KeyBinding::Default
    );

    // Restaurar Camada clears all Base Layer custom bindings cleanly
    click_and_apply(&mut app, "Restaurar Camada");
    assert!(app.draft().working().layers.base.is_empty());

    app.hardware().shutdown();
}

#[test]
fn zero_fn_base_layer_modal_gates_apply_and_end_to_end_apply_writes_20_packets_and_drains() {
    let (dir, mut app, observer, clock) = setup_connected_app();

    click_and_apply(&mut app, "Remapeamento");

    // Disable physical Fn key on Base Layer -> zero Fn bindings remain
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::Fn,
        shift: false,
        right_button: false,
    }));
    click_and_apply(&mut app, "Desativar Tecla");
    assert!(!app.draft().working().layers.has_base_fn_binding());

    // Arm live capture then click Apply -> capture auto-cancels and modal suppresses Ctrl+S
    click_and_apply(&mut app, "Capturar tecla");
    assert!(app.key_bindings().is_capturing());
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(!app.key_bindings().is_capturing());
    assert!(app.is_zero_fn_modal_open());
    assert!(!app.is_applying());
    assert_eq!(observer.recorded_reports().len(), 2); // 0x0D + 0x0A only

    let _ = app.update(Message::Shortcut(Shortcut::Save));
    assert!(
        app.draft().is_dirty(),
        "Ctrl+S must be suppressed while modal is open"
    );

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Aplicar sem nenhuma tecla Fn?").is_ok());
        assert!(ui.find("Aplicar mesmo assim").is_ok());
        assert!(ui.find("Cancelar").is_ok());
        // Clicking background area (top-left sidebar region) must be absorbed by opaque modal
        click_at(&mut ui, mouse::Button::Left, Point::new(40.0, 120.0));
        assert!(
            ui.into_messages().next().is_none(),
            "opaque modal backdrop must block pointer clicks behind it"
        );
    }

    // Cancel closes modal without writing
    click_and_apply(&mut app, "Cancelar");
    assert!(!app.is_zero_fn_modal_open());
    assert_eq!(observer.recorded_reports().len(), 2);

    // Esc also closes modal
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(app.is_zero_fn_modal_open());
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_zero_fn_modal_open());

    // Mid-Apply failure on a zero-Fn profile -> RetryApply re-opens modal and succeeds on confirm
    observer.fail_next_write("EIO: transient disconnect on zero-Fn apply");
    click_and_apply(&mut app, "Aplicar no Teclado");
    click_and_apply(&mut app, "Aplicar mesmo assim");
    pump_until(&mut app, |ev| {
        matches!(ev, HardwareEvent::ApplyFailed { .. })
    });
    assert!(!observer.is_open());

    click_and_apply(&mut app, "Tentar novamente");
    assert!(app.is_zero_fn_modal_open());
    click_and_apply(&mut app, "Aplicar mesmo assim");
    assert!(!app.is_zero_fn_modal_open());
    assert!(app.is_applying());

    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert!(!app.is_applying());
    assert_eq!(app.sync_state(), SyncState::Synced);

    let reports = observer.recorded_reports();
    let tail_start = reports.len() - (LAYER_TOTAL_PACKETS + MACRO_TOTAL_PACKETS);
    let layer_pkts = &reports[tail_start..tail_start + LAYER_TOTAL_PACKETS];
    assert!(
        layer_pkts
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte())
    );
    assert!(
        reports[tail_start + LAYER_TOTAL_PACKETS..]
            .iter()
            .all(|p| p[1] == Opcode::Macro.wire_byte())
    );

    // Physical Fn is disabled on Base Layer ([0,0,0,0]) and ABNT2 defaults stay intact
    assert_eq!(
        extract_0x18_entry(layer_pkts, 0, PhysicalKey::Fn.pos()),
        [0x00, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        extract_0x18_entry(layer_pkts, 0, PhysicalKey::RightBracket.pos()),
        [0x00, 0x32, 0x00, 0x00]
    );
    assert_eq!(
        extract_0x18_entry(layer_pkts, 0, PhysicalKey::Slash.pos()),
        [0x00, 0x87, 0x00, 0x00]
    );

    // 20 simulated unread 0x18 input reports were drained + 20 x 10ms sleeps recorded
    assert_eq!(observer.pending_stale_inputs_len(), 0);
    assert_eq!(observer.total_drained_reports(), LAYER_TOTAL_PACKETS);
    let ten_ms_sleeps = clock
        .recorded_sleeps()
        .iter()
        .filter(|&&d| d == Duration::from_millis(10))
        .count();
    assert_eq!(ten_ms_sleeps, LAYER_TOTAL_PACKETS);

    // Now bind CapsLock -> Fn on Base Layer and FN+L -> WheelUp: Apply proceeds WITHOUT modal
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::CapsLock,
        shift: false,
        right_button: false,
    }));
    click_and_apply(&mut app, "Fn");
    click_and_apply(&mut app, "Atribuir Fn");
    assert!(app.draft().working().layers.has_base_fn_binding());
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::CapsLock.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Fn && b.short_label == "Fn"
    ));

    click_and_apply(&mut app, "Camada FN");
    let _ = app.update(Message::StageEvent(StageEvent::KeyClicked {
        key: PhysicalKey::L,
        shift: false,
        right_button: false,
    }));
    click_and_apply(&mut app, "Mouse");
    click_and_apply(&mut app, "Roda ↑");

    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(!app.is_zero_fn_modal_open());
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    let reports2 = observer.recorded_reports();
    let tail2_start = reports2.len() - (LAYER_TOTAL_PACKETS + MACRO_TOTAL_PACKETS);
    let second_layer_pkts = &reports2[tail2_start..tail2_start + LAYER_TOTAL_PACKETS];
    assert_eq!(
        extract_0x18_entry(second_layer_pkts, 0, PhysicalKey::CapsLock.pos()),
        [0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        extract_0x18_entry(
            second_layer_pkts,
            LAYER_PACKETS_PER_LAYER,
            PhysicalKey::L.pos()
        ),
        [0x12, 0x01, 0x01, 0x00]
    );
    assert_eq!(observer.pending_stale_inputs_len(), 0);
    assert_eq!(observer.total_drained_reports(), LAYER_TOTAL_PACKETS * 2);

    // Verify sparse JSON persisted on disk
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reopened
            .active_profile()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Fn
    );
    assert_eq!(
        reopened
            .active_profile()
            .layers
            .binding(Layer::Fn, PhysicalKey::L),
        KeyBinding::Mouse {
            action: MouseAction::WheelUp
        }
    );

    app.hardware().shutdown();
}
