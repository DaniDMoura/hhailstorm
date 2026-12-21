use std::collections::BTreeSet;

use hhailstorm_core::matrix::{
    MATRIX_SLOTS, PHYSICAL_KEY_COUNT, PHYSICAL_KEYS, PhysicalKey, RESERVED_FN_KEY_COUNT,
    UNUSED_SLOT_COUNT, UNUSED_SLOTS,
};

#[test]
fn matrix_bijectively_partitions_all_132_slots() {
    assert_eq!(PHYSICAL_KEYS.len(), PHYSICAL_KEY_COUNT);
    assert_eq!(PHYSICAL_KEY_COUNT, 69);
    assert_eq!(UNUSED_SLOTS.len(), UNUSED_SLOT_COUNT);
    assert_eq!(UNUSED_SLOT_COUNT, 63);
    assert_eq!(PHYSICAL_KEY_COUNT + UNUSED_SLOT_COUNT, MATRIX_SLOTS);

    let mut seen = BTreeSet::new();
    let mut slugs = BTreeSet::new();
    for (idx, meta) in PHYSICAL_KEYS.iter().enumerate() {
        assert_eq!(meta.index, idx);
        assert_eq!(meta.pos, meta.row * 22 + meta.col);
        assert!(seen.insert(meta.pos), "duplicate physical pos {}", meta.pos);
        assert!(slugs.insert(meta.slug), "duplicate slug {}", meta.slug);
        assert_eq!(PhysicalKey::from_slug(meta.slug), Some(meta.key));
        assert_eq!(PhysicalKey::from_pos(meta.pos), Some(meta.key));
    }

    for &unused in &UNUSED_SLOTS {
        assert!(
            seen.insert(unused),
            "unused slot {} overlaps mapped key",
            unused
        );
        assert_eq!(PhysicalKey::from_pos(unused), None);
    }

    assert_eq!(seen.len(), MATRIX_SLOTS);
    assert_eq!(*seen.first().unwrap(), 0);
    assert_eq!(*seen.last().unwrap(), 131);
}

#[test]
fn verified_abnt2_hid_usages_and_iso_enter_match_hardware_capture() {
    assert_eq!(PhysicalKey::Acute.meta().pos, 55);
    assert_eq!(PhysicalKey::Acute.factory_hid_usage(), Some(0x2F));

    assert_eq!(PhysicalKey::LeftBracket.meta().pos, 56);
    assert_eq!(PhysicalKey::LeftBracket.factory_hid_usage(), Some(0x30));

    assert_eq!(PhysicalKey::Cedilla.meta().pos, 77);
    assert_eq!(PhysicalKey::Cedilla.factory_hid_usage(), Some(0x33));

    assert_eq!(PhysicalKey::Tilde.meta().pos, 78);
    assert_eq!(PhysicalKey::Tilde.factory_hid_usage(), Some(0x34));

    assert_eq!(PhysicalKey::RightBracket.meta().pos, 79);
    assert_eq!(PhysicalKey::RightBracket.factory_hid_usage(), Some(0x32));

    assert_eq!(PhysicalKey::IntlBackslash.meta().pos, 89);
    assert_eq!(PhysicalKey::IntlBackslash.factory_hid_usage(), Some(0x64));

    assert_eq!(PhysicalKey::Slash.meta().pos, 99);
    assert_eq!(PhysicalKey::Slash.factory_hid_usage(), Some(0x87));

    // ISO Enter sits on matrix row 3, col 14 (pos 80)
    assert_eq!(PhysicalKey::Enter.meta().row, 3);
    assert_eq!(PhysicalKey::Enter.meta().col, 14);
    assert_eq!(PhysicalKey::Enter.meta().pos, 80);
    assert_eq!(PhysicalKey::Enter.factory_hid_usage(), Some(0x28));

    // Physical Fn key is at (5, 11) pos 121 and has no standard HID usage (uses [0x01, 0, 0, 0])
    assert_eq!(PhysicalKey::Fn.meta().pos, 121);
    assert_eq!(PhysicalKey::Fn.factory_hid_usage(), None);
}

#[test]
fn exactly_34_keys_are_firmware_reserved_on_fn_layer() {
    let reserved: Vec<_> = PHYSICAL_KEYS
        .iter()
        .filter(|k| k.factory_fn_reserved)
        .collect();
    assert_eq!(reserved.len(), RESERVED_FN_KEY_COUNT);
    assert_eq!(RESERVED_FN_KEY_COUNT, 34);

    assert!(PhysicalKey::Num1.is_factory_fn_reserved());
    assert!(PhysicalKey::Del.is_factory_fn_reserved());
    assert!(PhysicalKey::Home.is_factory_fn_reserved());
    assert!(PhysicalKey::PgUp.is_factory_fn_reserved());
    assert!(PhysicalKey::PgDn.is_factory_fn_reserved());
    assert!(PhysicalKey::Fn.is_factory_fn_reserved());

    assert!(!PhysicalKey::CapsLock.is_factory_fn_reserved());
    assert!(!PhysicalKey::W.is_factory_fn_reserved());
    assert!(!PhysicalKey::L.is_factory_fn_reserved());
    assert!(!PhysicalKey::Enter.is_factory_fn_reserved());
}
