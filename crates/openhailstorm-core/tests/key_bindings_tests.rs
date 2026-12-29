use std::fs;

use openhailstorm_core::domain::{
    ComboModifiers, HidModifier, KeyBinding, KeyBindingError, Layer, MAX_MACRO_SLOTS, MediaAction,
    MouseAction, Profile, ProfileLayers,
};
use openhailstorm_core::hid_keys::{HID_KEY_CATALOG, hid_key_info, search_hid_keys};
use openhailstorm_core::matrix::{
    MATRIX_SLOTS, PHYSICAL_KEYS, PhysicalKey, RESERVED_FN_KEY_COUNT, UNUSED_SLOTS,
};
use openhailstorm_core::protocol::{
    LAYER_PACKETS_PER_LAYER, LAYER_TOTAL_PACKETS, Opcode, REPORT_LEN, VerifiedReport,
    encode_layer_bindings,
};
use openhailstorm_core::storage::ProfileStore;
use tempfile::TempDir;
use uuid::Uuid;

fn extract_entry(packets: &[VerifiedReport], layer_offset: usize, pos: u8) -> [u8; 4] {
    let pos = usize::from(pos);
    let pkt_idx = pos / 14;
    let slot_in_pkt = pos % 14;
    let offset = 6 + slot_in_pkt * 4;
    let bytes = packets[layer_offset + pkt_idx].as_bytes();
    [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]
}

#[test]
fn factory_default_layers_encode_20_exact_0x18_packets_with_abnt2_defaults_and_zeroed_unused_slots()
{
    let layers = ProfileLayers::default();
    let packets = encode_layer_bindings(&layers).expect("default layers encode cleanly");
    assert_eq!(packets.len(), LAYER_TOTAL_PACKETS);

    // Check packet headers and trailing zero-padding for both Base (0x00) and FN (0x02)
    for (layer_idx, expected_layer_byte) in [(0usize, 0x00u8), (LAYER_PACKETS_PER_LAYER, 0x02u8)] {
        for n in 0..LAYER_PACKETS_PER_LAYER {
            let report = &packets[layer_idx + n];
            assert_eq!(report.opcode(), Opcode::LayerBindings);
            let bytes = report.as_bytes();
            assert_eq!(bytes[0], 0x01);
            assert_eq!(bytes[1], 0x18);
            assert_eq!(bytes[2], expected_layer_byte);
            assert_eq!(bytes[3], 0x00);
            assert_eq!(bytes[4], n as u8);
            let expected_len = if n < 9 { 0x38 } else { 0x18 };
            assert_eq!(bytes[5], expected_len);

            // Trailing bytes after payload must be zero
            let payload_end = 6 + usize::from(expected_len);
            assert!(
                bytes[payload_end..REPORT_LEN].iter().all(|&b| b == 0),
                "non-zero trailing padding in layer 0x{expected_layer_byte:02X} pkt {n}"
            );
        }

        // All 63 unused slots must be [0, 0, 0, 0]
        for &unused_pos in &UNUSED_SLOTS {
            assert_eq!(
                extract_entry(&packets, layer_idx, unused_pos),
                [0x00, 0x00, 0x00, 0x00],
                "unused slot {unused_pos} must be zero"
            );
        }

        // All 69 physical keys must carry verified ABNT2 factory defaults on BOTH layers
        for meta in &PHYSICAL_KEYS {
            let expected = match meta.factory_hid_usage {
                Some(dec) => [0x00, dec, 0x00, 0x00],
                None => [0x01, 0x00, 0x00, 0x00], // physical Fn key
            };
            assert_eq!(
                extract_entry(&packets, layer_idx, meta.pos),
                expected,
                "factory default mismatch for {} (pos {}) on layer 0x{expected_layer_byte:02X}",
                meta.slug,
                meta.pos
            );
        }

        // Explicit spot checks for live-verified ABNT2 usages
        assert_eq!(
            extract_entry(&packets, layer_idx, PhysicalKey::RightBracket.pos()),
            [0x00, 0x32, 0x00, 0x00]
        );
        assert_eq!(
            extract_entry(&packets, layer_idx, PhysicalKey::Slash.pos()),
            [0x00, 0x87, 0x00, 0x00]
        );
        assert_eq!(
            extract_entry(&packets, layer_idx, PhysicalKey::Fn.pos()),
            [0x01, 0x00, 0x00, 0x00]
        );
    }

    assert_eq!(9 * 14 + 6, MATRIX_SLOTS);
}

#[test]
fn all_eight_key_binding_categories_match_verified_0x18_wire_goldens() {
    let mut layers = ProfileLayers::default();
    let macro_id = Uuid::new_v4();

    // 1. Standard key (W -> F13 0x68)
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::W,
            KeyBinding::standard(0x68).unwrap(),
        )
        .unwrap();
    // 2. 1-mod Combo (E -> LShift + F14 0x69)
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::E,
            KeyBinding::combo(ComboModifiers::one(HidModifier::LeftShift), 0x69).unwrap(),
        )
        .unwrap();
    // 3. 2-mod Combo (R -> LCtrl + LShift + F15 0x6A; passed reversed to verify mod1 < mod2 normalization)
    let mods_two = ComboModifiers::two(HidModifier::LeftShift, HidModifier::LeftCtrl).unwrap();
    assert_eq!(mods_two.first(), HidModifier::LeftCtrl);
    assert_eq!(mods_two.second(), Some(HidModifier::LeftShift));
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::R,
            KeyBinding::combo(mods_two, 0x6A).unwrap(),
        )
        .unwrap();
    // 4. Fn (CapsLk -> Fn)
    layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    // 5. Media (T -> Play/Pause 0x13)
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::T,
            KeyBinding::Media {
                action: MediaAction::PlayPause,
            },
        )
        .unwrap();
    // 6. Mouse Button & Wheel (Y -> MiddleClick, U -> WheelUp, I -> WheelDown)
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::Y,
            KeyBinding::Mouse {
                action: MouseAction::MiddleClick,
            },
        )
        .unwrap();
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::U,
            KeyBinding::Mouse {
                action: MouseAction::WheelUp,
            },
        )
        .unwrap();
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::I,
            KeyBinding::Mouse {
                action: MouseAction::WheelDown,
            },
        )
        .unwrap();
    // 7. Macro Trigger (O -> Macro slot 0; FN+L -> Macro slot 1)
    layers
        .set_binding(Layer::Base, PhysicalKey::O, KeyBinding::Macro { macro_id })
        .unwrap();
    layers
        .set_binding(Layer::Fn, PhysicalKey::L, KeyBinding::Macro { macro_id })
        .unwrap();
    // 8. Disabled (Backspace -> Disabled)
    layers
        .set_binding(Layer::Base, PhysicalKey::Backspace, KeyBinding::Disabled)
        .unwrap();
    // Custom FN layer binding on editable key (FN+W -> Play/Pause)
    layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Media {
                action: MediaAction::PlayPause,
            },
        )
        .unwrap();

    let packets = encode_layer_bindings(&layers).unwrap();

    // Base layer checks
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::W.pos()),
        [0x00, 0x68, 0x00, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::E.pos()),
        [0x13, 0xE1, 0x69, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::R.pos()),
        [0x13, 0xE0, 0xE1, 0x6A]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::CapsLock.pos()),
        [0x01, 0x00, 0x00, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::T.pos()),
        [0x07, 0x13, 0x00, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::Y.pos()),
        [0x12, 0x00, 0x04, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::U.pos()),
        [0x12, 0x01, 0x01, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::I.pos()),
        [0x12, 0x01, 0xFF, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::O.pos()),
        [0x10, 0x12, 0x00, 0x00] // O factory dec = 0x12, slot 0
    );
    assert_eq!(
        extract_entry(&packets, 0, PhysicalKey::Backspace.pos()),
        [0x00, 0x00, 0x00, 0x00]
    );

    // FN layer checks (packets 10..20)
    assert_eq!(
        extract_entry(&packets, LAYER_PACKETS_PER_LAYER, PhysicalKey::W.pos()),
        [0x07, 0x13, 0x00, 0x00]
    );
    assert_eq!(
        extract_entry(&packets, LAYER_PACKETS_PER_LAYER, PhysicalKey::L.pos()),
        [0x10, 0x0F, 0x01, 0x00] // L factory dec = 0x0F, slot 1
    );
    // Unbound key on FN layer retains its verified ABNT2 default
    assert_eq!(
        extract_entry(&packets, LAYER_PACKETS_PER_LAYER, PhysicalKey::Slash.pos()),
        [0x00, 0x87, 0x00, 0x00]
    );
}

#[test]
fn all_15_witmod_media_actions_and_7_mouse_actions_encode_verified_wire_bytes() {
    assert_eq!(MediaAction::ALL.len(), 15);
    let expected_codes: [u8; 15] = [
        0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x20, 0x23, 0x30, 0x32, 0x34, 0x38, 0x39,
    ];
    for (&action, &code) in MediaAction::ALL.iter().zip(expected_codes.iter()) {
        assert_eq!(action.witmod_code(), code);
    }

    assert_eq!(MouseAction::ALL.len(), 7);
    assert_eq!(
        MouseAction::LeftClick.wire_entry(),
        [0x12, 0x00, 0x01, 0x00]
    );
    assert_eq!(
        MouseAction::RightClick.wire_entry(),
        [0x12, 0x00, 0x02, 0x00]
    );
    assert_eq!(
        MouseAction::MiddleClick.wire_entry(),
        [0x12, 0x00, 0x04, 0x00]
    );
    assert_eq!(MouseAction::Back.wire_entry(), [0x12, 0x00, 0x08, 0x00]);
    assert_eq!(MouseAction::Forward.wire_entry(), [0x12, 0x00, 0x10, 0x00]);
    assert_eq!(MouseAction::WheelUp.wire_entry(), [0x12, 0x01, 0x01, 0x00]);
    assert_eq!(
        MouseAction::WheelDown.wire_entry(),
        [0x12, 0x01, 0xFF, 0x00]
    );
}

#[test]
fn domain_enforces_combo_cap_fn_layer_rules_34_reserved_lockouts_and_macro_budget() {
    // 0, 3+, and duplicate modifiers rejected
    assert_eq!(
        ComboModifiers::from_modifiers(&[]),
        Err(KeyBindingError::EmptyComboModifiers)
    );
    assert_eq!(
        ComboModifiers::from_modifiers(&[
            HidModifier::LeftCtrl,
            HidModifier::LeftShift,
            HidModifier::LeftAlt
        ]),
        Err(KeyBindingError::TooManyModifiers { count: 3 })
    );
    assert_eq!(
        ComboModifiers::two(HidModifier::LeftCtrl, HidModifier::LeftCtrl),
        Err(KeyBindingError::DuplicateModifier(HidModifier::LeftCtrl))
    );
    // Deserializing unsorted combo modifiers or invalid layer bindings is rejected
    assert!(serde_json::from_str::<ComboModifiers>(r#"["left_shift", "left_ctrl"]"#).is_err());
    assert!(
        serde_json::from_str::<ProfileLayers>(r#"{"base": {}, "fn": {"w": {"kind": "fn"}}}"#)
            .is_err()
    );
    assert!(
        serde_json::from_str::<ProfileLayers>(
            r#"{"base": {}, "fn": {"num_1": {"kind": "disabled"}}}"#
        )
        .is_err()
    );
    assert!(
        serde_json::from_str::<ProfileLayers>(
            r#"{"base": {"w": {"kind": "standard", "usage": 0}}, "fn": {}}"#
        )
        .is_err()
    );
    // Explicit default entries in JSON are stripped to keep sparse maps clean
    let parsed: ProfileLayers =
        serde_json::from_str(r#"{"base": {"tab": {"kind": "default"}}, "fn": {}}"#).unwrap();
    assert!(parsed.base.is_empty());

    let mut layers = ProfileLayers::default();

    // Fn disallowed on FN Layer even for editable keys
    assert_eq!(
        layers.set_binding(Layer::Fn, PhysicalKey::CapsLock, KeyBinding::Fn),
        Err(KeyBindingError::FnDisallowedOnFnLayer)
    );

    // All 34 firmware-reserved keys reject edits on FN Layer
    let mut reserved_count = 0;
    for meta in &PHYSICAL_KEYS {
        if meta.factory_fn_reserved {
            reserved_count += 1;
            assert_eq!(
                layers.set_binding(Layer::Fn, meta.key, KeyBinding::Disabled),
                Err(KeyBindingError::ReservedFnKey(meta.key))
            );
        }
    }
    assert_eq!(reserved_count, RESERVED_FN_KEY_COUNT);

    // Zero-Fn Base Layer detection
    assert!(layers.has_base_fn_binding());
    layers
        .set_binding(Layer::Base, PhysicalKey::Fn, KeyBinding::Disabled)
        .unwrap();
    assert!(!layers.has_base_fn_binding());
    layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    assert!(layers.has_base_fn_binding());

    // Macro 10-slot budget enforcement (rebinding an already macro-bound key is allowed)
    let m1 = Uuid::new_v4();
    let m2 = Uuid::new_v4();
    let macro_keys = [
        PhysicalKey::W,
        PhysicalKey::E,
        PhysicalKey::R,
        PhysicalKey::T,
        PhysicalKey::Y,
        PhysicalKey::U,
        PhysicalKey::I,
        PhysicalKey::O,
        PhysicalKey::L,
        PhysicalKey::Z,
    ];
    for &key in &macro_keys {
        layers
            .set_binding(Layer::Base, key, KeyBinding::Macro { macro_id: m1 })
            .unwrap();
    }
    assert_eq!(layers.used_macro_slot_count(), MAX_MACRO_SLOTS);
    assert!(!layers.can_bind_macro(Layer::Base, PhysicalKey::X));
    assert!(layers.can_bind_macro(Layer::Base, PhysicalKey::W));

    assert_eq!(
        layers.set_binding(
            Layer::Base,
            PhysicalKey::X,
            KeyBinding::Macro { macro_id: m1 }
        ),
        Err(KeyBindingError::MacroSlotLimitReached {
            limit: MAX_MACRO_SLOTS
        })
    );
    // Rebinding already macro-bound key W to m2 succeeds
    layers
        .set_binding(
            Layer::Base,
            PhysicalKey::W,
            KeyBinding::Macro { macro_id: m2 },
        )
        .unwrap();
    assert_eq!(layers.used_macro_slot_count(), MAX_MACRO_SLOTS);
}

#[test]
fn sparse_layers_base_and_fn_persist_keyed_by_semantic_slugs_and_omit_defaults() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let mut profile: Profile = store.active_profile().clone();
    profile
        .layers
        .set_binding(Layer::Base, PhysicalKey::CapsLock, KeyBinding::Fn)
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::RightBracket,
            KeyBinding::combo(
                ComboModifiers::two(HidModifier::LeftCtrl, HidModifier::RightShift).unwrap(),
                0x06,
            )
            .unwrap(),
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::L,
            KeyBinding::Mouse {
                action: MouseAction::WheelUp,
            },
        )
        .unwrap();
    // Setting a key back to Default removes it from sparse map
    profile
        .layers
        .set_binding(Layer::Base, PhysicalKey::Tab, KeyBinding::Disabled)
        .unwrap();
    profile
        .layers
        .set_binding(Layer::Base, PhysicalKey::Tab, KeyBinding::Default)
        .unwrap();

    store.save_profile(&profile).unwrap();

    let profile_path = dir
        .path()
        .join("profiles")
        .join(format!("{}.json", profile.id));
    let json_text = fs::read_to_string(&profile_path).unwrap();
    let json: serde_json::Value = serde_json::from_str(&json_text).unwrap();

    let layers_obj = json.get("layers").expect("profile JSON has layers object");
    let base_obj = layers_obj
        .get("base")
        .and_then(|v| v.as_object())
        .expect("layers.base object");
    let fn_obj = layers_obj
        .get("fn")
        .and_then(|v| v.as_object())
        .expect("layers.fn object");

    assert_eq!(base_obj.len(), 2);
    assert!(base_obj.contains_key("caps_lock"));
    assert!(base_obj.contains_key("right_bracket"));
    assert!(!base_obj.contains_key("tab"));

    assert_eq!(fn_obj.len(), 1);
    assert!(fn_obj.contains_key("l"));

    // Roundtrip reopen
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert_eq!(reopened.active_profile(), &profile);
}

#[test]
fn hid_key_catalog_covers_abnt2_f24_numpad_navigation_and_search() {
    assert!(HID_KEY_CATALOG.len() >= 95);
    assert_eq!(hid_key_info(0x32).unwrap().short_label, "]");
    assert_eq!(hid_key_info(0x87).unwrap().short_label, "/");
    assert_eq!(hid_key_info(0x73).unwrap().short_label, "F24");
    assert_eq!(hid_key_info(0xE0).unwrap().short_label, "LCtrl");

    let results = search_hid_keys("f13");
    assert!(results.iter().any(|k| k.usage == 0x68));
    let cedilla = search_hid_keys("cedilha");
    assert!(cedilla.iter().any(|k| k.usage == 0x33));
    let cedilla_lower = search_hid_keys("ç");
    assert!(cedilla_lower.iter().any(|k| k.usage == 0x33));
}
