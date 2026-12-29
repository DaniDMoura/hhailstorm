use openhailstorm_core::domain::{
    ColorMode, Draft, Lighting, LightingEffect, Locale, PRESET_COLORS, PerKeyMap, Profile,
    ProfileLayers, RgbColor,
};
use openhailstorm_core::matrix::{PHYSICAL_KEYS, PhysicalKey, UNUSED_SLOTS};
use openhailstorm_core::protocol::{
    Opcode, PER_KEY_PACKET_COUNT, REPORT_LEN, encode_effects_query, encode_factory_reset,
    encode_firmware_query, encode_layer_bindings, encode_lighting, encode_macro_clear_slot,
    encode_per_key_rgb, is_macro_ack, parse_effects_reply, parse_firmware_reply,
};

#[test]
fn opcode_allowlist_accepts_only_six_verified_wire_opcodes() {
    let allowed = [0x07, 0x09, 0x0A, 0x0D, 0x18, 0x19];
    for byte in 0u8..=255 {
        let expected = allowed.contains(&byte);
        assert_eq!(
            Opcode::from_wire_byte(byte).is_some(),
            expected,
            "unexpected allowlist result for opcode 0x{byte:02X}"
        );
    }

    // Explicitly check documented MCU-hanging / unverified opcodes
    for forbidden in [0x02, 0x08, 0x0F, 0x14, 0x17, 0x21, 0x46, 0x47] {
        assert_eq!(Opcode::from_wire_byte(forbidden), None);
    }
}

#[test]
fn query_packets_match_64_byte_goldens() {
    let mut expected_fw = [0u8; REPORT_LEN];
    expected_fw[0] = 0x01;
    expected_fw[1] = 0x0D;
    let fw = encode_firmware_query();
    assert_eq!(fw.opcode(), Opcode::FirmwareQuery);
    assert_eq!(fw.as_bytes(), &expected_fw);

    let mut expected_fx = [0u8; REPORT_LEN];
    expected_fx[0] = 0x01;
    expected_fx[1] = 0x0A;
    let fx = encode_effects_query();
    assert_eq!(fx.opcode(), Opcode::EffectsQuery);
    assert_eq!(fx.as_bytes(), &expected_fx);
}

#[test]
fn lighting_0x07_wave_rainbow_matches_golden() {
    let lighting = Lighting {
        effect: LightingEffect::Wave,
        brightness: 3,
        speed: 2,
        color_mode: ColorMode::Rainbow,
        color: RgbColor::new(0x38, 0xBD, 0xF8),
        per_key: Default::default(),
    };

    let report = encode_lighting(&lighting, 0x1234);
    assert_eq!(report.opcode(), Opcode::Lighting);

    let mut expected = [0u8; REPORT_LEN];
    expected[0] = 0x01; // Report ID
    expected[1] = 0x07; // Wire opcode
    expected[5] = 0x0E; // Payload length (14)
    expected[6] = 2; // Wave
    expected[7] = 3; // bright
    expected[8] = 2; // speed
    expected[9] = 0x38; // R
    expected[10] = 0xBD; // G
    expected[11] = 0xF8; // B
    expected[12] = 0x00; // dir always 0
    expected[13] = 0x00; // modeType
    expected[14] = 0x01; // on always 1
    expected[15] = 0x00; // update
    expected[16] = 0x01; // colourful = 1
    expected[62] = 0x12; // ms_hi
    expected[63] = 0x34; // ms_lo

    assert_eq!(report.as_bytes(), &expected);
}

#[test]
fn lighting_0x07_enforces_static_neon_custom_and_led_off_invariants() {
    // Static forces colourful = 0 even if color_mode is Rainbow
    let static_l = Lighting {
        effect: LightingEffect::Static,
        brightness: 4,
        speed: 4,
        color_mode: ColorMode::Rainbow,
        color: RgbColor::new(0xFF, 0x10, 0x20),
        per_key: Default::default(),
    };
    let bytes = encode_lighting(&static_l, 0xABCD).as_bytes().to_owned();
    assert_eq!(bytes[6], 0);
    assert_eq!(bytes[12], 0x00);
    assert_eq!(bytes[14], 0x01);
    assert_eq!(bytes[16], 0x00);
    assert_eq!(&bytes[62..64], &[0xAB, 0xCD]);

    // Neon (3) honors fixed RGB when color_mode is Fixed
    let neon_fixed = Lighting {
        effect: LightingEffect::Neon,
        brightness: 4,
        speed: 1,
        color_mode: ColorMode::Fixed,
        color: RgbColor::new(0xFF, 0x00, 0x00),
        per_key: Default::default(),
    };
    let bytes = encode_lighting(&neon_fixed, 0x0042).as_bytes().to_owned();
    assert_eq!(bytes[6], 3);
    assert_eq!(&bytes[9..12], &[0xFF, 0x00, 0x00]);
    assert_eq!(bytes[16], 0x00);

    // LEDs Off uses bright = 0 with on = 1
    let off = Lighting {
        effect: LightingEffect::Breath,
        brightness: 0,
        speed: 2,
        color_mode: ColorMode::Fixed,
        color: PRESET_COLORS[0],
        per_key: Default::default(),
    };
    let bytes = encode_lighting(&off, 0x0001).as_bytes().to_owned();
    assert_eq!(bytes[7], 0);
    assert_eq!(bytes[14], 1);

    // Custom (10) forces colourful = 0 and ms = 0x0000
    let custom = Lighting {
        effect: LightingEffect::Custom,
        brightness: 99, // clamped to 4
        speed: 99,      // clamped to 4
        color_mode: ColorMode::Rainbow,
        color: RgbColor::new(0xAA, 0xBB, 0xCC),
        per_key: Default::default(),
    };
    let bytes = encode_lighting(&custom, 0xFFFF).as_bytes().to_owned();
    assert_eq!(bytes[6], 10);
    assert_eq!(bytes[7], 4);
    assert_eq!(bytes[8], 4);
    assert_eq!(bytes[16], 0);
    assert_eq!(&bytes[62..64], &[0x00, 0x00]);
}

#[test]
fn parse_firmware_and_effects_replies_from_live_captured_payloads() {
    let mut fw_reply = [0u8; REPORT_LEN];
    fw_reply[0] = 0x01;
    fw_reply[1] = 0x0D;
    let csv = b"WM32W5152,01,KB,EZ,MK69_JLRGB,1.04";
    fw_reply[6..6 + csv.len()].copy_from_slice(csv);

    let info = parse_firmware_reply(&fw_reply).expect("valid 0x0D reply");
    assert_eq!(info.raw_csv, "WM32W5152,01,KB,EZ,MK69_JLRGB,1.04");
    assert_eq!(info.model, "WM32W5152");
    assert_eq!(info.version.as_deref(), Some("1.04"));

    // Wrong opcode rejected
    fw_reply[1] = 0x0A;
    assert!(parse_firmware_reply(&fw_reply).is_none());

    // Live 0x0A reply: 14 effects + 0xA5, 0x5A sentinels + speed=4, bright=4
    let mut fx_reply = [0u8; REPORT_LEN];
    fx_reply[0] = 0x01;
    fx_reply[1] = 0x0A;
    let payload = [
        2, 1, 3, 9, 4, 0, 14, 15, 6, 7, 11, 12, 16, 8, 0xA5, 0x5A, 4, 4,
    ];
    fx_reply[6..6 + payload.len()].copy_from_slice(&payload);

    let caps = parse_effects_reply(&fx_reply).expect("valid 0x0A reply");
    assert_eq!(caps.effects.len(), 14);
    assert_eq!(caps.speed_steps, 4);
    assert_eq!(caps.bright_steps, 4);
    assert!(caps.effects.contains(&LightingEffect::Wave));
    assert!(caps.effects.contains(&LightingEffect::Neon));
    assert!(!caps.effects.contains(&LightingEffect::Custom));

    // Zero step counts fall back to 5 per protocol spec
    let mut fx_zero = [0u8; REPORT_LEN];
    fx_zero[0] = 0x01;
    fx_zero[1] = 0x0A;
    fx_zero[6..10].copy_from_slice(&[2, 0xA5, 0, 0]);
    let caps_zero = parse_effects_reply(&fx_zero).expect("valid 0x0A fallback");
    assert_eq!(caps_zero.speed_steps, 5);
    assert_eq!(caps_zero.bright_steps, 5);

    // Sentinel-less / all-zero 0x0A reply must be rejected (not parsed as 58 Static entries)
    let mut fx_no_sentinel = [0u8; REPORT_LEN];
    fx_no_sentinel[0] = 0x01;
    fx_no_sentinel[1] = 0x0A;
    assert!(parse_effects_reply(&fx_no_sentinel).is_none());

    // Multi-byte UTF-8 6-byte string must return None without panicking
    assert_eq!(RgbColor::from_hex("#🚀ab"), None);
    assert_eq!(RgbColor::from_hex("🚀ab"), None);
}

#[test]
fn draft_led_power_toggle_preserves_prior_nonzero_brightness() {
    let mut draft = Draft::new(Profile::factory_default("Padrão"));
    assert_eq!(draft.working().lighting.brightness, 3);
    assert!(!draft.is_dirty());

    draft.set_brightness(4);
    assert_eq!(draft.working().lighting.brightness, 4);
    assert!(draft.is_dirty());

    draft.set_led_power(false);
    assert_eq!(draft.working().lighting.brightness, 0);
    assert!(!draft.working().lighting.is_led_on());

    draft.set_led_power(true);
    assert_eq!(draft.working().lighting.brightness, 4);
    assert!(draft.working().lighting.is_led_on());

    draft.discard();
    assert!(!draft.is_dirty());
    assert_eq!(draft.working().lighting.brightness, 3);
}

#[test]
fn locale_env_detection_follows_lc_all_lc_messages_lang_precedence() {
    assert_eq!(
        Locale::detect_from_vars(Some("pt_BR.UTF-8"), Some("en_US.UTF-8"), Some("C")),
        Locale::PtBr
    );
    assert_eq!(
        Locale::detect_from_vars(Some(""), Some("pt_PT.UTF-8"), Some("en_US.UTF-8")),
        Locale::PtBr
    );
    assert_eq!(
        Locale::detect_from_vars(None, None, Some("en_US.UTF-8")),
        Locale::EnUs
    );
    assert_eq!(Locale::detect_from_vars(None, None, None), Locale::EnUs);
}

#[test]
fn all_15_lighting_effects_have_expected_wire_ids_and_capabilities() {
    assert_eq!(LightingEffect::ALL.len(), 15);
    for effect in LightingEffect::ALL {
        assert_eq!(LightingEffect::from_wire_id(effect.wire_id()), Some(effect));
    }
    assert!(!LightingEffect::Static.supports_color_mode());
    assert!(!LightingEffect::Static.supports_speed());
    assert!(LightingEffect::Static.supports_fixed_color());

    assert!(!LightingEffect::Custom.supports_color_mode());
    assert!(!LightingEffect::Custom.supports_speed());
    assert!(!LightingEffect::Custom.supports_fixed_color());

    assert!(LightingEffect::Neon.supports_color_mode());
    assert!(LightingEffect::Neon.supports_speed());
    assert!(LightingEffect::Neon.supports_fixed_color());
}

#[test]
fn per_key_0x09_encodes_eight_packets_with_iso_enter_and_63_zeroed_unused_slots() {
    let mut map = PerKeyMap::default();
    map.set(PhysicalKey::Esc, RgbColor::new(0x11, 0x22, 0x33)); // pos 22 -> n=1, slot 4, bytes 18..21
    map.set(PhysicalKey::Enter, RgbColor::new(0xAA, 0xBB, 0xCC)); // (3,14) pos 80 -> n=4, slot 8, bytes 30..33
    map.set(PhysicalKey::Right, RgbColor::new(0xFE, 0xDC, 0xBA)); // pos 126 -> n=7, slot 0, bytes 6..9
    map.set(PhysicalKey::Space, RgbColor::BLACK); // black omitted

    assert_eq!(map.lit_count(), 3);
    assert_eq!(map.get(PhysicalKey::Space), None);
    assert_eq!(map.color_or_black(PhysicalKey::Space), RgbColor::BLACK);

    let packets = encode_per_key_rgb(&map);
    assert_eq!(packets.len(), PER_KEY_PACKET_COUNT);
    assert_eq!(PER_KEY_PACKET_COUNT, 8);

    for (n, report) in packets.iter().enumerate() {
        assert_eq!(report.opcode(), Opcode::PerKeyRgb);
        let b = report.as_bytes();
        let expected_len: usize = if n < 7 { 54 } else { 18 };
        assert_eq!(b[0], 0x01);
        assert_eq!(b[1], 0x09);
        assert_eq!(b[2], 0x00); // slot = 0
        assert_eq!(b[3], 0x00);
        assert_eq!(b[4], n as u8);
        assert_eq!(b[5], expected_len as u8);
        assert!(
            b[6 + expected_len..].iter().all(|&v| v == 0),
            "trailing bytes must be zero in packet {n}"
        );
    }

    assert_eq!(&packets[1].as_bytes()[18..21], &[0x11, 0x22, 0x33]);
    assert_eq!(&packets[4].as_bytes()[30..33], &[0xAA, 0xBB, 0xCC]);
    assert_eq!(&packets[7].as_bytes()[6..9], &[0xFE, 0xDC, 0xBA]);

    // Fill all 69 Physical Keys and verify all 63 unused matrix slots remain strictly [0, 0, 0]
    let mut full = PerKeyMap::default();
    full.fill_all(RgbColor::new(0xFF, 0x80, 0x40));
    assert_eq!(full.lit_count(), PHYSICAL_KEYS.len());

    let full_packets = encode_per_key_rgb(&full);
    for &unused_pos in &UNUSED_SLOTS {
        let pkt = usize::from(unused_pos) / 18;
        let offset = 6 + (usize::from(unused_pos) % 18) * 3;
        assert_eq!(
            &full_packets[pkt].as_bytes()[offset..offset + 3],
            &[0, 0, 0],
            "unused matrix slot {unused_pos} must stay [0, 0, 0]"
        );
    }
    for meta in &PHYSICAL_KEYS {
        let pkt = usize::from(meta.pos) / 18;
        let offset = 6 + (usize::from(meta.pos) % 18) * 3;
        assert_eq!(
            &full_packets[pkt].as_bytes()[offset..offset + 3],
            &[0xFF, 0x80, 0x40],
            "mapped physical key {} (pos {}) must carry fill RGB",
            meta.slug,
            meta.pos
        );
    }
}

#[test]
fn factory_reset_encodes_wave_lighting_20_layer_packets_and_50_macro_clears() {
    let reset = encode_factory_reset(0xBEEF);

    // 1. Lighting packet: factory Wave, brightness 3, speed 2, Rainbow, #FFFFFF, ms = 0xBEEF
    assert_eq!(reset.lighting.opcode(), Opcode::Lighting);
    let p07 = reset.lighting.as_bytes();
    assert_eq!(p07[0], 0x01);
    assert_eq!(p07[1], 0x07);
    assert_eq!(p07[5], 0x0E);
    assert_eq!(p07[6], 2); // Wave
    assert_eq!(p07[7], 3); // bright
    assert_eq!(p07[8], 2); // speed
    assert_eq!(&p07[9..12], &[0xFF, 0xFF, 0xFF]);
    assert_eq!(p07[12], 0x00); // dir = 0
    assert_eq!(p07[14], 0x01); // on = 1
    assert_eq!(p07[16], 0x01); // colourful = 1
    assert_eq!(&p07[62..64], &[0xBE, 0xEF]);

    // 2. 20x 0x18 packets match encode_layer_bindings(&ProfileLayers::default())
    let factory_layers = encode_layer_bindings(&ProfileLayers::default()).expect("valid factory");
    assert_eq!(reset.layer_bindings, factory_layers);
    assert_eq!(reset.layer_bindings.len(), 20);

    for (layer_idx, expected_layer_byte) in [(0usize, 0x00u8), (1usize, 0x02u8)] {
        let slice = &reset.layer_bindings[layer_idx * 10..(layer_idx + 1) * 10];
        for (n, pkt) in slice.iter().enumerate() {
            assert_eq!(pkt.opcode(), Opcode::LayerBindings);
            let b = pkt.as_bytes();
            assert_eq!(b[0], 0x01);
            assert_eq!(b[1], 0x18);
            assert_eq!(b[2], expected_layer_byte);
            assert_eq!(b[3], 0x00);
            assert_eq!(b[4], n as u8);
            let expected_len = if n < 9 { 0x38 } else { 0x18 };
            assert_eq!(b[5], expected_len);
            let payload_end = 6 + expected_len as usize;
            assert!(
                b[payload_end..].iter().all(|&x| x == 0),
                "non-zero trailing bytes in 0x18 layer={expected_layer_byte} n={n}"
            );
        }

        // Spot-check verified ABNT2 factory usages & Fn entry
        assert_eq!(&slice[1].as_bytes()[38..42], &[0x00, 0x29, 0x00, 0x00]); // Esc (pos 22)
        assert_eq!(&slice[5].as_bytes()[42..46], &[0x00, 0x32, 0x00, 0x00]); // ']' (pos 79)
        assert_eq!(&slice[7].as_bytes()[10..14], &[0x00, 0x87, 0x00, 0x00]); // '/' (pos 99)
        assert_eq!(&slice[8].as_bytes()[42..46], &[0x01, 0x00, 0x00, 0x00]); // Fn (pos 121)
        assert_eq!(&slice[9].as_bytes()[6..10], &[0x00, 0x4F, 0x00, 0x00]); // Right (pos 126)

        for meta in &PHYSICAL_KEYS {
            let pkt_idx = (meta.pos as usize) / 14;
            let off = 6 + ((meta.pos as usize) % 14) * 4;
            let expected = match meta.factory_hid_usage {
                Some(usage) => [0x00, usage, 0x00, 0x00],
                None => [0x01, 0x00, 0x00, 0x00],
            };
            assert_eq!(
                &slice[pkt_idx].as_bytes()[off..off + 4],
                &expected,
                "mismatch for key {} at pos {}",
                meta.slug,
                meta.pos
            );
        }
        for &unused_pos in &UNUSED_SLOTS {
            let pkt_idx = (unused_pos as usize) / 14;
            let off = 6 + ((unused_pos as usize) % 14) * 4;
            assert_eq!(
                &slice[pkt_idx].as_bytes()[off..off + 4],
                &[0x00, 0x00, 0x00, 0x00],
                "unused slot {unused_pos} must be zero"
            );
        }
    }

    // 3. 50x 0x19 zero-clear packets across slots 0..=9 (5 packets per slot)
    assert_eq!(reset.macro_clears.len(), 50);
    for slot in 0u8..10 {
        let slot_pkts = encode_macro_clear_slot(slot).expect("valid slot");
        let base = (slot as usize) * 5;
        assert_eq!(&reset.macro_clears[base..base + 5], &slot_pkts[..]);

        for (n, pkt) in slot_pkts.iter().enumerate() {
            assert_eq!(pkt.opcode(), Opcode::Macro);
            let b = pkt.as_bytes();
            assert_eq!(b[0], 0x01);
            assert_eq!(b[1], 0x19);
            assert_eq!(b[2], slot);
            assert_eq!(b[3], 0x00);
            assert_eq!(b[4], n as u8);
            assert_eq!(b[5], if n < 4 { 0x3A } else { 0x18 });
            assert!(
                b[6..].iter().all(|&x| x == 0),
                "macro clear payload must be all zeros (slot={slot}, n={n})"
            );
        }
    }
}

#[test]
fn macro_ack_matches_only_opcode_0x19_at_byte_1() {
    let mut ack = [0u8; REPORT_LEN];
    ack[0] = 0x01;
    ack[1] = 0x19;
    assert!(is_macro_ack(&ack));
    assert!(is_macro_ack(&[0x01, 0x19]));
    assert!(!is_macro_ack(&[0x01]));
    assert!(!is_macro_ack(&[]));
    assert!(!is_macro_ack(&[0x01, 0x18, 0x00, 0x00]));
    assert!(!is_macro_ack(&[0x01, 0x0D, 0x00, 0x00]));
}
