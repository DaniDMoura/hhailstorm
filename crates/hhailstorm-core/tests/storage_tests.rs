use std::fs;

use hhailstorm_core::domain::{ColorMode, LightingEffect, Locale, PerKeyMap, RgbColor};
use hhailstorm_core::matrix::PhysicalKey;
use hhailstorm_core::storage::{ProfileStore, SCHEMA_VERSION, StorageError};
use tempfile::TempDir;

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
fn unknown_fields_in_state_json_are_rejected() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let id = store.active_profile().id;
    drop(store);

    fs::write(
        dir.path().join("state.json"),
        format!(
            r#"{{
                "schema_version": 1,
                "active_profile_id": "{id}",
                "profile_order": ["{id}"],
                "live_preview_enabled": true,
                "unexpected_field": 123
            }}"#
        ),
    )
    .unwrap();

    let err = ProfileStore::open(dir.path()).unwrap_err();
    assert!(
        err.to_string().contains("unexpected_field") || err.to_string().contains("unknown field"),
        "unexpected error: {err}"
    );
}

#[test]
fn newer_schema_version_with_new_fields_reports_unsupported_schema_version() {
    let dir = TempDir::new().unwrap();
    let store = ProfileStore::open(dir.path()).unwrap();
    let id = store.active_profile().id;
    drop(store);

    fs::write(
        dir.path().join("state.json"),
        format!(
            r#"{{
                "schema_version": 2,
                "active_profile_id": "{id}",
                "profile_order": ["{id}"],
                "future_v2_field": true
            }}"#
        ),
    )
    .unwrap();

    let err = ProfileStore::open(dir.path()).unwrap_err();
    assert!(
        matches!(err, StorageError::UnsupportedSchemaVersion { found: 2, .. }),
        "expected UnsupportedSchemaVersion(2), got {err:?}"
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
