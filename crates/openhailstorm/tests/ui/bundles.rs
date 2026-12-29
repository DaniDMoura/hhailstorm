use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use openhailstorm::app::{App, BundleFeedback, Message, Shortcut};
use openhailstorm::profiles::profile_menu_button_id;
use openhailstorm_core::bundle::parse_and_validate_bundle;
use openhailstorm_core::domain::{
    ColorMode, KeyBinding, Layer, LightingEffect, Locale, Macro, MacroEvent, PlaybackMode, RgbColor,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::storage::ProfileStore;
use tempfile::TempDir;
use uuid::Uuid;

use super::common::{
    click_and_apply, click_id_and_apply, connect_mock_app, setup_connected_app_with_store,
    simulator_for,
};

fn click_profile_menu(app: &mut App, index: usize) {
    click_id_and_apply(app, profile_menu_button_id(index));
}

#[test]
fn clean_profile_export_schedules_dialog_and_writes_bundle_on_path_selected() {
    let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x1234, |store| {
        let mac = Macro {
            id: Uuid::new_v4(),
            name: "Ping".to_string(),
            playback_mode: PlaybackMode::PlayOnce,
            events: vec![
                MacroEvent::key(0x04, true, 15),
                MacroEvent::key(0x04, false, 0),
            ],
        };
        store.save_macro(mac.clone()).unwrap();
        let mut p = store.active_profile().clone();
        p.lighting.effect = LightingEffect::Aurora;
        p.layers
            .set_binding(
                Layer::Base,
                PhysicalKey::PgUp,
                KeyBinding::Macro { macro_id: mac.id },
            )
            .unwrap();
        store.save_profile(&p).unwrap();
    });
    let profile_id = app.draft().working().id;

    // Open menu on active profile and click Exportar -> schedules async rfd Task (units > 0)
    click_profile_menu(&mut app, 0);
    let units = click_and_apply(&mut app, "Exportar");
    assert!(units > 0, "Exportar must schedule an async rfd Task");
    assert!(!app.is_dirty_export_modal_open());

    // Simulate user cancelling dialog first -> no file written, no error
    let _ = app.update(Message::ExportDialogFinished {
        profile_id,
        path: None,
    });
    assert!(app.bundle_feedback().is_none());

    // Re-open export and deliver a TempDir output path
    click_profile_menu(&mut app, 0);
    let units = click_and_apply(&mut app, "Exportar");
    assert!(units > 0);
    let export_path = dir.path().join("padrao.openhailstorm.json");
    let _ = app.update(Message::ExportDialogFinished {
        profile_id,
        path: Some(export_path.clone()),
    });

    assert!(export_path.exists());
    let bundle = parse_and_validate_bundle(&fs::read_to_string(&export_path).unwrap()).unwrap();
    assert_eq!(bundle.schema_version, 1);
    assert_eq!(bundle.kind, "profile");
    assert_eq!(bundle.hardware_id, "4a4c:e987");
    assert_eq!(bundle.macros.len(), 1);
    assert!(matches!(
        app.bundle_feedback(),
        Some(BundleFeedback::Exported { .. })
    ));

    // Dismiss feedback banner
    click_and_apply(&mut app, "Fechar");
    assert!(app.bundle_feedback().is_none());

    app.hardware().shutdown();
}

#[test]
fn dirty_active_profile_export_requires_save_modal_while_clean_inactive_exports_directly() {
    let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x2345, |store| {
        let mut p2 = store.create_profile("Secundário").unwrap();
        p2.lighting.effect = LightingEffect::Radar;
        store.save_profile(&p2).unwrap();
    });
    let active_id = app.draft().working().id;
    let inactive_id = app.profiles()[1].id;

    // Dirty the active Draft
    click_and_apply(&mut app, "Neon");
    assert!(app.draft().is_dirty());

    // Exporting dirty active Profile opens blocking modal (no rfd dialog yet)
    click_profile_menu(&mut app, 0);
    let units = click_and_apply(&mut app, "Exportar");
    assert_eq!(units, 0, "dirty export must gate behind modal before rfd");
    assert!(app.is_dirty_export_modal_open());
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Salvar e exportar").is_ok());
        assert!(ui.find("Cancelar").is_ok());
    }

    // Modal blocks underlying edits
    let _ = app.update(Message::SelectEffect(LightingEffect::Fireworks));
    assert_eq!(app.draft().working().lighting.effect, LightingEffect::Neon);

    // Escape dismisses modal without saving
    let _ = app.update(Message::Shortcut(Shortcut::Escape));
    assert!(!app.is_dirty_export_modal_open());
    assert!(app.draft().is_dirty());

    // Exporting clean inactive Profile skips modal and schedules rfd dialog directly
    click_profile_menu(&mut app, 1);
    let units = click_and_apply(&mut app, "Exportar");
    assert!(units > 0);
    assert!(!app.is_dirty_export_modal_open());
    let inactive_path = dir.path().join("secundario.openhailstorm.json");
    let _ = app.update(Message::ExportDialogFinished {
        profile_id: inactive_id,
        path: Some(inactive_path.clone()),
    });
    assert!(inactive_path.exists());
    assert!(app.draft().is_dirty(), "active draft must remain dirty");

    // Now export dirty active Profile and click "Salvar e exportar"
    click_profile_menu(&mut app, 0);
    let _ = click_and_apply(&mut app, "Exportar");
    assert!(app.is_dirty_export_modal_open());
    let units = click_and_apply(&mut app, "Salvar e exportar");
    assert!(
        units > 0,
        "Salvar e exportar must persist Draft and schedule rfd dialog"
    );
    assert!(!app.is_dirty_export_modal_open());
    assert!(!app.draft().is_dirty());

    let active_path = dir.path().join("padrao.openhailstorm.json");
    let _ = app.update(Message::ExportDialogFinished {
        profile_id: active_id,
        path: Some(active_path.clone()),
    });
    let exported = parse_and_validate_bundle(&fs::read_to_string(&active_path).unwrap()).unwrap();
    assert_eq!(exported.profile.lighting.effect, LightingEffect::Neon);

    // Also confirm saved on disk
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(
        reopened.profile(active_id).unwrap().lighting.effect,
        LightingEffect::Neon
    );

    app.hardware().shutdown();
}

#[test]
fn en_us_sidebar_renders_import_and_export_labels() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    store.set_locale(Some(Locale::EnUs)).unwrap();
    let (mut app, _observer, _clock, _hp_ctrl) = connect_mock_app(store, 0x3456);

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Profiles").is_ok());
        assert!(ui.find("+ New").is_ok());
        assert!(ui.find("Import").is_ok());
    }
    click_profile_menu(&mut app, 0);
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Export").is_ok());
    }

    app.hardware().shutdown();
}

fn snapshot_store_dir(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for rel in ["state.json", "macros.json"] {
        let p = root.join(rel);
        if p.exists() {
            out.insert(rel.to_string(), fs::read(&p).unwrap());
        }
    }
    let profiles_dir = root.join("profiles");
    if profiles_dir.exists() {
        for entry in fs::read_dir(profiles_dir).unwrap() {
            let entry = entry.unwrap();
            let name = format!("profiles/{}", entry.file_name().to_string_lossy());
            out.insert(name, fs::read(entry.path()).unwrap());
        }
    }
    out
}

#[test]
fn import_cancel_clears_pending_dialog_without_feedback_or_disk_writes() {
    let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x4567, |_| {});
    let before = snapshot_store_dir(dir.path());

    let units = click_and_apply(&mut app, "Importar");
    assert!(units > 0, "Importar must schedule an async rfd Task");

    let _ = app.update(Message::ImportDialogFinished(None));
    assert!(app.bundle_feedback().is_none());
    assert_eq!(snapshot_store_dir(dir.path()), before);

    // Subsequent Importar works cleanly because pending_file_dialog was reset
    let units_again = click_and_apply(&mut app, "Importar");
    assert!(units_again > 0);
    let _ = app.update(Message::ImportDialogFinished(None));

    app.hardware().shutdown();
}

#[test]
fn import_invalid_bundle_renders_every_validation_error_and_leaves_storage_untouched() {
    let (dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x5678, |_| {});
    let before_disk = snapshot_store_dir(dir.path());
    let before_profiles = app.profiles().to_vec();
    let before_macros = app.macro_library().clone();

    let missing_macro_id = Uuid::new_v4();
    let bad_path = dir.path().join("broken.json");
    let bad_payload = format!(
        r##"{{
  "schema_version": 1,
  "kind": "profile",
  "hardware_id": "9999:0000",
  "app_version": "0.1.0",
  "exported_at": "2026-12-21T00:00:00Z",
  "unexpected_field": true,
  "profile": {{
    "id": "{}",
    "name": "Broken",
    "lighting": {{
      "effect": "wave",
      "brightness": 3,
      "speed": 2,
      "color_mode": "fixed",
      "color": "#38BDF8"
    }},
    "layers": {{
      "base": {{
        "pg_up": {{ "kind": "macro", "macro_id": "{missing_macro_id}" }}
      }},
      "fn": {{}}
    }}
  }},
  "macros": [
    {{
      "id": "{}",
      "name": "TooSlow",
      "playback_mode": {{ "kind": "play_once" }},
      "events": [
        {{ "input": {{ "kind": "key", "usage": 4 }}, "pressed": true, "delay_ms": 12000 }}
      ]
    }}
  ]
}}"##,
        Uuid::new_v4(),
        Uuid::new_v4(),
    );
    fs::write(&bad_path, bad_payload).unwrap();

    let units = click_and_apply(&mut app, "Importar");
    assert!(units > 0);
    let _ = app.update(Message::ImportDialogFinished(Some(bad_path)));

    assert_eq!(snapshot_store_dir(dir.path()), before_disk);
    assert_eq!(app.profiles(), before_profiles.as_slice());
    assert_eq!(app.macro_library(), &before_macros);

    let issues = match app.bundle_feedback() {
        Some(BundleFeedback::ImportValidationFailed { issues, .. }) => issues.clone(),
        other => panic!("expected ImportValidationFailed feedback, got {other:?}"),
    };
    assert_eq!(issues.len(), 4, "expected all 4 issues, got {issues:?}");

    {
        let mut ui = simulator_for(&app);
        for issue in &issues {
            let line = format!("• {issue}");
            assert!(
                ui.find(line.as_str()).is_ok(),
                "expected validation issue line in UI: {line}"
            );
        }
    }

    click_and_apply(&mut app, "Fechar");
    assert!(app.bundle_feedback().is_none());

    app.hardware().shutdown();
}

#[test]
fn import_valid_bundle_suffixes_collisions_reuses_identical_macro_and_clones_modified_macro() {
    let src_dir = TempDir::new().unwrap();
    let mut src_store = ProfileStore::open(src_dir.path()).unwrap();

    let same_macro = Macro {
        id: Uuid::new_v4(),
        name: "SameMac".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x04, true, 20),
            MacroEvent::key(0x04, false, 0),
        ],
    };
    let modified_macro = Macro {
        id: Uuid::new_v4(),
        name: "ModMac".to_string(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![
            MacroEvent::key(0x05, true, 30),
            MacroEvent::key(0x05, false, 0),
        ],
    };
    src_store.save_macro(same_macro.clone()).unwrap();
    src_store.save_macro(modified_macro.clone()).unwrap();

    let mut src_profile = src_store.create_profile("Uso Diário").unwrap();
    src_profile.lighting.effect = LightingEffect::Aurora;
    src_profile.lighting.color_mode = ColorMode::Fixed;
    src_profile.lighting.color = RgbColor::new(0xA8, 0x55, 0xF7);
    src_profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro {
                macro_id: same_macro.id,
            },
        )
        .unwrap();
    src_profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgDn,
            KeyBinding::Macro {
                macro_id: modified_macro.id,
            },
        )
        .unwrap();
    src_profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro {
                macro_id: modified_macro.id,
            },
        )
        .unwrap();
    src_store.save_profile(&src_profile).unwrap();

    let bundle_path = src_dir.path().join("uso-diario.openhailstorm.json");
    src_store
        .export_profile_bundle(src_profile.id, &bundle_path, "0.1.0")
        .unwrap();

    // Local store already has "Uso Diário", identical same_macro, and modified same-ID modified_macro.
    let local_modified = Macro {
        id: modified_macro.id,
        name: "ModMac".to_string(),
        playback_mode: PlaybackMode::WhileHeld,
        events: vec![
            MacroEvent::key(0x06, true, 80),
            MacroEvent::key(0x06, false, 0),
        ],
    };
    let (_dst_dir, mut app, _observer, _clock) = setup_connected_app_with_store(0x6789, |store| {
        let _ = store.create_profile("Uso Diário").unwrap();
        store.save_macro(same_macro.clone()).unwrap();
        store.save_macro(local_modified.clone()).unwrap();
    });

    let units = click_and_apply(&mut app, "Importar");
    assert!(units > 0);
    let _ = app.update(Message::ImportDialogFinished(Some(bundle_path)));

    assert!(matches!(
        app.bundle_feedback(),
        Some(BundleFeedback::Imported {
            profile_name,
            reused_macros: 1,
            created_macros: 1,
        }) if profile_name == "Uso Diário (importado)"
    ));

    // Switch to the imported Profile via the sidebar and verify rendered state
    click_and_apply(&mut app, "Uso Diário (importado)");
    let imported = app.draft().working().clone();
    assert_ne!(imported.id, src_profile.id);
    assert_eq!(imported.name, "Uso Diário (importado)");
    assert_eq!(imported.lighting.effect, LightingEffect::Aurora);
    assert_eq!(imported.lighting.color, RgbColor::new(0xA8, 0x55, 0xF7));
    assert_eq!(
        imported.layers.binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Macro {
            macro_id: same_macro.id
        }
    );
    let cloned_id = match imported.layers.binding(Layer::Base, PhysicalKey::PgDn) {
        KeyBinding::Macro { macro_id } => macro_id,
        other => panic!("expected macro binding on PgDn, got {other:?}"),
    };
    assert_ne!(cloned_id, modified_macro.id);
    assert_eq!(
        imported.layers.binding(Layer::Fn, PhysicalKey::W),
        KeyBinding::Macro {
            macro_id: cloned_id
        }
    );
    assert_eq!(
        app.macro_library().get(modified_macro.id).unwrap(),
        &local_modified
    );
    assert_eq!(
        app.macro_library().get(cloned_id).unwrap().name,
        "ModMac (importado)"
    );

    // Check Screen 1 telemetry shows Aurora and #A855F7
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("65% ABNT2 · 69 teclas").is_ok());
        assert!(ui.find("Uso Diário (importado)").is_ok());
        assert!(ui.find("#A855F7").is_ok());
    }

    // Check Screen 3 reflects the imported Key Bindings (3 custom bindings · 3/10 macros)
    click_and_apply(&mut app, "Remapeamento");
    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("3 teclas · 3/10 macros").is_ok());
    }

    app.hardware().shutdown();
}

#[test]
fn en_us_import_uses_imported_suffix_and_english_feedback_banner() {
    let src_dir = TempDir::new().unwrap();
    let mut src_store = ProfileStore::open(src_dir.path()).unwrap();
    let src_profile = src_store.create_profile("Work").unwrap();
    let bundle_path = src_dir.path().join("work.openhailstorm.json");
    src_store
        .export_profile_bundle(src_profile.id, &bundle_path, "0.1.0")
        .unwrap();

    let dst_dir = TempDir::new().unwrap();
    let mut dst_store = ProfileStore::open(dst_dir.path()).unwrap();
    dst_store.set_locale(Some(Locale::EnUs)).unwrap();
    let _ = dst_store.create_profile("Work").unwrap();
    let (mut app, _observer, _clock, _hp_ctrl) = connect_mock_app(dst_store, 0x789A);

    let units = click_and_apply(&mut app, "Import");
    assert!(units > 0);
    let _ = app.update(Message::ImportDialogFinished(Some(bundle_path)));

    {
        let mut ui = simulator_for(&app);
        assert!(ui.find("Work (imported)").is_ok());
        assert!(
            ui.find("Imported profile 'Work (imported)' (0 macro(s) reused, 0 created).")
                .is_ok()
        );
    }

    app.hardware().shutdown();
}
