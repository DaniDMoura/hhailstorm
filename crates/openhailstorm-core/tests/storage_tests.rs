use std::fs;

use openhailstorm_core::domain::{
    ColorMode, KeyBinding, Layer, LightingEffect, Locale, Macro, MacroEvent, PerKeyMap,
    PlaybackMode, Profile, RgbColor,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::storage::{ProfileStore, SCHEMA_VERSION, StorageError, StorageWarning};
use tempfile::TempDir;
use uuid::Uuid;

#[test]
fn open_on_empty_dir_seeds_padrao_profile_and_atomic_json_files() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();

    let active = store.active_profile();
    assert_eq!(active.name, "Padrão");
    assert_eq!(active.lighting.effect, LightingEffect::Wave);
    assert_eq!(active.lighting.brightness, 3);
    assert_eq!(active.lighting.speed, 2);
    assert_eq!(active.lighting.color_mode, ColorMode::Rainbow);
    assert!(active.layers.base.is_empty());
    assert!(active.layers.fn_layer.is_empty());
    assert!(store.macros().is_empty());
    assert_eq!(store.state().schema_version, SCHEMA_VERSION);
    assert_eq!(store.state().active_profile_id, active.id);
    assert_eq!(store.state().profile_order, vec![active.id]);
    assert!(store.state().live_preview_enabled);

    // Verify files exist on disk with schema_version: 1 and no leftover .tmp files
    let state_json = fs::read_to_string(dir.path().join("state.json")).unwrap();
    let macros_json = fs::read_to_string(dir.path().join("macros.json")).unwrap();
    let profile_path = dir
        .path()
        .join("profiles")
        .join(format!("{}.json", active.id));
    let profile_json = fs::read_to_string(&profile_path).unwrap();

    assert!(state_json.contains("\"schema_version\": 1"));
    assert!(macros_json.contains("\"schema_version\": 1"));
    assert!(profile_json.contains("\"schema_version\": 1"));
    assert!(profile_json.contains("\"Padrão\""));

    // No temp files left behind
    for entry in fs::read_dir(dir.path()).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.contains(".tmp"), "leftover temp file: {name}");
    }
    for entry in fs::read_dir(dir.path().join("profiles")).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(!name.contains(".tmp"), "leftover profile temp file: {name}");
    }
}

#[test]
fn save_profile_and_state_persist_across_reopen() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let mut edited = store.active_profile().clone();
    edited.lighting.effect = LightingEffect::Neon;
    edited.lighting.color_mode = ColorMode::Fixed;
    edited.lighting.color = RgbColor::new(0xF4, 0x3F, 0x5E);
    edited.lighting.brightness = 4;
    edited.lighting.speed = 1;

    store.save_profile(&edited).unwrap();
    store.set_locale(Some(Locale::EnUs)).unwrap();
    store
        .record_applied(edited.id, "2026-12-21T01:00:00Z".into())
        .unwrap();

    // Reopen fresh from disk
    let reopened = ProfileStore::open(dir.path()).unwrap();
    let loaded = reopened.active_profile();
    assert_eq!(loaded, &edited);
    assert_eq!(reopened.state().locale, Some(Locale::EnUs));
    assert_eq!(
        reopened
            .state()
            .last_applied
            .as_ref()
            .map(|l| (l.profile_id, l.applied_at.as_str())),
        Some((edited.id, "2026-12-21T01:00:00Z"))
    );
}

#[test]
fn unknown_fields_in_state_json_are_rejected_and_quarantined_without_losing_profiles() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let id = store.active_profile().id;
    drop(store);

    let bad_state = format!(
        r#"{{
                "schema_version": 1,
                "active_profile_id": "{id}",
                "profile_order": ["{id}"],
                "live_preview_enabled": true,
                "unexpected_field": 123
            }}"#
    );
    fs::write(dir.path().join("state.json"), &bad_state).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.active_profile().id, id);
    assert!(
        reopened.warnings().iter().any(|w| matches!(
            w,
            StorageWarning::QuarantinedCorruptFile { path, quarantine_path, reason }
                if path.ends_with("state.json")
                    && quarantine_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with("state.json.corrupt."))
                    && quarantine_path.exists()
                    && (reason.contains("unexpected_field") || reason.contains("unknown field"))
        )),
        "expected QuarantinedCorruptFile warning for state.json, got {:?}",
        reopened.warnings()
    );
}

#[test]
fn newer_schema_version_with_new_fields_reports_unsupported_schema_version() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let id = store.active_profile().id;
    drop(store);

    let future_state = format!(
        r#"{{
                "schema_version": 2,
                "active_profile_id": "{id}",
                "profile_order": ["{id}"],
                "future_v2_field": true
            }}"#
    );
    fs::write(dir.path().join("state.json"), &future_state).unwrap();

    let err = ProfileStore::open(dir.path()).unwrap_err();
    assert!(
        matches!(err, StorageError::UnsupportedSchemaVersion { found: 2, .. }),
        "expected UnsupportedSchemaVersion(2), got {err:?}"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("state.json")).unwrap(),
        future_state,
        "newer unsupported state.json must never be overwritten or deleted"
    );
}

#[test]
fn per_key_map_persists_sparsely_omitting_black_keys_across_reopen() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let mut edited = store.active_profile().clone();
    edited.lighting.effect = LightingEffect::Custom;
    edited
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0x38, 0xBD, 0xF8));
    edited
        .lighting
        .per_key
        .set(PhysicalKey::A, RgbColor::new(0x63, 0x66, 0xF1));
    edited
        .lighting
        .per_key
        .set(PhysicalKey::Enter, RgbColor::new(0xF4, 0x3F, 0x5E));
    // Erasing W to #000000 removes it from the sparse map
    edited.lighting.per_key.set(PhysicalKey::W, RgbColor::BLACK);

    store.save_profile(&edited).unwrap();

    let profile_path = dir
        .path()
        .join("profiles")
        .join(format!("{}.json", edited.id));
    let json = fs::read_to_string(&profile_path).unwrap();
    assert!(json.contains("\"a\": \"#6366F1\""));
    assert!(json.contains("\"enter\": \"#F43F5E\""));
    assert!(!json.contains("\"w\""));
    assert!(!json.contains("#000000"));

    let reopened = ProfileStore::open(dir.path()).unwrap();
    let loaded = reopened.active_profile();
    assert_eq!(loaded.lighting.per_key.lit_count(), 2);
    assert_eq!(
        loaded.lighting.per_key.get(PhysicalKey::A),
        Some(RgbColor::new(0x63, 0x66, 0xF1))
    );
    assert_eq!(
        loaded.lighting.per_key.get(PhysicalKey::Enter),
        Some(RgbColor::new(0xF4, 0x3F, 0x5E))
    );
    assert_eq!(loaded.lighting.per_key.get(PhysicalKey::W), None);
    assert_eq!(
        loaded.lighting.per_key.color_or_black(PhysicalKey::W),
        RgbColor::BLACK
    );

    // Deserializing explicit #000000 entries normalizes them away so the map stays sparse
    let parsed: PerKeyMap =
        serde_json::from_str(r##"{"esc": "#000000", "enter": "#FFFFFF"}"##).unwrap();
    assert_eq!(parsed.lit_count(), 1);
    assert_eq!(parsed.get(PhysicalKey::Esc), None);
    assert_eq!(
        parsed.get(PhysicalKey::Enter),
        Some(RgbColor::new(0xFF, 0xFF, 0xFF))
    );
}

#[test]
fn older_schema_version_files_are_backed_up_to_v_bak_and_migrated_atomically() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let profile_id = store.active_profile().id;
    drop(store);

    let state_path = dir.path().join("state.json");
    let macros_path = dir.path().join("macros.json");
    let profile_path = dir
        .path()
        .join("profiles")
        .join(format!("{profile_id}.json"));

    let old_state = fs::read_to_string(&state_path)
        .unwrap()
        .replace("\"schema_version\": 1", "\"schema_version\": 0");
    let old_macros = fs::read_to_string(&macros_path)
        .unwrap()
        .replace("\"schema_version\": 1", "\"schema_version\": 0");
    let old_profile = fs::read_to_string(&profile_path)
        .unwrap()
        .replace("\"schema_version\": 1", "\"schema_version\": 0");

    fs::write(&state_path, &old_state).unwrap();
    fs::write(&macros_path, &old_macros).unwrap();
    fs::write(&profile_path, &old_profile).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.active_profile().id, profile_id);
    assert_eq!(reopened.state().schema_version, SCHEMA_VERSION);

    // Original v0 files preserved as .v0.bak before atomic migration
    let state_bak = dir.path().join("state.json.v0.bak");
    let macros_bak = dir.path().join("macros.json.v0.bak");
    let profile_bak = dir
        .path()
        .join("profiles")
        .join(format!("{profile_id}.json.v0.bak"));
    assert_eq!(fs::read_to_string(&state_bak).unwrap(), old_state);
    assert_eq!(fs::read_to_string(&macros_bak).unwrap(), old_macros);
    assert_eq!(fs::read_to_string(&profile_bak).unwrap(), old_profile);

    // Live files upgraded to schema_version: 1
    assert!(
        fs::read_to_string(&state_path)
            .unwrap()
            .contains("\"schema_version\": 1")
    );
    assert!(
        fs::read_to_string(&macros_path)
            .unwrap()
            .contains("\"schema_version\": 1")
    );
    assert!(
        fs::read_to_string(&profile_path)
            .unwrap()
            .contains("\"schema_version\": 1")
    );

    let migrated_count = reopened
        .warnings()
        .iter()
        .filter(|w| {
            matches!(
                w,
                StorageWarning::Migrated {
                    from_version: 0,
                    to_version: 1,
                    ..
                }
            )
        })
        .count();
    assert_eq!(migrated_count, 3, "warnings: {:?}", reopened.warnings());

    // Subsequent open produces zero warnings (backup files are ignored)
    let second = ProfileStore::open(dir.path()).unwrap();
    assert!(second.warnings().is_empty());
}

#[test]
fn newer_unsupported_profile_schema_is_skipped_without_overwriting_or_deleting() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let valid_id = store.active_profile().id;
    let mut second = Profile::factory_default("Gaming");
    second.lighting.effect = LightingEffect::Neon;
    store.save_profile(&second).unwrap();
    let future_id = second.id;
    drop(store);

    let future_path = dir
        .path()
        .join("profiles")
        .join(format!("{future_id}.json"));
    let future_json = format!(
        r#"{{
  "schema_version": 99,
  "id": "{future_id}",
  "name": "Future v99",
  "future_only_key": [1, 2, 3]
}}"#
    );
    fs::write(&future_path, &future_json).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert_eq!(reopened.profiles()[0].id, valid_id);
    assert_eq!(
        fs::read_to_string(&future_path).unwrap(),
        future_json,
        "unsupported Profile file must never be modified or deleted"
    );
    assert!(
        reopened.warnings().iter().any(|w| matches!(
            w,
            StorageWarning::UnsupportedSchemaVersion {
                path,
                found: 99,
                supported: 1
            } if path == &future_path
        )),
        "expected UnsupportedSchemaVersion warning, got {:?}",
        reopened.warnings()
    );
}

#[test]
fn newer_unsupported_macros_schema_refuses_to_clobber_macros_json() {
    let dir = TempDir::new().unwrap();
    let _store = ProfileStore::open(dir.path()).unwrap();

    let macros_path = dir.path().join("macros.json");
    let future_macros = r#"{"schema_version": 5, "macros": {}, "future_feature": true}"#;
    fs::write(&macros_path, future_macros).unwrap();

    let err = ProfileStore::open(dir.path()).unwrap_err();
    assert!(matches!(
        err,
        StorageError::UnsupportedSchemaVersion { found: 5, .. }
    ));
    assert_eq!(fs::read_to_string(&macros_path).unwrap(), future_macros);
}

#[test]
fn corrupt_profile_json_is_quarantined_while_remaining_valid_profiles_load() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let keep_id = store.active_profile().id;
    let mut second = Profile::factory_default("Trabalho");
    second.lighting.effect = LightingEffect::Aurora;
    store.save_profile(&second).unwrap();
    let corrupt_id = second.id;
    drop(store);

    let corrupt_path = dir
        .path()
        .join("profiles")
        .join(format!("{corrupt_id}.json"));
    let broken_body = "{ not valid json !!!";
    fs::write(&corrupt_path, broken_body).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert_eq!(reopened.profiles()[0].id, keep_id);
    assert!(!corrupt_path.exists(), "corrupt file must be moved aside");

    let quarantine = reopened.warnings().iter().find_map(|w| match w {
        StorageWarning::QuarantinedCorruptFile {
            path,
            quarantine_path,
            ..
        } if path == &corrupt_path => Some(quarantine_path.clone()),
        _ => None,
    });
    let quarantine = quarantine.expect("expected QuarantinedCorruptFile warning");
    assert!(
        quarantine
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with(&format!("{corrupt_id}.json.corrupt."))
    );
    assert_eq!(fs::read_to_string(&quarantine).unwrap(), broken_body);

    // Reopening again ignores the quarantined file and emits zero warnings
    let clean = ProfileStore::open(dir.path()).unwrap();
    assert!(clean.warnings().is_empty());
    assert_eq!(clean.profiles().len(), 1);
}

#[test]
fn all_profiles_corrupt_quarantines_and_seeds_padrao() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let only_id = store.active_profile().id;
    drop(store);

    let only_path = dir.path().join("profiles").join(format!("{only_id}.json"));
    fs::write(&only_path, "{broken").unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert_eq!(reopened.active_profile().name, "Padrão");
    assert_ne!(reopened.active_profile().id, only_id);
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::QuarantinedCorruptFile { path, .. } if path == &only_path
    )));
}

#[test]
fn missing_active_profile_id_falls_back_to_first_valid_profile_with_warning() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let first_id = store.active_profile().id;
    let second = Profile::factory_default("Código");
    store.save_profile(&second).unwrap();
    drop(store);

    let missing_id = Uuid::new_v4();
    let state_path = dir.path().join("state.json");
    fs::write(
        &state_path,
        format!(
            r#"{{
  "schema_version": 1,
  "active_profile_id": "{missing_id}",
  "profile_order": ["{}", "{}"],
  "live_preview_enabled": true
}}"#,
            second.id, first_id
        ),
    )
    .unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.active_profile().id, second.id);
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::RepairedActiveProfile {
            missing_id: m,
            fallback_id: f
        } if *m == missing_id && *f == second.id
    )));
}

#[test]
fn dangling_macro_references_are_reverted_to_default_and_persisted_with_warning() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let kept_macro = Macro {
        id: Uuid::new_v4(),
        name: "Valid Macro".into(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![MacroEvent::key(0x04, true, 10)],
    };
    store.save_macro(kept_macro.clone()).unwrap();

    let missing_macro_id = Uuid::new_v4();
    let mut profile = store.active_profile().clone();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro {
                macro_id: missing_macro_id,
            },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro {
                macro_id: missing_macro_id,
            },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgDn,
            KeyBinding::Macro {
                macro_id: kept_macro.id,
            },
        )
        .unwrap();
    store.save_profile(&profile).unwrap();
    drop(store);

    let reopened = ProfileStore::open(dir.path()).unwrap();
    let loaded = reopened.active_profile();
    assert_eq!(
        loaded.layers.binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Default
    );
    assert_eq!(
        loaded.layers.binding(Layer::Fn, PhysicalKey::W),
        KeyBinding::Default
    );
    assert_eq!(
        loaded.layers.binding(Layer::Base, PhysicalKey::PgDn),
        KeyBinding::Macro {
            macro_id: kept_macro.id
        }
    );
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::RepairedDanglingMacroRefs {
            profile_id,
            reverted_count: 2,
            ..
        } if *profile_id == profile.id
    )));

    // Repaired profile was persisted atomically, so next open has zero warnings
    let clean = ProfileStore::open(dir.path()).unwrap();
    assert!(clean.warnings().is_empty());
}

#[test]
fn corrupt_macros_json_is_quarantined_and_dangling_profile_refs_are_repaired() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let m = Macro {
        id: Uuid::new_v4(),
        name: "Burst".into(),
        playback_mode: PlaybackMode::PlayOnce,
        events: vec![MacroEvent::key(0x04, true, 10)],
    };
    store.save_macro(m.clone()).unwrap();
    let mut p = store.active_profile().clone();
    p.layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro { macro_id: m.id },
        )
        .unwrap();
    store.save_profile(&p).unwrap();
    drop(store);

    let macros_path = dir.path().join("macros.json");
    fs::write(&macros_path, "{ bad macros json").unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert!(reopened.macros().is_empty());
    assert_eq!(
        reopened
            .active_profile()
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Default
    );
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::QuarantinedCorruptFile { path, .. } if path == &macros_path
    )));
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::RepairedDanglingMacroRefs {
            reverted_count: 1,
            ..
        }
    )));
}

#[test]
fn only_unsupported_profile_seeds_padrao_without_touching_future_file() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let orig_id = store.active_profile().id;
    drop(store);

    let future_path = dir.path().join("profiles").join(format!("{orig_id}.json"));
    let future_json = format!(r#"{{"schema_version": 9, "id": "{orig_id}", "name": "v9"}}"#);
    fs::write(&future_path, &future_json).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert_eq!(reopened.active_profile().name, "Padrão");
    assert_ne!(reopened.active_profile().id, orig_id);
    assert_eq!(fs::read_to_string(&future_path).unwrap(), future_json);
    assert!(
        reopened
            .warnings()
            .iter()
            .any(|w| matches!(w, StorageWarning::UnsupportedSchemaVersion { found: 9, .. }))
    );
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::RepairedActiveProfile { missing_id, .. } if *missing_id == orig_id
    )));
}

#[test]
fn multi_profile_crud_reorder_and_last_profile_delete_guard_persist_to_disk() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let p1_id = store.active_profile().id;

    // Cannot delete the last remaining profile
    assert!(matches!(
        store.delete_profile(p1_id),
        Err(StorageError::CannotDeleteLastProfile)
    ));

    // Empty name rejected
    assert!(matches!(
        store.create_profile("   "),
        Err(StorageError::EmptyProfileName)
    ));

    // Create from factory baseline
    let p2 = store.create_profile("Gaming").unwrap();
    assert_eq!(p2.name, "Gaming");
    assert_eq!(p2.lighting.effect, LightingEffect::Wave);
    assert!(p2.layers.base.is_empty());
    assert_eq!(store.state().profile_order, vec![p1_id, p2.id]);

    // Customize p2 and duplicate it
    let mut p2_edited = p2.clone();
    p2_edited.lighting.effect = LightingEffect::Neon;
    p2_edited
        .layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    store.save_profile(&p2_edited).unwrap();

    let p3 = store.duplicate_profile(p2.id, "Gaming (cópia)").unwrap();
    assert_ne!(p3.id, p2.id);
    assert_eq!(p3.name, "Gaming (cópia)");
    assert_eq!(p3.lighting.effect, LightingEffect::Neon);
    assert_eq!(
        p3.layers.binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Fn
    );
    assert_eq!(store.state().profile_order, vec![p1_id, p2.id, p3.id]);

    // Rename p3
    let p3_renamed = store.rename_profile(p3.id, "Trabalho").unwrap();
    assert_eq!(p3_renamed.name, "Trabalho");
    assert!(matches!(
        store.rename_profile(p3.id, "  "),
        Err(StorageError::EmptyProfileName)
    ));

    // Reorder: move Trabalho up twice -> [p3, p1, p2], boundary move_up returns false
    assert!(store.move_profile_up(p3.id).unwrap());
    assert_eq!(store.state().profile_order, vec![p1_id, p3.id, p2.id]);
    assert!(store.move_profile_up(p3.id).unwrap());
    assert_eq!(store.state().profile_order, vec![p3.id, p1_id, p2.id]);
    assert!(!store.move_profile_up(p3.id).unwrap());
    assert!(!store.move_profile_down(p2.id).unwrap());
    assert!(store.move_profile_down(p3.id).unwrap());
    assert_eq!(store.state().profile_order, vec![p1_id, p3.id, p2.id]);

    // Switch active profile and verify everything persists across reopen
    store.set_active_profile(p3.id).unwrap();
    drop(store);

    let mut reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.active_profile().id, p3.id);
    assert_eq!(reopened.active_profile().name, "Trabalho");
    assert_eq!(
        reopened.profiles().iter().map(|p| p.id).collect::<Vec<_>>(),
        vec![p1_id, p3.id, p2.id]
    );

    // Delete active profile (p3) -> file removed, falls back to neighbor (p1), order updated
    let p3_file = dir.path().join("profiles").join(format!("{}.json", p3.id));
    assert!(p3_file.exists());
    let next_active = reopened.delete_profile(p3.id).unwrap();
    assert_eq!(next_active, p1_id);
    assert_eq!(reopened.active_profile().id, p1_id);
    assert!(!p3_file.exists());
    assert_eq!(reopened.state().profile_order, vec![p1_id, p2.id]);

    // Delete p2 -> only p1 remains; deleting p1 fails with CannotDeleteLastProfile
    reopened.delete_profile(p2.id).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert!(matches!(
        reopened.delete_profile(p1_id),
        Err(StorageError::CannotDeleteLastProfile)
    ));
}

#[test]
fn blank_profile_name_json_is_rejected_at_deserialize_and_quarantined() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let keep_id = store.active_profile().id;
    let second = store.create_profile("Gaming").unwrap();
    drop(store);

    let bad_path = dir
        .path()
        .join("profiles")
        .join(format!("{}.json", second.id));
    let blank_name_json = fs::read_to_string(&bad_path)
        .unwrap()
        .replace("\"Gaming\"", "\"   \"");
    fs::write(&bad_path, blank_name_json).unwrap();

    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.profiles().len(), 1);
    assert_eq!(reopened.profiles()[0].id, keep_id);
    assert!(reopened.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::QuarantinedCorruptFile { path, reason, .. }
            if path == &bad_path && reason.contains("cannot be empty")
    )));
}

#[test]
fn unsupported_macros_schema_aborts_before_mutating_corrupt_or_old_state_json() {
    let dir = TempDir::new().unwrap();
    let _store = ProfileStore::open(dir.path()).unwrap();

    let state_path = dir.path().join("state.json");
    let macros_path = dir.path().join("macros.json");
    let broken_state = "{ broken state json";
    fs::write(&state_path, broken_state).unwrap();
    fs::write(&macros_path, r#"{"schema_version": 9, "macros": {}}"#).unwrap();

    let err = ProfileStore::open(dir.path()).unwrap_err();
    assert!(matches!(
        err,
        StorageError::UnsupportedSchemaVersion { found: 9, .. }
    ));
    // state.json must NOT have been quarantined or overwritten because open() aborted early
    assert!(state_path.exists());
    assert_eq!(fs::read_to_string(&state_path).unwrap(), broken_state);
}

#[test]
fn out_of_range_lighting_bounds_are_rejected_at_deserialize_and_quarantined() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let keep_id = store.active_profile().id;
    drop(store);

    for (field, value) in [("brightness", 5u8), ("speed", 5u8)] {
        let bad_id = Uuid::new_v4();
        let bad_path = dir.path().join("profiles").join(format!("{bad_id}.json"));
        let brightness = if field == "brightness" { value } else { 3 };
        let speed = if field == "speed" { value } else { 2 };
        let bad_json = format!(
            r##"{{
                "schema_version": 1,
                "id": "{bad_id}",
                "name": "OutOfRange-{field}",
                "lighting": {{
                    "effect": "wave",
                    "brightness": {brightness},
                    "speed": {speed},
                    "color_mode": "rainbow",
                    "color": "#FFFFFF",
                    "per_key": {{}}
                }},
                "layers": {{ "base": {{}}, "fn": {{}} }}
            }}"##
        );
        fs::write(&bad_path, bad_json).unwrap();

        let reopened = ProfileStore::open(dir.path()).unwrap();
        assert_eq!(reopened.profiles().len(), 1);
        assert_eq!(reopened.profiles()[0].id, keep_id);
        assert!(reopened.warnings().iter().any(|w| matches!(
            w,
            StorageWarning::QuarantinedCorruptFile { path, reason, .. }
                if path == &bad_path && reason.contains(field) && reason.contains("out of range")
        )));
    }
}
