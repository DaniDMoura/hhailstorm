use std::fs;

use openhailstorm_core::domain::{
    KeyBinding, Layer, MAX_MACRO_DELAY_MS, MAX_MACRO_EVENTS, MAX_MACRO_SLOTS, Macro, MacroError,
    MacroEvent, MacroInput, MacroLibrary, MacroMouseButton, PlaybackMode, Profile,
};
use openhailstorm_core::matrix::PhysicalKey;
use openhailstorm_core::protocol::{
    MACRO_PACKETS_PER_SLOT, Opcode, encode_macro_clear_slot, encode_macro_slot, pack_profile_macros,
};
use openhailstorm_core::storage::{ProfileStore, StorageWarning};
use tempfile::TempDir;
use uuid::Uuid;

fn sample_events() -> Vec<MacroEvent> {
    vec![
        MacroEvent::key(0x04, true, 300),   // A down, 300 ms
        MacroEvent::key(0x04, false, 1000), // A up, 1000 ms
        MacroEvent::mouse(MacroMouseButton::Left, true, 20),
        MacroEvent::mouse(MacroMouseButton::Left, false, 0),
    ]
}

fn sample_macro(name: &str, mode: PlaybackMode, events: Vec<MacroEvent>) -> Macro {
    Macro {
        id: Uuid::new_v4(),
        name: name.to_string(),
        playback_mode: mode,
        events,
    }
}

#[test]
fn macro_0x19_golden_encodes_plain_be_delays_all_four_modes_and_mouse_buttons() {
    // Verify plain u16 BE delays (300 ms = [0x01, 0x2C], 1000 ms = [0x03, 0xE8], NEVER BCD)
    // plus Left (0x01), Right (0x02), Middle (0x04) mouse down/up events.
    let m = sample_macro(
        "Golden",
        PlaybackMode::Repeat { count: 3 },
        vec![
            MacroEvent::key(0x04, true, 300),
            MacroEvent::key(0x04, false, 1000),
            MacroEvent::mouse(MacroMouseButton::Left, true, 250),
            MacroEvent::mouse(MacroMouseButton::Right, false, 9999),
            MacroEvent::mouse(MacroMouseButton::Middle, true, 0),
        ],
    );

    let pkts = encode_macro_slot(2, &m).expect("valid macro encodes");
    assert_eq!(pkts.len(), MACRO_PACKETS_PER_SLOT);

    // Check 6-byte headers across all 5 packets: LEN = 0x3A x 4, 0x18
    let expected_lens = [0x3Au8, 0x3A, 0x3A, 0x3A, 0x18];
    for (n, (pkt, &len)) in pkts.iter().zip(&expected_lens).enumerate() {
        assert_eq!(pkt.opcode(), Opcode::Macro);
        let b = pkt.as_bytes();
        assert_eq!(b[0], 0x01);
        assert_eq!(b[1], 0x19);
        assert_eq!(b[2], 2); // SLOT = 2
        assert_eq!(b[3], 0x00);
        assert_eq!(b[4], n as u8);
        assert_eq!(b[5], len);
    }

    // Reconstruct the 256-byte block from the 5 packets and verify trailing zeros on packet 4
    let mut block = [0u8; 256];
    block[0..58].copy_from_slice(&pkts[0].as_bytes()[6..64]);
    block[58..116].copy_from_slice(&pkts[1].as_bytes()[6..64]);
    block[116..174].copy_from_slice(&pkts[2].as_bytes()[6..64]);
    block[174..232].copy_from_slice(&pkts[3].as_bytes()[6..64]);
    block[232..256].copy_from_slice(&pkts[4].as_bytes()[6..30]);
    assert!(pkts[4].as_bytes()[30..64].iter().all(|&b| b == 0));

    // 8-byte header: [0x00, mode_0_based, 0x00, events*4, 0x00, repeat, 0x00, 0x00]
    assert_eq!(&block[0..8], &[0x00, 0x01, 0x00, 20, 0x00, 3, 0x00, 0x00]);

    // Event 0: Key A (0x04) Down (0x10), 300 ms -> [0x01, 0x2C] (NOT BCD [0x03, 0x00])
    assert_eq!(&block[8..12], &[0x04, 0x10, 0x01, 0x2C]);
    // Event 1: Key A (0x04) Up (0x00), 1000 ms -> [0x03, 0xE8] (NOT BCD [0x10, 0x00])
    assert_eq!(&block[12..16], &[0x04, 0x00, 0x03, 0xE8]);
    // Event 2: Mouse Left (0x01) Down (0x11), 250 ms -> [0x00, 0xFA]
    assert_eq!(&block[16..20], &[0x01, 0x11, 0x00, 0xFA]);
    // Event 3: Mouse Right (0x02) Up (0x01), 9999 ms -> [0x27, 0x0F]
    assert_eq!(&block[20..24], &[0x02, 0x01, 0x27, 0x0F]);
    // Event 4: Mouse Middle (0x04) Down (0x11), 0 ms -> [0x00, 0x00]
    assert_eq!(&block[24..28], &[0x04, 0x11, 0x00, 0x00]);
    // Unused event bytes remain zero
    assert!(block[28..256].iter().all(|&b| b == 0));

    // Verify remaining 3 Playback Modes: PlayOnce, Toggle, WhileHeld
    let mode_cases = [
        (PlaybackMode::PlayOnce, 0x00u8, 1u8),
        (PlaybackMode::Repeat { count: 255 }, 0x01, 255),
        (PlaybackMode::Toggle, 0x02, 1),
        (PlaybackMode::WhileHeld, 0x03, 1),
    ];
    for (mode, expected_mode_byte, expected_repeat) in mode_cases {
        let m_case = sample_macro("Mode", mode, vec![MacroEvent::key(0x04, true, 0)]);
        let p = encode_macro_slot(0, &m_case).unwrap();
        let hdr = &p[0].as_bytes()[6..14];
        assert_eq!(hdr[1], expected_mode_byte);
        assert_eq!(hdr[3], 4);
        assert_eq!(hdr[5], expected_repeat);
    }
}

#[test]
fn macro_0x19_encodes_max_62_events_spanning_packet_4_and_clamps_delays() {
    let mut events: Vec<MacroEvent> = (0..MAX_MACRO_EVENTS)
        .map(|i| MacroEvent::key(0x04 + (i % 26) as u8, i % 2 == 0, 15_000))
        .collect();
    // Ensure direct struct field > MAX_MACRO_DELAY_MS is also clamped on encode
    events[61].delay_ms = 65_535;

    let m = sample_macro("Max62", PlaybackMode::PlayOnce, events);
    let pkts = encode_macro_slot(9, &m).expect("62 events valid");

    // Header byte 3 = 62 * 4 = 248 (0xF8)
    assert_eq!(pkts[0].as_bytes()[6 + 3], 0xF8);

    // Event 61 sits at block offset 8 + 61*4 = 252..256 -> packet 4 offset 6 + (252 - 232) = 26..30
    let last_event_bytes = &pkts[4].as_bytes()[26..30];
    assert_eq!(last_event_bytes[2..4], MAX_MACRO_DELAY_MS.to_be_bytes());
    assert!(pkts[4].as_bytes()[30..64].iter().all(|&b| b == 0));
}

#[test]
fn macro_validation_and_deserialize_enforce_event_bounds_usage_and_repeat_invariants() {
    // 0 events rejected
    let empty = sample_macro("Empty", PlaybackMode::PlayOnce, vec![]);
    assert_eq!(encode_macro_slot(0, &empty), Err(MacroError::EmptyEvents));

    // 63 events rejected
    let too_many = sample_macro(
        "TooMany",
        PlaybackMode::PlayOnce,
        vec![MacroEvent::key(0x04, true, 0); MAX_MACRO_EVENTS + 1],
    );
    assert_eq!(
        encode_macro_slot(0, &too_many),
        Err(MacroError::TooManyEvents { count: 63 })
    );

    // Usage 0 rejected
    let zero_usage = sample_macro(
        "ZeroUsage",
        PlaybackMode::PlayOnce,
        vec![MacroEvent {
            input: MacroInput::Key { usage: 0 },
            pressed: true,
            delay_ms: 0,
        }],
    );
    assert_eq!(
        encode_macro_slot(0, &zero_usage),
        Err(MacroError::InvalidKeyUsage(0))
    );

    // Repeat count < 2 rejected
    let bad_repeat = sample_macro(
        "BadRepeat",
        PlaybackMode::Repeat { count: 1 },
        vec![MacroEvent::key(0x04, true, 0)],
    );
    assert_eq!(
        encode_macro_slot(0, &bad_repeat),
        Err(MacroError::InvalidRepeatCount(1))
    );

    // Slot >= 10 rejected
    let valid = sample_macro("Valid", PlaybackMode::PlayOnce, sample_events());
    assert_eq!(
        encode_macro_slot(10, &valid),
        Err(MacroError::SlotOutOfRange(10))
    );
    assert_eq!(
        encode_macro_clear_slot(10),
        Err(MacroError::SlotOutOfRange(10))
    );

    // Boundary Deserialize checks (CODING_STANDARDS Rule 7)
    let clamped_ev: MacroEvent = serde_json::from_str(
        r#"{"input":{"kind":"key","usage":4},"pressed":true,"delay_ms":12345}"#,
    )
    .expect("delay clamps on deserialize");
    assert_eq!(clamped_ev.delay_ms, MAX_MACRO_DELAY_MS);

    assert!(
        serde_json::from_str::<PlaybackMode>(r#"{"kind":"repeat","count":1}"#).is_err(),
        "repeat count < 2 must fail Deserialize"
    );
    assert!(
        serde_json::from_str::<MacroInput>(r#"{"kind":"key","usage":0}"#).is_err(),
        "usage 0 must fail Deserialize"
    );
    assert!(
        serde_json::from_str::<MacroInput>(r#"{"kind":"mouse","button":"back"}"#).is_err(),
        "non-L/R/M mouse buttons must fail Deserialize"
    );
}

#[test]
fn pack_profile_macros_orders_base_then_fn_and_clears_unused_slots() {
    let m1 = sample_macro(
        "First",
        PlaybackMode::PlayOnce,
        vec![MacroEvent::key(0x04, true, 10)],
    );
    let m2 = sample_macro(
        "Second",
        PlaybackMode::Toggle,
        vec![MacroEvent::key(0x05, true, 20)],
    );

    let mut library = MacroLibrary::default();
    library.insert(m1.clone());
    library.insert(m2.clone());

    let mut profile = Profile::factory_default("Macros");
    // Bind on FN Layer (W, pos 46) and Base Layer (PgUp pos 82, and A pos 68)
    profile
        .layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro { macro_id: m2.id },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro { macro_id: m1.id },
        )
        .unwrap();
    profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::A,
            KeyBinding::Macro { macro_id: m2.id },
        )
        .unwrap();

    let packed = pack_profile_macros(&profile.layers, &library).expect("packs 3 slots");
    assert_eq!(packed.used_slots(), 3);
    assert_eq!(packed.active_slots.len(), 3);
    assert_eq!(packed.clear_slots.len(), MAX_MACRO_SLOTS - 3);

    // Deterministic order: Base A (pos 68) -> slot 0 (m2), Base PgUp (pos 82) -> slot 1 (m1), FN W (pos 46) -> slot 2 (m2)
    assert_eq!(packed.active_slots[0].slot, 0);
    assert_eq!(packed.active_slots[0].layer, Layer::Base);
    assert_eq!(packed.active_slots[0].key, PhysicalKey::A);
    assert_eq!(packed.active_slots[0].macro_id, m2.id);
    assert_eq!(packed.active_slots[0].packets[0].as_bytes()[2], 0);

    assert_eq!(packed.active_slots[1].slot, 1);
    assert_eq!(packed.active_slots[1].layer, Layer::Base);
    assert_eq!(packed.active_slots[1].key, PhysicalKey::PgUp);
    assert_eq!(packed.active_slots[1].macro_id, m1.id);
    assert_eq!(packed.active_slots[1].packets[0].as_bytes()[2], 1);

    assert_eq!(packed.active_slots[2].slot, 2);
    assert_eq!(packed.active_slots[2].layer, Layer::Fn);
    assert_eq!(packed.active_slots[2].key, PhysicalKey::W);
    assert_eq!(packed.active_slots[2].macro_id, m2.id);
    assert_eq!(packed.active_slots[2].packets[0].as_bytes()[2], 2);

    // Unused clear slots cover slots 3..10 with all-zero payloads
    for (idx, clear_pkts) in packed.clear_slots.iter().enumerate() {
        let expected_slot = (3 + idx) as u8;
        let expected_lens = [0x3Au8, 0x3A, 0x3A, 0x3A, 0x18];
        for (n, (pkt, &len)) in clear_pkts.iter().zip(&expected_lens).enumerate() {
            let b = pkt.as_bytes();
            assert_eq!(b[0], 0x01);
            assert_eq!(b[1], 0x19);
            assert_eq!(b[2], expected_slot);
            assert_eq!(b[4], n as u8);
            assert_eq!(b[5], len);
            assert!(b[6..64].iter().all(|&byte| byte == 0));
        }
    }

    // Missing referenced Macro fails pack_profile_macros explicitly
    let missing_id = Uuid::new_v4();
    let mut missing_profile = Profile::factory_default("MissingRef");
    missing_profile
        .layers
        .set_binding(
            Layer::Base,
            PhysicalKey::Esc,
            KeyBinding::Macro {
                macro_id: missing_id,
            },
        )
        .unwrap();
    assert_eq!(
        pack_profile_macros(&missing_profile.layers, &library),
        Err(MacroError::MissingMacro {
            macro_id: missing_id
        })
    );

    // >10 Macro bindings fails pack_profile_macros with TooManyMacroSlots
    let mut overflow_profile = Profile::factory_default("Overflow");
    let keys = [
        PhysicalKey::Q,
        PhysicalKey::W,
        PhysicalKey::E,
        PhysicalKey::R,
        PhysicalKey::T,
        PhysicalKey::Y,
        PhysicalKey::U,
        PhysicalKey::I,
        PhysicalKey::O,
        PhysicalKey::P,
        PhysicalKey::A,
    ];
    for key in keys {
        overflow_profile
            .layers
            .base
            .0
            .insert(key, KeyBinding::Macro { macro_id: m1.id });
    }
    assert_eq!(
        pack_profile_macros(&overflow_profile.layers, &library),
        Err(MacroError::TooManyMacroSlots { count: 11 })
    );
}

#[test]
fn macros_json_persists_keyed_by_uuid_and_delete_atomically_reverts_affected_profiles() {
    let dir = TempDir::new().unwrap();
    let mut store = ProfileStore::open(dir.path()).unwrap();

    let macro_a = sample_macro("Combo A", PlaybackMode::PlayOnce, sample_events());
    let macro_b = sample_macro(
        "Hold B",
        PlaybackMode::WhileHeld,
        vec![
            MacroEvent::key(0x05, true, 25),
            MacroEvent::key(0x05, false, 0),
        ],
    );
    store.save_macro(macro_a.clone()).unwrap();
    store.save_macro(macro_b.clone()).unwrap();

    // Verify macros.json is keyed by Macro UUID with schema_version: 1
    let raw_json = fs::read_to_string(dir.path().join("macros.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&raw_json).unwrap();
    assert_eq!(parsed["schema_version"], 1);
    assert!(parsed["macros"].is_object());
    assert_eq!(parsed["macros"][macro_a.id.to_string()]["name"], "Combo A");
    assert_eq!(parsed["macros"][macro_b.id.to_string()]["name"], "Hold B");

    // Bind macro_a in active profile AND a second profile; also bind macro_b on active profile
    let mut p1 = store.active_profile().clone();
    p1.layers
        .set_binding(
            Layer::Base,
            PhysicalKey::PgUp,
            KeyBinding::Macro {
                macro_id: macro_a.id,
            },
        )
        .unwrap();
    p1.layers
        .set_binding(
            Layer::Fn,
            PhysicalKey::W,
            KeyBinding::Macro {
                macro_id: macro_b.id,
            },
        )
        .unwrap();
    store.save_profile(&p1).unwrap();

    let mut p2 = Profile::factory_default("Gaming");
    p2.layers
        .set_binding(
            Layer::Base,
            PhysicalKey::CapsLock,
            KeyBinding::Macro {
                macro_id: macro_a.id,
            },
        )
        .unwrap();
    store.save_profile(&p2).unwrap();

    let affected = store.profiles_referencing_macro(macro_a.id);
    assert_eq!(affected.len(), 2);

    // Delete macro_a -> reverts PgUp on p1 and CapsLock on p2 to Default, leaves macro_b untouched
    let reverted_ids = store.delete_macro(macro_a.id).unwrap();
    assert_eq!(reverted_ids.len(), 2);
    assert!(store.macros().get(macro_a.id).is_none());
    assert!(store.macros().get(macro_b.id).is_some());

    // Reopen fresh from disk to confirm atomic persistence
    let reopened = ProfileStore::open(dir.path()).unwrap();
    assert!(reopened.macros().get(macro_a.id).is_none());
    assert_eq!(reopened.macros().get(macro_b.id), Some(&macro_b));

    let p1_reloaded = reopened.profiles().iter().find(|p| p.id == p1.id).unwrap();
    assert_eq!(
        p1_reloaded.layers.binding(Layer::Base, PhysicalKey::PgUp),
        KeyBinding::Default
    );
    assert_eq!(
        p1_reloaded.layers.binding(Layer::Fn, PhysicalKey::W),
        KeyBinding::Macro {
            macro_id: macro_b.id
        }
    );

    let p2_reloaded = reopened.profiles().iter().find(|p| p.id == p2.id).unwrap();
    assert_eq!(
        p2_reloaded
            .layers
            .binding(Layer::Base, PhysicalKey::CapsLock),
        KeyBinding::Default
    );

    // Malformed macros.json (0 events) is rejected at load time, quarantined, and dangling refs repaired
    let bad_id = Uuid::new_v4();
    fs::write(
        dir.path().join("macros.json"),
        format!(
            r#"{{
                "schema_version": 1,
                "macros": {{
                    "{bad_id}": {{
                        "name": "Broken",
                        "playback_mode": {{"kind": "play_once"}},
                        "events": []
                    }}
                }}
            }}"#
        ),
    )
    .unwrap();
    let recovered = ProfileStore::open(dir.path()).unwrap();
    assert!(recovered.macros().is_empty());
    assert!(recovered.warnings().iter().any(|w| matches!(
        w,
        StorageWarning::QuarantinedCorruptFile { path, reason, .. }
            if path.ends_with("macros.json") && reason.contains("at least 1 Macro Event")
    )));
}
