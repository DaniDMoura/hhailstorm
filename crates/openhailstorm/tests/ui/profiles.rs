use std::fs;

use iced::event::Status as EventStatus;
use iced::keyboard::{self, Key, Modifiers, key::Named};
use iced::mouse;
use iced::window;
use iced::{Event, Point};
use iced_test::selector::id as widget_id;
use openhailstorm::app::{App, Message, STAGE_CANVAS_ID, Screen, Shortcut, shortcut_from_event};
use openhailstorm::color_picker::ColorPickerEvent;
use openhailstorm::key_bindings::KeyBindingsEvent;
use openhailstorm::profiles::{PROFILE_RENAME_INPUT_ID, ProfileEvent, profile_menu_button_id};
use openhailstorm_core::domain::{
    KeyBinding, Layer, LightingEffect, Locale, Profile, RgbColor, SyncState,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::protocol::Opcode;
use openhailstorm_core::storage::{ProfileStore, StorageWarning};
use openhailstorm_hid::transport::HardwareConnection;
use openhailstorm_hid::worker::HardwareEvent;
use tempfile::TempDir;
use uuid::Uuid;

use super::common::{
    click_and_apply, click_at, click_id_and_apply, click_stage_key, connect_mock_app, drag_across,
    pump_until, setup_connected_app_with_store, simulator_for, stage_key_point,
};

fn click_profile_menu(app: &mut App, index: usize) {
    click_id_and_apply(app, profile_menu_button_id(index));
}

#[test]
fn sidebar_crud_create_rename_duplicate_reorder_and_delete_guard() {
    let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x1111, |_| {});
    let padrao_id = app.draft().working().id;

    // Single remaining profile cannot be deleted via sidebar menu
    click_profile_menu(&mut app, 0);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Renomear").is_ok());
        assert!(ui.find("Duplicar").is_ok());
        assert!(ui.find("Excluir").is_ok());
    }
    // Clicking disabled Excluir leaves 1 profile untouched
    click_and_apply(&mut app, "Excluir");
    assert_eq!(app.profiles().len(), 1);
    assert_eq!(app.profiles()[0].id, padrao_id);

    // + Novo creates factory-baseline profile and switches to it
    click_and_apply(&mut app, "+ Novo");
    assert_eq!(app.profiles().len(), 2);
    let p2_id = app.draft().working().id;
    assert_ne!(p2_id, padrao_id);
    assert_eq!(app.draft().working().name, "Perfil 2");
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);

    // Customize Perfil 2, save, and duplicate it via ··· menu
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Salvar");
    assert!(!app.draft().is_dirty());

    click_profile_menu(&mut app, 1);
    click_and_apply(&mut app, "Duplicar");
    assert_eq!(app.profiles().len(), 3);
    let p3_id = app.draft().working().id;
    assert_ne!(p3_id, p2_id);
    assert_eq!(app.draft().working().name, "Perfil 2 (cópia)");
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);

    // Rename active duplicated profile inline
    click_profile_menu(&mut app, 2);
    click_and_apply(&mut app, "Renomear");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find(widget_id(PROFILE_RENAME_INPUT_ID)).is_ok());
    }
    let _ = app.update(Message::Profile(ProfileEvent::RenameInputChanged(
        "Trabalho".into(),
    )));
    let _ = app.update(Message::Profile(ProfileEvent::CommitRename));
    assert_eq!(app.draft().working().name, "Trabalho");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("65% ABNT2 · 69 teclas").is_ok());
        assert!(ui.find("Trabalho").is_ok());
    }

    // Reorder: move Trabalho up twice -> [Trabalho, Padrão, Perfil 2]
    click_profile_menu(&mut app, 2);
    click_and_apply(&mut app, "Mover acima");
    click_profile_menu(&mut app, 1);
    click_and_apply(&mut app, "Mover acima");
    assert_eq!(
        app.profiles().iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![p3_id, padrao_id, p2_id]
    );

    // Move Trabalho back down once -> [Padrão, Trabalho, Perfil 2]
    click_profile_menu(&mut app, 0);
    click_and_apply(&mut app, "Mover abaixo");
    assert_eq!(
        app.profiles().iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![padrao_id, p3_id, p2_id]
    );

    // Verify profile_order & active_profile_id persisted in state.json
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reopened.state().profile_order,
        vec![padrao_id, p3_id, p2_id]
    );
    assert_eq!(reopened.state().active_profile_id, p3_id);

    // Delete active profile Trabalho -> falls back to Padrão
    click_profile_menu(&mut app, 1);
    click_and_apply(&mut app, "Excluir");
    assert_eq!(app.profiles().len(), 2);
    assert_eq!(app.draft().working().id, padrao_id);
    assert!(
        !dir.path()
            .join("profiles")
            .join(format!("{p3_id}.json"))
            .exists()
    );

    // Delete Perfil 2 -> only Padrão remains and cannot be deleted
    click_profile_menu(&mut app, 1);
    click_and_apply(&mut app, "Excluir");
    assert_eq!(app.profiles().len(), 1);

    // Right-clicking the remaining profile row also opens its action menu
    {
        let mut ui = simulator_for(&app);
        let bounds = ui.find("Padrão").unwrap().visible_bounds().unwrap();
        click_at(
            &mut ui,
            mouse::Button::Right,
            Point::new(
                bounds.x + bounds.width * 0.5,
                bounds.y + bounds.height * 0.5,
            ),
        );
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    click_and_apply(&mut app, "Excluir");
    assert_eq!(app.profiles().len(), 1);

    app.hardware().shutdown();
}

#[test]
fn synced_marker_and_sync_state_restore_on_unmodified_switch_back() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();
    let padrao_id = store.active_profile().id;
    let mut gaming = store.create_profile("Gaming").unwrap();
    gaming.lighting.effect = LightingEffect::Aurora;
    store.save_profile(&gaming).unwrap();
    let gaming_id = gaming.id;

    let (mut app, observer, _clock, hp_ctrl) = connect_mock_app(store, 0x2222);

    // Apply Padrão -> Synced
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert_eq!(app.synced_profile_id(), Some(padrao_id));

    let packets_after_apply = observer.recorded_reports().len();

    // Switch to Gaming to inspect without applying -> OutOfSync, but Padrão retains Synced marker
    click_and_apply(&mut app, "Gaming");
    assert_eq!(app.draft().working().id, gaming_id);
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    assert_eq!(app.synced_profile_id(), Some(padrao_id));
    assert_eq!(
        observer.recorded_reports().len(),
        packets_after_apply,
        "switching profiles to inspect must not transmit hardware packets"
    );
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Não sincronizado").is_ok());
    }

    // Switch back to Padrão unmodified within the same connected session -> Synced restored!
    click_and_apply(&mut app, "Padrão");
    assert_eq!(app.draft().working().id, padrao_id);
    assert_eq!(app.sync_state(), SyncState::Synced);
    assert_eq!(app.synced_profile_id(), Some(padrao_id));
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Sincronizado").is_ok());
    }

    // Disconnect & reconnect clears session-scoped Synced marker
    observer.set_disconnected();
    hp_ctrl.emit_removed(Some("/dev/hidraw6".into()));
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Disconnected)
        )
    });
    assert_eq!(app.synced_profile_id(), None);

    observer.set_connected("/dev/hidraw6");
    hp_ctrl.emit_added(Some("/dev/hidraw6".into()));
    pump_until(&mut app, |ev| {
        matches!(
            ev,
            HardwareEvent::ConnectionChanged(HardwareConnection::Connected(_))
        )
    });
    assert_eq!(app.sync_state(), SyncState::Unknown);
    assert_eq!(app.synced_profile_id(), None);

    app.hardware().shutdown();
}

#[test]
fn dirty_profile_switch_modal_handles_esc_discard_with_preview_revert_and_save() {
    let (dir, mut app, observer, _clock) = setup_connected_app_with_store(0x3333, |store| {
        let mut gaming = store.create_profile("Gaming").unwrap();
        gaming.lighting.effect = LightingEffect::Aurora;
        store.save_profile(&gaming).unwrap();
    });
    let padrao_id = app.draft().working().id;
    let gaming_id = app.profiles()[1].id;

    // Apply Padrão so baseline hardware state is Synced (Wave)
    click_and_apply(&mut app, "Aplicar no Teclado");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::ApplySucceeded));
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Dirty Padrão with Neon -> Live Preview sent, dirty dot in stage pill
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert!(app.draft().is_dirty());
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Neon.wire_id()
    );
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("65% ABNT2 · 69 teclas").is_ok());
        assert!(ui.find("Padrão").is_ok());
        assert!(ui.find("●").is_ok());
    }

    // Attempt to switch to Gaming -> dirty-Draft modal opens
    click_and_apply(&mut app, "Gaming");
    assert!(app.is_profile_switch_modal_open());
    assert_eq!(app.draft().working().id, padrao_id);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Salvar e trocar").is_ok());
        assert!(ui.find("Descartar e trocar").is_ok());
        assert!(ui.find("Cancelar").is_ok());
    }

    // Esc cancels the modal cleanly without switching
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_profile_switch_modal_open());
    assert_eq!(app.draft().working().id, padrao_id);
    assert!(app.draft().is_dirty());

    // Open modal again and choose "Descartar e trocar" -> reverts Live Preview LEDs to Wave
    click_and_apply(&mut app, "Gaming");
    assert!(app.is_profile_switch_modal_open());
    click_and_apply(&mut app, "Descartar e trocar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

    assert!(!app.is_profile_switch_modal_open());
    assert_eq!(app.draft().working().id, gaming_id);
    assert!(!app.draft().is_dirty());
    let last_report = observer.recorded_reports().last().copied().unwrap();
    assert_eq!(last_report[1], Opcode::Lighting.wire_byte());
    assert_eq!(
        last_report[6],
        LightingEffect::Wave.wire_id(),
        "discarding on profile switch must revert temporary Live Preview LEDs"
    );

    // Switching back to Padrão restores Synced because LEDs were reverted to Wave
    click_and_apply(&mut app, "Padrão");
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Switch to unapplied Gaming (Aurora), make a dirty Neon edit (Live Preview -> Neon),
    // then switch back to Padrão via "Descartar e trocar": hardware LEDs must revert to
    // Padrão's previously applied Wave (not Gaming's unapplied Aurora) so Padrão stays Synced!
    click_and_apply(&mut app, "Gaming");
    assert_eq!(app.sync_state(), SyncState::OutOfSync);
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Padrão");
    assert!(app.is_profile_switch_modal_open());
    // Clicking "Cancelar" keeps us on Gaming with dirty Neon Draft
    click_and_apply(&mut app, "Cancelar");
    assert!(!app.is_profile_switch_modal_open());
    assert_eq!(app.draft().working().id, gaming_id);
    assert!(app.draft().is_dirty());
    // Now discard and switch back to Padrão
    click_and_apply(&mut app, "Padrão");
    click_and_apply(&mut app, "Descartar e trocar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.draft().working().id, padrao_id);
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Wave.wire_id()
    );
    assert_eq!(app.sync_state(), SyncState::Synced);

    // Dirty Padrão with Radar, switch to Gaming, and choose "Salvar e trocar"
    click_and_apply(&mut app, "Radar");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    click_and_apply(&mut app, "Gaming");
    assert!(app.is_profile_switch_modal_open());
    click_and_apply(&mut app, "Salvar e trocar");

    assert!(!app.is_profile_switch_modal_open());
    assert_eq!(app.draft().working().id, gaming_id);
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.state().active_profile_id, gaming_id);
    assert_eq!(
        reopened.profile(padrao_id).unwrap().lighting.effect,
        LightingEffect::Radar
    );

    app.hardware().shutdown();
}

#[test]
fn dirty_window_close_modal_handles_clean_close_esc_discard_and_save() {
    let win_id = window::Id::unique();

    // 1. Clean Draft closes immediately without modal
    {
        let (_dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x4441, |_| {});
        assert!(!app.draft().is_dirty());
        let units = app.update(Message::WindowCloseRequested(win_id)).units();
        assert_eq!(
            units, 1,
            "clean close must emit window::close Task immediately"
        );
        assert!(!app.is_close_modal_open());
        assert!(app.is_closing());
        app.hardware().shutdown();
    }

    // 2. Dirty Draft -> modal opens, Esc cancels, "Descartar e sair" reverts Live Preview & closes
    {
        let (dir, mut app, observer, _clock) = setup_connected_app_with_store(0x4442, |_| {});
        click_and_apply(&mut app, "Neon");
        pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

        let open_units = app.update(Message::WindowCloseRequested(win_id)).units();
        assert_eq!(
            open_units, 0,
            "opening close modal must not emit window::close Task"
        );
        assert!(app.is_close_modal_open());
        assert!(!app.is_closing());
        {
            let mut ui = simulator_for(&app);
            assert!(ui.find("Salvar e sair").is_ok());
            assert!(ui.find("Descartar e sair").is_ok());
            assert!(ui.find("Cancelar").is_ok());
        }

        let _ = app.update(Message::Shortcut(Shortcut::Escape));
        assert!(!app.is_close_modal_open());
        assert!(!app.is_closing());
        assert!(app.draft().is_dirty());

        let _ = app.update(Message::WindowCloseRequested(win_id));
        let click_units = click_and_apply(&mut app, "Descartar e sair");
        assert_eq!(
            click_units, 0,
            "must not return window::close Task before LivePreviewSent"
        );
        assert!(app.is_closing());
        assert!(
            app.has_pending_close(),
            "close must wait for LivePreviewSent before terminating process"
        );
        let revert_units = pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
        assert_eq!(
            revert_units, 1,
            "must emit window::close Task once LivePreviewSent arrives"
        );
        assert!(
            !app.has_pending_close(),
            "pending close must complete once LivePreviewSent arrives"
        );
        assert_eq!(
            observer.recorded_reports().last().unwrap()[6],
            LightingEffect::Wave.wire_id()
        );
        let reopened = ProfileStore::open(dir.path()).unwrap();
        assert_eq!(
            reopened.active_profile().lighting.effect,
            LightingEffect::Wave
        );
        app.hardware().shutdown();
    }

    // 3. Dirty Draft -> "Salvar e sair" persists to disk and closes
    {
        let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x4443, |_| {});
        click_and_apply(&mut app, "Aurora");
        pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));

        let _ = app.update(Message::WindowCloseRequested(win_id));
        assert!(app.is_close_modal_open());
        let save_close_units = click_and_apply(&mut app, "Salvar e sair");
        assert_eq!(
            save_close_units, 1,
            "Salvar e sair must emit window::close Task immediately after saving"
        );
        assert!(app.is_closing());
        assert!(!app.draft().is_dirty());

        let reopened = ProfileStore::open(dir.path()).unwrap();
        assert_eq!(
            reopened.active_profile().lighting.effect,
            LightingEffect::Aurora
        );
        app.hardware().shutdown();
    }
}

#[test]
fn draft_undo_redo_50_steps_across_lighting_per_key_strokes_key_bindings_and_resets() {
    let (_dir, mut app, observer, _clock) = setup_connected_app_with_store(0x5555, |store| {
        store.create_profile("Gaming").unwrap();
    });

    assert!(!app.can_undo());
    assert!(!app.can_redo());

    // Step 1: Lighting edit (Wave -> Neon)
    click_and_apply(&mut app, "Neon");
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert!(app.can_undo());

    // Step 2: Per-Key RGB drag stroke across W -> A -> S via REAL Simulator drag_across
    click_and_apply(&mut app, "RGB per-key");
    assert_eq!(app.screen(), Screen::PerKeyRgb);
    {
        let mut ui = simulator_for(&app);
        let stage_bounds = ui
            .find(widget_id(STAGE_CANVAS_ID))
            .unwrap()
            .visible_bounds()
            .unwrap();
        let pts = [
            stage_key_point(stage_bounds, PhysicalKey::W),
            stage_key_point(stage_bounds, PhysicalKey::A),
            stage_key_point(stage_bounds, PhysicalKey::S),
        ];
        drag_across(&mut ui, mouse::Button::Left, &pts);
        let msgs: Vec<Message> = ui.into_messages().collect();
        for msg in msgs {
            let _ = app.update(msg);
        }
    }
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 3);

    // Step 3: Key Binding edit (CapsLock -> Fn on Base Layer)
    click_and_apply(&mut app, "Remapeamento");
    click_stage_key(&mut app, PhysicalKey::CapsLock);
    let _ = app.update(Message::KeyBindings(KeyBindingsEvent::AssignFn));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Fn
    );

    // Undo #1 reverts Key Binding only
    let _ = app.update(Message::Shortcut(Shortcut::Undo));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Default
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 3);

    // Undo #2 reverts the ENTIRE 3-key drag stroke in ONE step and restores Neon + Live Preview
    let _ = app.update(Message::Shortcut(Shortcut::Undo));
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 0);
    assert_eq!(
        observer.recorded_reports().last().unwrap()[6],
        LightingEffect::Neon.wire_id()
    );

    // Undo #3 reverts Neon -> Wave
    let _ = app.update(Message::Shortcut(Shortcut::Undo));
    pump_until(&mut app, |ev| matches!(ev, HardwareEvent::LivePreviewSent));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Wave);
    assert!(!app.can_undo());
    assert!(app.can_redo());

    // Redo steps back forward through Neon -> 3-key Per-Key stroke -> CapsLock Fn
    let _ = app.update(Message::Shortcut(Shortcut::Redo));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);
    let _ = app.update(Message::Shortcut(Shortcut::Redo));
    assert_eq!(
        app.draft().working().lighting.effect,
        LightingEffect::Custom
    );
    assert_eq!(app.draft().working().lighting.per_key.lit_count(), 3);
    let _ = app.update(Message::Shortcut(Shortcut::Redo));
    assert_eq!(
        app.draft()
            .working()
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Fn
    );
    assert!(!app.can_redo());

    // Discard resets Undo/Redo cleanly
    click_and_apply(&mut app, "Descartar");
    assert!(!app.can_undo());
    assert!(!app.can_redo());

    // 50-step Undo cap: perform 55 distinct edits -> exactly 50 undo steps retained
    click_and_apply(&mut app, "Iluminação");
    for step in 0..55usize {
        let effect = if step % 2 == 0 {
            LightingEffect::Neon
        } else {
            LightingEffect::Radar
        };
        let _ = app.update(Message::SelectEffect(effect));
    }
    let mut undo_steps = 0;
    while app.can_undo() {
        let _ = app.update(Message::Shortcut(Shortcut::Undo));
        undo_steps += 1;
    }
    assert_eq!(undo_steps, 50);

    // Save + Profile switch resets Undo/Redo cleanly
    click_and_apply(&mut app, "Salvar");
    click_and_apply(&mut app, "Gaming");
    assert!(!app.can_undo());
    assert!(!app.can_redo());

    // Color picker SV/Hue drag coalesces into ONE Undo snapshot instead of flooding the 50-step stack
    click_and_apply(&mut app, "Estático");
    click_id_and_apply(&mut app, "swatch-1"); // saturated Ice Cyan so Hue changes RGB
    click_and_apply(&mut app, "Salvar");
    let initial_color = app.draft().working().lighting.color;
    for step in 1..=20u8 {
        let _ = app.update(Message::ColorPicker(ColorPickerEvent::SetHue(
            f32::from(step) * 15.0,
        )));
    }
    let _ = app.update(Message::ColorPicker(ColorPickerEvent::DragEnded));
    assert_ne!(app.draft().working().lighting.color, initial_color);
    let _ = app.update(Message::Shortcut(Shortcut::Undo));
    assert_eq!(
        app.draft().working().lighting.color,
        initial_color,
        "continuous Hue drag must undo in a single step"
    );

    // Verify real keyboard shortcut mapping for Ctrl+Z, Ctrl+Shift+Z, Ctrl+Y, and Esc
    let key_press = |key: Key, modifiers: Modifiers| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    };
    assert_eq!(
        shortcut_from_event(
            key_press(Key::Character("z".into()), Modifiers::CTRL),
            EventStatus::Ignored
        ),
        Some(Shortcut::Undo)
    );
    assert_eq!(
        shortcut_from_event(
            key_press(
                Key::Character("Z".into()),
                Modifiers::CTRL | Modifiers::SHIFT
            ),
            EventStatus::Ignored
        ),
        Some(Shortcut::Redo)
    );
    assert_eq!(
        shortcut_from_event(
            key_press(Key::Character("y".into()), Modifiers::CTRL),
            EventStatus::Ignored
        ),
        Some(Shortcut::Redo)
    );
    assert_eq!(
        shortcut_from_event(
            key_press(Key::Named(Named::Escape), Modifiers::empty()),
            EventStatus::Ignored
        ),
        Some(Shortcut::Escape)
    );
    assert_eq!(
        shortcut_from_event(
            key_press(Key::Character("z".into()), Modifiers::CTRL),
            EventStatus::Captured
        ),
        None
    );

    app.hardware().shutdown();
}

#[test]
fn storage_warnings_surface_in_non_blocking_stage_banner_and_dismiss() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::PtBr)).unwrap();

    // Inject a dangling macro_id reference in Padrão
    let mut padrao = store.active_profile().clone();
    padrao
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro {
                macro_id: Uuid::new_v4(),
            },
        )
        .unwrap();
    padrao
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0xFF, 0xFF, 0xFF));
    store.save_profile(&padrao).unwrap();
    drop(store);

    // Inject a corrupt profile file and a newer unsupported v99 profile file
    let corrupt_id = Uuid::new_v4();
    fs::write(
        dir.path()
            .join("profiles")
            .join(format!("{corrupt_id}.json")),
        "{ not valid json",
    )
    .unwrap();
    let future_id = Uuid::new_v4();
    let future_profile = Profile::factory_default("Future");
    fs::write(
        dir.path()
            .join("profiles")
            .join(format!("{future_id}.json")),
        format!(
            r#"{{"schema_version": 99, "id": "{}", "name": "Future"}}"#,
            future_profile.id
        ),
    )
    .unwrap();

    let recovered = ProfileStore::open(dir.path()).unwrap();
    assert!(recovered.warnings().len() >= 3);

    let (mut app, _observer, _clock, _hp_ctrl) = connect_mock_app(recovered, 0x6666);

    assert!(
        app.storage_warnings()
            .iter()
            .any(|w| matches!(w, StorageWarning::QuarantinedCorruptFile { .. }))
    );
    assert!(app.storage_warnings().iter().any(|w| matches!(
        w,
        StorageWarning::UnsupportedSchemaVersion { found: 99, .. }
    )));
    assert!(app.storage_warnings().iter().any(|w| matches!(
        w,
        StorageWarning::RepairedDanglingMacroRefs {
            reverted_count: 1,
            ..
        }
    )));

    // Shared stage banner renders warnings while keeping editing non-blocking
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Aviso de armazenamento").is_ok());
        assert!(ui.find("Fechar").is_ok());
    }
    click_and_apply(&mut app, "Neon");
    assert!(app.draft().is_dirty());

    // Dismissing clears the warning banner
    click_and_apply(&mut app, "Fechar");
    assert!(app.storage_warnings().is_empty());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Aviso de armazenamento").is_err());
    }

    app.hardware().shutdown();
}
