use std::fs;

use openhailstorm_core::bundle::{
    BUNDLE_FILE_EXTENSION, BUNDLE_HARDWARE_ID, BUNDLE_KIND_PROFILE, BUNDLE_SCHEMA_VERSION,
    BundleImportError, BundleValidationError, build_profile_bundle, parse_and_validate_bundle,
    profile_export_filename,
};
use openhailstorm_core::domain::{
    ColorMode, ComboModifiers, HidModifier, KeyBinding, Layer, LightingEffect, MAX_MACRO_EVENTS,
    Macro, MacroError, MacroEvent, MacroLibrary, MacroMouseButton, MediaAction, MouseAction,
    PlaybackMode, Profile, RgbColor,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::storage::{ProfileStore, StorageError};
use serde_json::Value;
use tempfile::TempDir;
use uuid::Uuid;

fn sample_macro(id: Uuid, name: &str, mode: PlaybackMode, delay_ms: u16) -> Macro {
    Macro {
        id,
        name: name.to_string(),
        playback_mode: mode,
        events: vec![
            MacroEvent::key(0x04, true, delay_ms),
            MacroEvent::key(0x04, false, 0),
        ],
    }
}

#[test]
fn profile_export_filename_slugifies_portuguese_names_and_appends_extension() {
    assert_eq!(
        profile_export_filename("Padrão"),
        "padrao.openhailstorm.json"
    );
    assert_eq!(
        profile_export_filename("Uso Diário"),
        "uso-diario.openhailstorm.json"
    );
    assert_eq!(
        profile_export_filename("  Café & Ação! #2  "),
        "cafe-acao-2.openhailstorm.json"
    );
    assert_eq!(profile_export_filename("   "), "profile.openhailstorm.json");
    assert!(profile_export_filename("Gaming").ends_with(BUNDLE_FILE_EXTENSION));
}

#[test]
fn export_profile_bundle_writes_self_contained_envelope_with_only_referenced_macros() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let macro_a = sample_macro(Uuid::new_v4(), "Alpha", PlaybackMode::PlayOnce, 25);
    let macro_b = Macro {
        id: Uuid::new_v4(),
        name: "Beta".to_string(),
        playback_mode: PlaybackMode::Repeat { count: 3 },
        events: vec![
            MacroEvent::mouse(MacroMouseButton::Left, true, 15),
            MacroEvent::mouse(MacroMouseButton::Left, false, 0),
        ],
    };
    let unused_macro = sample_macro(Uuid::new_v4(), "Unused", PlaybackMode::Toggle, 50);

    store.save_macro(macro_a.clone()).unwrap();
    store.save_macro(macro_b.clone()).unwrap();
    store.save_macro(unused_macro).unwrap();

    let mut profile = store.create_profile("Uso Diário").unwrap();
    profile.lighting.effect = LightingEffect::Custom;
    profile.lighting.color_mode = ColorMode::Fixed;
    profile.lighting.color = RgbColor::new(0x38, 0xBD, 0xF8);
    profile.lighting.brightness = 4;
    profile.lighting.speed = 1;
    profile
        .lighting
        .per_key
        .set(PhysicalKey::W, RgbColor::new(0xFF, 0x00, 0x80));
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::CapsLock,
            KeyBinding::standard(0x39).unwrap(),
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro {
                macro_id: macro_a.id,
            },
        )
        .unwrap();
    // Reference macro_a twice across layers to ensure bundle deduplicates it.
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro {
                macro_id: macro_a.id,
            },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgDn,
            KeyBinding::Macro {
                macro_id: macro_b.id,
            },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::Home,
            KeyBinding::combo(
                ComboModifiers::two(HidModifier::LeftCtrl, HidModifier::LeftShift).unwrap(),
                0x06,
            )
            .unwrap(),
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::R,
            KeyBinding::Media {
                action: MediaAction::PlayPause,
            },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::T,
            KeyBinding::Mouse {
                action: MouseAction::RightClick,
            },
        )
        .unwrap();
    store.save_profile(&profile).unwrap();

    let out_path = dir.path().join("export.openhailstorm.json");
    let bundle = store
        .export_profile_bundle(profile.id, &out_path, "0.1.0")
        .unwrap();

    assert_eq!(bundle.schema_version, BUNDLE_SCHEMA_VERSION);
    assert_eq!(bundle.kind, BUNDLE_KIND_PROFILE);
    assert_eq!(bundle.hardware_id, BUNDLE_HARDWARE_ID);
    assert_eq!(bundle.app_version, "0.1.0");
    assert_eq!(bundle.profile, profile);
    assert_eq!(bundle.macros.len(), 2);
    assert!(bundle.macros.iter().any(|m| m.id == macro_a.id));
    assert!(bundle.macros.iter().any(|m| m.id == macro_b.id));

    let raw = fs::read_to_string(&out_path).unwrap();
    assert!(raw.contains('\n'), "bundle JSON must be pretty-printed");
    let json: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["kind"], "profile");
    assert_eq!(json["hardware_id"], "4a4c:e987");
    assert_eq!(json["app_version"], "0.1.0");
    assert!(
        json["exported_at"]
            .as_str()
            .is_some_and(|s| s.ends_with('Z') && s.len() == 20)
    );
    assert_eq!(json["macros"].as_array().unwrap().len(), 2);
}

#[test]
fn build_profile_bundle_rejects_dangling_macro_reference() {
    let mut profile = Profile::factory_default("Broken");
    let missing = Uuid::new_v4();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro { macro_id: missing },
        )
        .unwrap();

    let err = build_profile_bundle(
        &profile,
        &MacroLibrary::default(),
        "0.1.0",
        "2026-12-21T00:00:00Z",
    )
    .unwrap_err();
    assert!(matches!(
        err,
        StorageError::InvalidMacro(MacroError::MissingMacro { macro_id }) if macro_id == missing
    ));
}

fn valid_bundle_json() -> Value {
    let macro_id = Uuid::new_v4();
    serde_json::json!({
        "schema_version": 1,
        "kind": "profile",
        "hardware_id": "4a4c:e987",
        "app_version": "0.1.0",
        "exported_at": "2026-12-21T00:00:00Z",
        "profile": {
            "id": Uuid::new_v4().to_string(),
            "name": "Shared",
            "lighting": {
                "effect": "wave",
                "brightness": 3,
                "speed": 2,
                "color_mode": "fixed",
                "color": "#38BDF8",
                "per_key": { "w": "#FFFFFF" }
            },
            "layers": {
                "base": {
                    "pg_up": { "kind": "macro", "macro_id": macro_id.to_string() }
                },
                "fn": {}
            }
        },
        "macros": [
            {
                "id": macro_id.to_string(),
                "name": "TestMac",
                "playback_mode": { "kind": "play_once" },
                "events": [
                    { "input": { "kind": "key", "usage": 4 }, "pressed": true, "delay_ms": 20 },
                    { "input": { "kind": "key", "usage": 4 }, "pressed": false, "delay_ms": 0 }
                ]
            }
        ]
    })
}

fn expect_validation_err(json: &Value) -> BundleValidationError {
    parse_and_validate_bundle(&serde_json::to_string(json).unwrap())
        .expect_err("expected validation failure")
}

#[test]
fn parse_and_validate_bundle_accepts_valid_payload() {
    let json = valid_bundle_json();
    let bundle = parse_and_validate_bundle(&serde_json::to_string(&json).unwrap()).unwrap();
    assert_eq!(bundle.schema_version, 1);
    assert_eq!(bundle.kind, "profile");
    assert_eq!(bundle.hardware_id, "4a4c:e987");
    assert_eq!(bundle.profile.name, "Shared");
    assert_eq!(bundle.macros.len(), 1);
}

#[test]
fn parse_and_validate_bundle_rejects_malformed_json_syntax() {
    let err = parse_and_validate_bundle("{ not valid json").unwrap_err();
    assert_eq!(err.0.len(), 1);
    assert_eq!(err.0[0].path, "$");
}

#[test]
fn parse_and_validate_bundle_collects_multiple_envelope_and_domain_errors_without_short_circuiting()
{
    let missing_macro_id = Uuid::new_v4();
    let mut bad = valid_bundle_json();
    bad["schema_version"] = serde_json::json!(2);
    bad["kind"] = serde_json::json!("macro_pack");
    bad["hardware_id"] = serde_json::json!("1234:5678");
    bad["unexpected_root"] = serde_json::json!(true);
    bad["profile"]["lighting"]["effect"] = serde_json::json!("unicorn_glow");
    bad["profile"]["lighting"]["brightness"] = serde_json::json!(5);
    bad["profile"]["lighting"]["speed"] = serde_json::json!(9);
    bad["profile"]["lighting"]["color"] = serde_json::json!("38BDF8"); // missing '#'
    bad["profile"]["lighting"]["per_key"] = serde_json::json!({
        "bogus_key": "#FFFFFF",
        "a": "#ZZ0000"
    });
    bad["profile"]["layers"]["base"]["home"] = serde_json::json!({
        "kind": "combo",
        "modifiers": ["left_ctrl", "left_shift", "left_alt"],
        "usage": 4
    });
    bad["profile"]["layers"]["base"]["del"] = serde_json::json!({
        "kind": "macro",
        "macro_id": missing_macro_id.to_string()
    });
    bad["profile"]["layers"]["fn"]["tab"] = serde_json::json!({ "kind": "fn" });
    bad["profile"]["layers"]["fn"]["num_1"] = serde_json::json!({
        "kind": "standard",
        "usage": 4
    });
    bad["macros"][0]["events"][0]["delay_ms"] = serde_json::json!(10000);
    bad["macros"][0]["extra_field"] = serde_json::json!("nope");

    let err = expect_validation_err(&bad);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();

    assert!(paths.contains(&"$.schema_version"), "got: {paths:?}");
    assert!(paths.contains(&"$.kind"), "got: {paths:?}");
    assert!(paths.contains(&"$.hardware_id"), "got: {paths:?}");
    assert!(paths.contains(&"$.unexpected_root"), "got: {paths:?}");
    assert!(
        paths.contains(&"$.profile.lighting.effect"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.lighting.brightness"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.lighting.speed"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.lighting.color"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.lighting.per_key.bogus_key"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.lighting.per_key.a"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.layers.base.home.modifiers"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.profile.layers.base.del.macro_id"),
        "got: {paths:?}"
    );
    assert!(paths.contains(&"$.profile.layers.fn.tab"), "got: {paths:?}");
    assert!(
        paths.contains(&"$.profile.layers.fn.num_1"),
        "got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.macros[0].events[0].delay_ms"),
        "got: {paths:?}"
    );
    assert!(paths.contains(&"$.macros[0].extra_field"), "got: {paths:?}");
}

#[test]
fn parse_and_validate_bundle_rejects_over_ten_macro_slots_and_over_62_macro_events() {
    let mut bad = valid_bundle_json();
    let macro_id = bad["macros"][0]["id"].as_str().unwrap().to_string();

    // Bind 11 keys on Base Layer to the macro (limit is 10).
    let eleven_keys = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"];
    let mut base = serde_json::Map::new();
    for k in eleven_keys {
        base.insert(
            k.to_string(),
            serde_json::json!({ "kind": "macro", "macro_id": macro_id }),
        );
    }
    bad["profile"]["layers"]["base"] = Value::Object(base);

    // Put 63 events in the macro (limit is 62).
    let events: Vec<Value> = (0..=MAX_MACRO_EVENTS)
        .map(|i| {
            serde_json::json!({
                "input": { "kind": "key", "usage": 4 },
                "pressed": i % 2 == 0,
                "delay_ms": 10
            })
        })
        .collect();
    bad["macros"][0]["events"] = Value::Array(events);

    let err = expect_validation_err(&bad);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();
    assert!(
        paths.contains(&"$.profile.layers"),
        "expected macro slot limit issue, got: {paths:?}"
    );
    assert!(
        paths.contains(&"$.macros[0].events"),
        "expected 62-event limit issue, got: {paths:?}"
    );
}

#[test]
fn parse_and_validate_bundle_rejects_invalid_repeat_count_duplicate_macro_id_and_combo_order() {
    let mut bad = valid_bundle_json();
    let m1_id = bad["macros"][0]["id"].as_str().unwrap().to_string();
    bad["macros"][0]["playback_mode"] = serde_json::json!({ "kind": "repeat", "count": 1 });
    bad["macros"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "id": m1_id,
            "name": "Duplicate",
            "playback_mode": { "kind": "toggle" },
            "events": [
                { "input": { "kind": "mouse", "button": "left" }, "pressed": true, "delay_ms": 0 }
            ]
        }));
    bad["profile"]["layers"]["base"]["tab"] = serde_json::json!({
        "kind": "combo",
        "modifiers": ["left_shift", "left_ctrl"],
        "usage": 4
    });

    let err = expect_validation_err(&bad);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();
    assert!(
        paths.contains(&"$.macros[0].playback_mode.count"),
        "got: {paths:?}"
    );
    assert!(paths.contains(&"$.macros[1].id"), "got: {paths:?}");
    assert!(
        paths.contains(&"$.profile.layers.base.tab.modifiers"),
        "got: {paths:?}"
    );
}

#[test]
fn parse_and_validate_bundle_rejects_delay_and_hex_boundary_violations_without_clamping() {
    let mut bad = valid_bundle_json();
    bad["macros"][0]["events"][0]["delay_ms"] = serde_json::json!(9999);
    // 9999 is valid, 10000 is invalid.
    assert!(parse_and_validate_bundle(&serde_json::to_string(&bad).unwrap()).is_ok());

    bad["macros"][0]["events"][0]["delay_ms"] = serde_json::json!(10000);
    bad["profile"]["lighting"]["color"] = serde_json::json!("#12345");
    bad["macros"][0]["events"][1]["input"] = serde_json::json!({ "kind": "key", "usage": 0 });
    bad["profile"]["layers"]["base"]["esc"] = serde_json::json!({
        "kind": "combo",
        "modifiers": ["left_ctrl"],
        "usage": 0xE1
    });

    let err = expect_validation_err(&bad);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();
    assert!(paths.contains(&"$.macros[0].events[0].delay_ms"));
    assert!(paths.contains(&"$.profile.lighting.color"));
    assert!(paths.contains(&"$.macros[0].events[1].input.usage"));
    assert!(paths.contains(&"$.profile.layers.base.esc.usage"));
}

fn snapshot_dir_contents(root: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let mut out = std::collections::BTreeMap::new();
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
fn import_invalid_bundle_leaves_host_storage_completely_untouched() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let before = snapshot_dir_contents(dir.path());
    let before_profiles = store.profiles().to_vec();
    let before_macros = store.macros().clone();

    let mut bad = valid_bundle_json();
    bad["hardware_id"] = serde_json::json!("9999:0000");
    bad["macros"][0]["events"][0]["delay_ms"] = serde_json::json!(15000);
    let bad_path = dir.path().join("bad.openhailstorm.json");
    fs::write(&bad_path, serde_json::to_string_pretty(&bad).unwrap()).unwrap();

    let err = store
        .import_profile_bundle(&bad_path, "importado")
        .unwrap_err();
    match err {
        BundleImportError::Validation(val) => assert_eq!(val.0.len(), 2),
        other => panic!("expected validation error, got {other:?}"),
    }

    assert_eq!(snapshot_dir_contents(dir.path()), before);
    assert_eq!(store.profiles(), before_profiles.as_slice());
    assert_eq!(store.macros(), &before_macros);
}

#[test]
fn import_round_trip_mints_new_profile_uuid_suffixes_collisions_and_deduplicates_macros() {
    let src_dir = TempDir::new().unwrap();
    let mut src_store = ProfileStore::open(src_dir.path()).unwrap();

    let shared_same = sample_macro(Uuid::new_v4(), "SameMac", PlaybackMode::PlayOnce, 20);
    let shared_modified = sample_macro(Uuid::new_v4(), "ModMac", PlaybackMode::PlayOnce, 20);
    let brand_new = sample_macro(Uuid::new_v4(), "BrandNew", PlaybackMode::Toggle, 40);

    src_store.save_macro(shared_same.clone()).unwrap();
    src_store.save_macro(shared_modified.clone()).unwrap();
    src_store.save_macro(brand_new.clone()).unwrap();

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
                macro_id: shared_same.id,
            },
        )
        .unwrap();
    src_profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgDn,
            KeyBinding::Macro {
                macro_id: shared_modified.id,
            },
        )
        .unwrap();
    src_profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro {
                macro_id: shared_modified.id,
            },
        )
        .unwrap();
    src_profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::Home,
            KeyBinding::Macro {
                macro_id: brand_new.id,
            },
        )
        .unwrap();
    src_store.save_profile(&src_profile).unwrap();

    let bundle_path = src_dir.path().join("uso-diario.openhailstorm.json");
    src_store
        .export_profile_bundle(src_profile.id, &bundle_path, "0.1.0")
        .unwrap();

    // Prepare destination store with:
    // - an existing profile named "Uso Diário" (collision!)
    // - local copy of shared_same with identical ID + content (different name should still reuse!)
    // - local copy of shared_modified with SAME ID but DIFFERENT delay/playback mode (must clone + rewrite!)
    // - local macro with different ID but same name "BrandNew" (collision suffixing!)
    let dst_dir = TempDir::new().unwrap();
    let mut dst_store = ProfileStore::open(dst_dir.path()).unwrap();
    let existing_profile = dst_store.create_profile("Uso Diário").unwrap();
    let active_before = dst_store.state().active_profile_id;

    let mut local_same = shared_same.clone();
    local_same.name = "LocalSameAlias".to_string();
    let local_modified = sample_macro(shared_modified.id, "ModMac", PlaybackMode::WhileHeld, 99);
    let colliding_name_macro = sample_macro(Uuid::new_v4(), "BrandNew", PlaybackMode::PlayOnce, 10);

    dst_store.save_macro(local_same.clone()).unwrap();
    dst_store.save_macro(local_modified.clone()).unwrap();
    dst_store.save_macro(colliding_name_macro.clone()).unwrap();

    let report = dst_store
        .import_profile_bundle(&bundle_path, "importado")
        .unwrap();

    assert_ne!(report.profile.id, src_profile.id);
    assert_ne!(report.profile.id, existing_profile.id);
    assert_eq!(report.profile.name, "Uso Diário (importado)");
    assert_eq!(report.reused_macros, 1);
    assert_eq!(report.created_macros, 2);
    assert_eq!(dst_store.state().active_profile_id, active_before);
    assert_eq!(
        dst_store.state().profile_order.last(),
        Some(&report.profile.id)
    );

    // Identical ID + content macro reused unchanged
    assert_eq!(
        report
            .profile
            .layers
            .binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Macro {
            macro_id: shared_same.id
        }
    );
    assert_eq!(
        dst_store.macros().get(shared_same.id).unwrap(),
        &local_same,
        "reused local macro must stay untouched"
    );

    // Same ID with modified content cloned with new UUID & rewritten on BOTH Base and FN layers
    let cloned_mod_id = match report
        .profile
        .layers
        .binding(Layer::Base, PhysicalKey::PgDn)
    {
        KeyBinding::Macro { macro_id } => macro_id,
        other => panic!("expected macro binding on PgDn, got {other:?}"),
    };
    assert_ne!(cloned_mod_id, shared_modified.id);
    assert_eq!(
        report.profile.layers.binding(Layer::Fn, PhysicalKey::W),
        KeyBinding::Macro {
            macro_id: cloned_mod_id
        }
    );
    // Original local macro untouched
    assert_eq!(
        dst_store.macros().get(shared_modified.id).unwrap(),
        &local_modified
    );
    let cloned_mod = dst_store.macros().get(cloned_mod_id).unwrap();
    assert_eq!(cloned_mod.name, "ModMac (importado)");
    assert_eq!(cloned_mod.playback_mode, shared_modified.playback_mode);
    assert_eq!(cloned_mod.events, shared_modified.events);

    // Brand-new macro with colliding name got fresh UUID and suffixed name
    let imported_new_id = match report
        .profile
        .layers
        .binding(Layer::Base, PhysicalKey::Home)
    {
        KeyBinding::Macro { macro_id } => macro_id,
        other => panic!("expected macro binding on Home, got {other:?}"),
    };
    assert_ne!(imported_new_id, brand_new.id);
    assert_ne!(imported_new_id, colliding_name_macro.id);
    assert_eq!(
        dst_store.macros().get(imported_new_id).unwrap().name,
        "BrandNew (importado)"
    );

    // Second import of same bundle suffixes profile name with "(importado 2)" and reuses all 3?
    // Wait: brand_new & shared_modified now have different IDs from the bundle, so same_id matches 1
    // and the other 2 clone again with "(importado 2)".
    let report2 = dst_store
        .import_profile_bundle(&bundle_path, "importado")
        .unwrap();
    assert_ne!(report2.profile.id, report.profile.id);
    assert_eq!(report2.profile.name, "Uso Diário (importado 2)");
    assert_eq!(report2.reused_macros, 1);
    assert_eq!(report2.created_macros, 2);

    // Verify persistence across reopen
    let reopened = ProfileStore::open(dst_dir.path()).unwrap();
    assert!(reopened.warnings().is_empty());
    assert_eq!(reopened.profiles().len(), 4); // Padrão, Uso Diário, (importado), (importado 2)
    assert_eq!(
        reopened.profile(report.profile.id).unwrap(),
        &report.profile
    );
    assert_eq!(
        reopened.profile(report2.profile.id).unwrap(),
        &report2.profile
    );
}

#[test]
fn profile_export_filename_truncates_very_long_names() {
    let long_name = "a".repeat(200);
    let filename = profile_export_filename(&long_name);
    let expected = format!("{}.{BUNDLE_FILE_EXTENSION}", "a".repeat(64));
    assert_eq!(filename, expected);
}

#[test]
fn parse_and_validate_bundle_covers_remaining_failure_modes_and_avoids_cascading_dangling_refs() {
    // Non-object root
    let err = parse_and_validate_bundle("[]").unwrap_err();
    assert_eq!(err.0.len(), 1);
    assert_eq!(err.0[0].path, "$");

    // Missing `$.macros` does not emit cascading dangling macro_id errors
    let mut missing_macros = valid_bundle_json();
    missing_macros.as_object_mut().unwrap().remove("macros");
    let err = expect_validation_err(&missing_macros);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();
    assert_eq!(paths, vec!["$.macros"]);

    // Missing required `profile` and `lighting`
    let missing_profile = serde_json::json!({
        "schema_version": 1,
        "kind": "profile",
        "hardware_id": "4a4c:e987",
        "app_version": "0.1.0",
        "exported_at": "2026-12-21T00:00:00Z",
        "macros": []
    });
    let err = expect_validation_err(&missing_profile);
    assert_eq!(err.0[0].path, "$.profile");

    // Empty macro events, bad enums, bad numeric types, non-UUIDs, blank names, bad combo/standard
    let mut bad = valid_bundle_json();
    bad["profile"]["id"] = serde_json::json!("not-a-uuid");
    bad["profile"]["name"] = serde_json::json!("   ");
    bad["profile"]["lighting"]["color_mode"] = serde_json::json!("psychedelic");
    bad["profile"]["lighting"]["brightness"] = serde_json::json!(-1);
    bad["profile"]["lighting"]["speed"] = serde_json::json!(2.5);
    bad["profile"]["layers"]["base"]["a"] = serde_json::json!({ "kind": "standard", "usage": 0 });
    bad["profile"]["layers"]["base"]["b"] = serde_json::json!({ "kind": "standard", "usage": 256 });
    bad["profile"]["layers"]["base"]["c"] =
        serde_json::json!({ "kind": "combo", "modifiers": [], "usage": 4 });
    bad["profile"]["layers"]["base"]["d"] = serde_json::json!({
        "kind": "combo",
        "modifiers": ["left_ctrl", "left_ctrl"],
        "usage": 4
    });
    bad["profile"]["layers"]["base"]["e"] =
        serde_json::json!({ "kind": "media", "action": "warp_drive" });
    bad["profile"]["layers"]["base"]["f"] =
        serde_json::json!({ "kind": "mouse", "action": "triple_kick" });
    bad["macros"][0]["id"] = serde_json::json!("bad-macro-uuid");
    bad["macros"][0]["name"] = serde_json::json!("");
    bad["macros"][0]["events"] = serde_json::json!([]);
    bad["macros"].as_array_mut().unwrap().push(serde_json::json!({
        "id": Uuid::new_v4().to_string(),
        "name": "BadInput",
        "playback_mode": { "kind": "play_once" },
        "events": [
            { "input": { "kind": "gamepad", "button": "a" }, "pressed": true, "delay_ms": 0 },
            { "input": { "kind": "mouse", "button": "thumb_9" }, "pressed": true, "delay_ms": 0 }
        ]
    }));

    let err = expect_validation_err(&bad);
    let paths: Vec<&str> = err.0.iter().map(|i| i.path.as_str()).collect();
    for expected in [
        "$.profile.id",
        "$.profile.name",
        "$.profile.lighting.color_mode",
        "$.profile.lighting.brightness",
        "$.profile.lighting.speed",
        "$.profile.layers.base.a.usage",
        "$.profile.layers.base.b.usage",
        "$.profile.layers.base.c.modifiers",
        "$.profile.layers.base.d.modifiers",
        "$.profile.layers.base.e.action",
        "$.profile.layers.base.f.action",
        "$.macros[0].id",
        "$.macros[0].name",
        "$.macros[0].events",
        "$.macros[1].events[0].input.kind",
        "$.macros[1].events[1].input.button",
    ] {
        assert!(paths.contains(&expected), "missing {expected} in {paths:?}");
    }
}

#[test]
fn import_missing_file_returns_io_error_without_touching_storage() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();
    let before = snapshot_dir_contents(dir.path());
    let missing = dir.path().join("does-not-exist.openhailstorm.json");

    let err = store
        .import_profile_bundle(&missing, "importado")
        .unwrap_err();
    assert!(matches!(err, BundleImportError::Io { .. }));
    assert_eq!(snapshot_dir_contents(dir.path()), before);
}

#[test]
fn import_legacy_hhailstorm_json_extension_remains_supported() {
    let src_dir = TempDir::new().unwrap();
    let src_store = ProfileStore::open(src_dir.path()).unwrap();
    let src_profile_id = src_store.active_profile().id;
    let legacy_path = src_dir.path().join("legacy.hhailstorm.json");
    src_store
        .export_profile_bundle(src_profile_id, &legacy_path, "0.1.2")
        .unwrap();

    let dst_dir = TempDir::new().unwrap();
    let mut dst_store = ProfileStore::open(dst_dir.path()).unwrap();
    let report = dst_store
        .import_profile_bundle(&legacy_path, "importado")
        .expect("legacy .hhailstorm.json bundle should still import");

    assert_eq!(report.profile.name, "Padrão (importado)");
    assert_eq!(dst_store.profiles().len(), 2);
}
