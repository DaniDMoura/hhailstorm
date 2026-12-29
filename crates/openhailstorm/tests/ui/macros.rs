use std::time::{Duration, Instant};

use iced::{Point, mouse};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{App, Message, Screen, Shortcut};
use openhailstorm::macros::{
    AddEventKind, MACRO_MOUSE_CAPTURE_ID, MacrosEvent, PlaybackModeChoice, RecordingDelayMode,
};
use openhailstorm::stage::{BadgeCategory, KeyOverlay};
use openhailstorm_core::domain::{
    KeyBinding, Layer, MAX_MACRO_DELAY_MS, MAX_MACRO_EVENTS, MAX_MACRO_SLOTS, Macro, MacroEvent,
    MacroInput, MacroMouseButton, PlaybackMode, Profile, SyncState,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::protocol::{LAYER_TOTAL_PACKETS, MACRO_PACKETS_PER_SLOT, Opcode};
use openhailstorm_core::storage::ProfileStore;
use openhailstorm_hid::mock::{MockObserver, NoopClock};
use openhailstorm_hid::worker::HardwareEvent;
use tempfile::TempDir;
use uuid::Uuid;

use super::common::{
    click_and_apply, click_at, click_stage_key, pump_until, setup_connected_app_with_store,
    simulator_for,
};

fn setup_connected_app() -> (TempDir, App, MockObserver, NoopClock) {
    setup_connected_app_with_store(0x1357, |_| {})
}

#[test]
fn macro_recording_captures_esc_and_mouse_capture_box_timing_and_auto_stops_at_62() {
    let (_dir, mut app, _observer, _clock) = setup_connected_app();

    click_and_apply(&mut app, "Macros");
    assert_eq!(app.screen(), Screen::Macros);

    // Create a new Macro and start recording
    click_and_apply(&mut app, "+ Nova");
    assert!(app.macros().working().is_some());
    assert!(app.macros().is_new_unsaved());

    click_and_apply(&mut app, "Gravar");
    assert!(app.macros().is_recording());
    assert_eq!(app.macros().delay_mode(), RecordingDelayMode::FixedDelay);
    assert_eq!(app.macros().fixed_delay_ms(), 20);

    // Esc shortcut is suppressed while recording so Esc can be recorded as a Macro Event
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(
        app.macros().is_recording(),
        "Esc shortcut must not stop or cancel recording"
    );

    // Keystrokes consumed by a focused text input (e.g. typing in `Atraso fixo`) and their
    // corresponding releases must NOT be recorded as Macro Events.
    let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
        usage: 0x22, // '5' consumed by text_input
        pressed: true,
        consumed: true,
    }));
    let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
        usage: 0x22, // release ignored by text_input -> suppressed by recorder
        pressed: false,
        consumed: false,
    }));
    assert!(app.macros().working().unwrap().events.is_empty());

    // Record Esc press/release (usage 0x29)
    let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
        usage: 0x29,
        pressed: true,
        consumed: false,
    }));
    let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
        usage: 0x29,
        pressed: false,
        consumed: false,
    }));

    // Exercise the dedicated Mouse Capture Box Canvas with REAL Simulator pointer clicks
    // (Left, Right, Middle) against App::view()
    for btn in [
        mouse::Button::Left,
        mouse::Button::Right,
        mouse::Button::Middle,
    ] {
        let mut ui = simulator_for(&app);
        let box_bounds = ui
            .find(widget_id(MACRO_MOUSE_CAPTURE_ID))
            .expect("Mouse Capture Box must be rendered while recording")
            .visible_bounds()
            .unwrap();
        let center = Point::new(
            box_bounds.x + box_bounds.width * 0.5,
            box_bounds.y + box_bounds.height * 0.5,
        );
        click_at(&mut ui, btn, center);
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }

    // 2 Esc events + 6 Mouse events (Left/Right/Middle down+up) = 8 events
    let events = &app.macros().working().unwrap().events;
    assert_eq!(events.len(), 8);
    assert_eq!(events[0], MacroEvent::key(0x29, true, 20));
    assert_eq!(events[1], MacroEvent::key(0x29, false, 20));
    assert_eq!(
        events[2],
        MacroEvent::mouse(MacroMouseButton::Left, true, 20)
    );
    assert_eq!(
        events[3],
        MacroEvent::mouse(MacroMouseButton::Left, false, 20)
    );
    assert_eq!(
        events[4],
        MacroEvent::mouse(MacroMouseButton::Right, true, 20)
    );
    assert_eq!(
        events[5],
        MacroEvent::mouse(MacroMouseButton::Right, false, 20)
    );
    assert_eq!(
        events[6],
        MacroEvent::mouse(MacroMouseButton::Middle, true, 20)
    );
    assert_eq!(
        events[7],
        MacroEvent::mouse(MacroMouseButton::Middle, false, 0)
    );

    // Clicking "Parar gravação" outside the Mouse Capture Box stops cleanly without adding a mouse click
    click_and_apply(&mut app, "Parar gravação");
    assert!(!app.macros().is_recording());
    assert_eq!(app.macros().working().unwrap().events.len(), 8);

    // Edit last event's delay to 500 ms, then resume recording in Real Timing ->
    // resuming must preserve the existing 500 ms delay on event 7 instead of clobbering it to 0.
    let _ = app.update(Message::Macros(MacrosEvent::EventDelayChanged(
        7,
        "500".into(),
    )));
    click_and_apply(&mut app, "Gravar");
    click_and_apply(&mut app, "Atraso real");
    assert_eq!(app.macros().delay_mode(), RecordingDelayMode::RealTiming);

    let mut state = app.macros().clone();
    let t0 = Instant::now();
    assert!(state.record_event_at(MacroInput::Key { usage: 0x04 }, true, t0));
    assert!(state.record_event_at(
        MacroInput::Key { usage: 0x04 },
        false,
        t0 + Duration::from_millis(350)
    ));
    let w_events = &state.working().unwrap().events;
    assert_eq!(w_events[7].delay_ms, 500);
    assert_eq!(w_events[8].delay_ms, 350);
    assert_eq!(w_events[9].delay_ms, 0);

    // Fill up to 62 events on app -> auto-stops cleanly at 62/62
    for i in 0..60 {
        let _ = app.update(Message::Macros(MacrosEvent::RecordedKey {
            usage: 0x04,
            pressed: i % 2 == 0,
            consumed: false,
        }));
    }
    assert_eq!(
        app.macros().working().unwrap().events.len(),
        MAX_MACRO_EVENTS
    );
    assert!(
        !app.macros().is_recording(),
        "recording must auto-stop cleanly at 62 events"
    );

    app.hardware().shutdown();
}

#[test]
fn macro_event_editing_playback_modes_crud_and_dirty_switch_modal() {
    let (dir, mut app, _observer, _clock) = setup_connected_app();

    click_and_apply(&mut app, "Macros");
    click_and_apply(&mut app, "+ Nova");

    // Trying to save with 0 events surfaces validation error and does not write to macros.json;
    // navigating to Screen 1 and clicking Apply also surfaces the error in the shared banner.
    click_and_apply(&mut app, "Salvar");
    assert!(app.macros().validation_error().is_some());
    assert!(app.macro_library().is_empty());

    click_and_apply(&mut app, "Iluminação");
    click_and_apply(&mut app, "Aplicar no Teclado");
    assert!(!app.is_applying());
    assert!(
        app.error_banner().is_some(),
        "dirty invalid Macro must surface a visible banner error on Screens 1–3"
    );
    click_and_apply(&mut app, "Macros");

    // Manually add 2 events (+ Adicionar evento)
    click_and_apply(&mut app, "+ Adicionar evento");
    let _ = app.update(Message::Macros(MacrosEvent::SetAddEventKeyUsage(0x04))); // A
    let _ = app.update(Message::Macros(MacrosEvent::SetAddEventPressed(true)));
    let _ = app.update(Message::Macros(MacrosEvent::AddEventDelayChanged(
        "300".into(),
    )));
    click_and_apply(&mut app, "Adicionar");

    let _ = app.update(Message::Macros(MacrosEvent::SetAddEventKind(
        AddEventKind::Mouse,
    )));
    let _ = app.update(Message::Macros(MacrosEvent::SetAddEventMouseButton(
        MacroMouseButton::Right,
    )));
    let _ = app.update(Message::Macros(MacrosEvent::SetAddEventPressed(false)));
    let _ = app.update(Message::Macros(MacrosEvent::AddEventDelayChanged(
        "15000".into(), // clamps to 9999 ms
    )));
    click_and_apply(&mut app, "Adicionar");

    {
        let evs = &app.macros().working().unwrap().events;
        assert_eq!(evs.len(), 2);
        assert_eq!(evs[0], MacroEvent::key(0x04, true, 300));
        assert_eq!(
            evs[1],
            MacroEvent::mouse(MacroMouseButton::Right, false, MAX_MACRO_DELAY_MS)
        );
    }

    // Inline delay edit clamps >9999 to 9999, reorder down/up, and delete/clear
    let _ = app.update(Message::Macros(MacrosEvent::EventDelayChanged(
        0,
        "12000".into(),
    )));
    assert_eq!(
        app.macros().working().unwrap().events[0].delay_ms,
        MAX_MACRO_DELAY_MS
    );
    let _ = app.update(Message::Macros(MacrosEvent::EventDelayChanged(
        0,
        "250".into(),
    )));
    let _ = app.update(Message::Macros(MacrosEvent::MoveEventDown(0)));
    assert_eq!(
        app.macros().working().unwrap().events[0].input,
        MacroInput::Mouse {
            button: MacroMouseButton::Right
        }
    );
    let _ = app.update(Message::Macros(MacrosEvent::MoveEventUp(1)));
    assert_eq!(
        app.macros().working().unwrap().events[0].input,
        MacroInput::Key { usage: 0x04 }
    );

    // Cycle all 4 Playback Modes including N× stepper (2..=255)
    click_and_apply(&mut app, "N×");
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::Repeat { count: 2 }
    );
    let _ = app.update(Message::Macros(MacrosEvent::StepRepeatCount(3)));
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::Repeat { count: 5 }
    );
    let _ = app.update(Message::Macros(MacrosEvent::RepeatCountChanged(
        "999".into(),
    )));
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::Repeat { count: 255 }
    );
    click_and_apply(&mut app, "Segurar");
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::WhileHeld
    );
    click_and_apply(&mut app, "Alternar");
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::Toggle
    );
    click_and_apply(&mut app, "1×");
    assert_eq!(
        app.macros().working().unwrap().playback_mode,
        PlaybackMode::PlayOnce
    );

    // Save Macro 1 via unified footer -> persisted in macros.json
    let first_id = app.macros().selected_id().unwrap();
    click_and_apply(&mut app, "Salvar");
    assert!(!app.macros().is_new_unsaved());
    assert_eq!(app.macro_library().len(), 1);

    // Rename Macro 1 -> "Combo 1"
    click_and_apply(&mut app, "Renomear");
    let _ = app.update(Message::Macros(MacrosEvent::RenameInputChanged(
        "Combo 1".into(),
    )));
    let _ = app.update(Message::Macros(MacrosEvent::CommitRename));
    assert_eq!(app.macro_library().get(first_id).unwrap().name, "Combo 1");

    // Duplicate Macro -> creates "Combo 1 (cópia)"
    click_and_apply(&mut app, "Duplicar");
    assert_eq!(app.macro_library().len(), 2);
    let dup_id = app.macros().selected_id().unwrap();
    assert_ne!(dup_id, first_id);
    assert_eq!(
        app.macro_library().get(dup_id).unwrap().name,
        "Combo 1 (cópia)"
    );

    // Dirty the duplicate, then click "Combo 1" -> opens dirty-Macro switch modal
    let _ = app.update(Message::Macros(MacrosEvent::SelectPlaybackMode(
        PlaybackModeChoice::Toggle,
    )));
    click_and_apply(&mut app, "Combo 1");
    assert!(app.is_macro_switch_modal_open());

    // Background shortcuts are gated while modal is open
    let _ = app.update(Message::Shortcut(Shortcut::Save));
    assert!(app.is_macro_switch_modal_open());
    assert_eq!(
        app.macro_library().get(dup_id).unwrap().playback_mode,
        PlaybackMode::PlayOnce
    );

    // Esc closes modal without switching
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_macro_switch_modal_open());
    assert_eq!(app.macros().selected_id(), Some(dup_id));

    // Re-trigger switch modal and click "Salvar macro" -> persists Toggle and switches to Combo 1
    click_and_apply(&mut app, "Combo 1");
    assert!(app.is_macro_switch_modal_open());
    click_and_apply(&mut app, "Salvar macro");
    assert!(!app.is_macro_switch_modal_open());
    assert_eq!(app.macros().selected_id(), Some(first_id));
    assert_eq!(
        app.macro_library().get(dup_id).unwrap().playback_mode,
        PlaybackMode::Toggle
    );

    // Verify ClearEvents works cleanly
    click_and_apply(&mut app, "Limpar eventos");
    assert!(app.macros().working().unwrap().events.is_empty());
    // Discard reverts back to saved 2 events
    click_and_apply(&mut app, "Descartar");
    assert_eq!(app.macros().working().unwrap().events.len(), 2);

    // Reload from disk to confirm persistence
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.macros().len(), 2);
    assert_eq!(
        reopened.macros().get(dup_id).unwrap().playback_mode,
        PlaybackMode::Toggle
    );

    app.hardware().shutdown();
}

#[test]
fn macro_triggers_stage_pick_mode_fn_lockout_overlays_and_ten_slot_cap() {
    let alpha = Macro {
        id: Uuid::new_v4(),
        name: "Alpha".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x04, true, 20),
            MacroEvent::key(0x04, false, 0),
        ],
    };
    let beta = Macro {
        id: Uuid::new_v4(),
        name: "Beta".to_string(),
        playback_mode: PlaybackMode::WhileHeld,
        events: vec![
            MacroEvent::key(0x05, true, 20),
            MacroEvent::key(0x05, false, 0),
        ],
    };
    let alpha_id = alpha.id;
    let beta_id = beta.id;

    let (_dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x1357, |store| {
        store.save_macro(alpha).unwrap();
        store.save_macro(beta).unwrap();
    });

    click_and_apply(&mut app, "Macros");
    assert_eq!(app.macros().selected_id(), Some(alpha_id));

    // Enter pick-key mode on Base Layer and click PgUp via real Simulator pointer event
    click_and_apply(&mut app, "Atribuir tecla");
    assert!(app.macros().is_picking_trigger_key());
    click_stage_key(&mut app, PhysicalKey::PgUp);
    assert!(!app.macros().is_picking_trigger_key());
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Macro { macro_id: alpha_id }
    );

    // Switch target layer to FN, enter pick-key mode -> firmware-reserved keys show LockedFn and ignore clicks
    click_and_apply(&mut app, "FN");
    click_and_apply(&mut app, "Atribuir tecla");
    assert!(matches!(
        app.stage_overlays()[PhysicalKey::Num1.index()],
        KeyOverlay::LockedFn { .. }
    ));

    // Opening a blocking modal (e.g. Delete Referenced Macro) clears active FN pick-key mode & LockedFn chips
    click_and_apply(&mut app, "Excluir");
    assert!(app.is_delete_macro_modal_open());
    assert!(!app.macros().is_picking_trigger_key());
    assert!(matches!(
        app.stage_overlays()[PhysicalKey::Num1.index()],
        KeyOverlay::None
    ));
    click_and_apply(&mut app, "Cancelar");
    assert!(!app.is_delete_macro_modal_open());

    // Re-enter FN pick-key mode and test firmware-reserved lockout
    click_and_apply(&mut app, "Atribuir tecla");
    assert!(matches!(
        app.stage_overlays()[PhysicalKey::Num1.index()],
        KeyOverlay::LockedFn { .. }
    ));
    click_stage_key(&mut app, PhysicalKey::Num1);
    assert!(
        app.macros().is_picking_trigger_key(),
        "clicking a firmware-reserved FN key must be ignored"
    );
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Fn, PhysicalKey::Num1),
        KeyBinding::Default
    );

    // Clicking programmable FN key W binds Alpha on FN Layer
    click_stage_key(&mut app, PhysicalKey::W);
    assert!(!app.macros().is_picking_trigger_key());
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Fn, PhysicalKey::W),
        KeyBinding::Macro { macro_id: alpha_id }
    );

    // Select Beta and bind Base · CapsLock -> Alpha's keys become dimmed, Beta's key is bright amber
    click_and_apply(&mut app, "Beta");
    click_and_apply(&mut app, "Base");
    click_and_apply(&mut app, "Atribuir tecla");
    click_stage_key(&mut app, PhysicalKey::CapsLock);

    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::CapsLock.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Macro && !b.dimmed
    ));
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::PgUp.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Macro && b.dimmed
    ));
    assert!(matches!(
        &app.stage_overlays()[PhysicalKey::W.index()],
        KeyOverlay::Badge(b) if b.category == BadgeCategory::Macro && b.dimmed
    ));

    // Telemetry cards reflect Beta + 3 / 10 slots
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Macro Ativa").is_ok());
        assert!(ui.find("Atribuições").is_ok());
        assert!(ui.find("3 / 10").is_ok());
    }

    // Fill remaining 7 slots to reach 10 / 10 cap -> Atribuir tecla is blocked
    let filler_keys = [
        PhysicalKey::Z,
        PhysicalKey::X,
        PhysicalKey::C,
        PhysicalKey::V,
        PhysicalKey::B,
        PhysicalKey::N,
        PhysicalKey::M,
    ];
    for key in filler_keys {
        let _ = app.update(Message::Macros(MacrosEvent::TogglePickTriggerKey));
        click_stage_key(&mut app, key);
    }
    assert_eq!(
        app.draft().working().layers.used_macro_slot_count(),
        MAX_MACRO_SLOTS
    );
    let _ = app.update(Message::Macros(MacrosEvent::TogglePickTriggerKey));
    assert!(
        !app.macros().is_picking_trigger_key(),
        "pick-key mode must stay blocked when 10/10 slots are full"
    );

    // Unbinding one trigger via chip '×' frees a slot back to 9 / 10
    let _ = app.update(Message::Macros(MacrosEvent::UnbindTriggerKey(
        Layer::Base,
        PhysicalKey::CapsLock,
    )));
    assert_eq!(app.draft().working().layers.used_macro_slot_count(), 9);
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Default
    );
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::Z),
        KeyBinding::Macro { macro_id: beta_id }
    );

    app.hardware().shutdown();
}

#[test]
fn screen3_live_integration_sync_transitions_full_0x19_apply_and_affected_profile_delete_modal() {
    let combo = Macro {
        id: Uuid::new_v4(),
        name: "Burst3x".to_string(),
        playback_mode: PlaybackMode::Repeat { count: 3 },
        events: vec![
            MacroEvent::key(0x04, true, 300),
            MacroEvent::key(0x04, false, 1000),
            MacroEvent::mouse(MacroMouseButton::Left, true, 20),
            MacroEvent::mouse(MacroMouseButton::Left, false, 0),
        ],
    };
    let combo_id = combo.id;

    let (dir, mut app, observer, _clock) = setup_connected_app_with_store(0x1357, |store| {
        store.save_macro(combo).unwrap();
        let mut second_profile = Profile::factory_default("Gaming");
        second_profile
            .layers
            .set_binding(
                Layer::Base,
                PhysicalKey::CapsLock,
                KeyBinding::Macro { macro_id: combo_id },
            )
            .unwrap();
        store.save_profile(&second_profile).unwrap();
    });

    // Screen 3 (Remapeamento) live Macro picker sees Burst3x from shared Macro Library
    click_and_apply(&mut app, "Remapeamento");
    click_stage_key(&mut app, PhysicalKey::PgUp);
    click_and_apply(&mut app, "Macro");
    click_and_apply(&mut app, "Burst3x");
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Macro { macro_id: combo_id }
    );

    // Apply full Profile -> writes 0x07 + 5 active 0x19 (slot 0) + 20 0x18 + drains 20 + 45 clear 0x19 (slots 1..10)
    let before_apply = observer.recorded_reports().len();
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    let reports = observer.recorded_reports();
    let seq = &reports[before_apply..];
    assert_eq!(seq.len(), 1 + 5 + LAYER_TOTAL_PACKETS + 45);
    assert_eq!(seq[0][1], Opcode::Lighting.wire_byte());
    // Active slot 0 (seq[1..6]): plain BE delays 300 ms = [0x01, 0x2C] and 1000 ms = [0x03, 0xE8]
    assert_eq!(seq[1][1], Opcode::Macro.wire_byte());
    assert_eq!(seq[1][2], 0); // slot 0
    assert_eq!(&seq[1][14..18], &[0x04, 0x10, 0x01, 0x2C]);
    assert_eq!(&seq[1][18..22], &[0x04, 0x00, 0x03, 0xE8]);
    // 20 x 0x18 reports followed by 45 zero-clear 0x19 packets (slots 1..10)
    assert!(
        seq[6..6 + LAYER_TOTAL_PACKETS]
            .iter()
            .all(|p| p[1] == Opcode::LayerBindings.wire_byte())
    );
    let clears = &seq[6 + LAYER_TOTAL_PACKETS..];
    assert_eq!(clears.len(), 9 * MACRO_PACKETS_PER_SLOT);
    assert!(
        clears
            .iter()
            .all(|p| p[1] == Opcode::Macro.wire_byte() && p[6..64].iter().all(|&b| b == 0))
    );
    assert_eq!(observer.pending_stale_inputs_len(), 0);
    assert_eq!(observer.total_drained_reports(), LAYER_TOTAL_PACKETS);

    // Saving a Macro referenced by the active Profile transitions Synced -> OutOfSync
    click_and_apply(&mut app, "Macros");
    click_and_apply(&mut app, "Segurar");
    click_and_apply(&mut app, "Salvar");
    assert_eq!(app.sync_state(), SyncState::OutOfSync);

    // Re-Apply to return to Synced, then delete referenced Macro -> opens confirmation modal listing BOTH profiles
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    click_and_apply(&mut app, "Excluir");
    assert!(app.is_delete_macro_modal_open());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Excluir macro em uso?").is_ok());
        assert!(ui.find("Excluir e restaurar teclas").is_ok());
    }

    // Confirm deletion -> atomically updates macros.json + both profiles on disk, transitions Synced -> OutOfSync
    click_and_apply(&mut app, "Excluir e restaurar teclas");
    assert!(!app.is_delete_macro_modal_open());
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    assert!(app.macro_library().is_empty());
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Default
    );

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert!(reopened.macros().is_empty());
    for p in reopened.profiles() {
        assert!(!p.layers.references_macro(combo_id));
    }

    app.hardware().shutdown();
}
