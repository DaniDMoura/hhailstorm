//! Verified 69-key Husky Hailstorm 65% ABNT2 hardware matrix constants.
//!
//! Source of truth: `docs/hardware/abnt2-69-key-matrix.md` and
//! `docs/hardware/wire-protocol-verified.md`.

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

pub const MATRIX_ROWS: usize = 6;
pub const MATRIX_COLS: usize = 22;
pub const MATRIX_SLOTS: usize = MATRIX_ROWS * MATRIX_COLS;
pub const PHYSICAL_KEY_COUNT: usize = 69;
pub const UNUSED_SLOT_COUNT: usize = 63;
pub const RESERVED_FN_KEY_COUNT: usize = 34;

/// One of the 69 discrete Physical Keys on the Husky Hailstorm 65% ABNT2 Keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum PhysicalKey {
    // Row 1 (15 keys)
    Esc = 0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Num0,
    Minus,
    Equal,
    Backspace,
    Del,
    // Row 2 (14 keys)
    Tab,
    Q,
    W,
    E,
    R,
    T,
    Y,
    U,
    I,
    O,
    P,
    Acute,
    LeftBracket,
    Home,
    // Row 3 (15 keys incl. ISO Enter)
    CapsLock,
    A,
    S,
    D,
    F,
    G,
    H,
    J,
    K,
    L,
    Cedilla,
    Tilde,
    RightBracket,
    Enter,
    PgUp,
    // Row 4 (15 keys)
    LeftShift,
    IntlBackslash,
    Z,
    X,
    C,
    V,
    B,
    N,
    M,
    Comma,
    Period,
    Slash,
    RightShift,
    Up,
    PgDn,
    // Row 5 (10 keys)
    LeftCtrl,
    Win,
    LeftAlt,
    Space,
    RightAlt,
    Fn,
    RightCtrl,
    Left,
    Down,
    Right,
}

/// Verified immutable metadata for one Physical Key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalKeyMeta {
    pub key: PhysicalKey,
    pub index: usize,
    pub slug: &'static str,
    pub row: u8,
    pub col: u8,
    pub pos: u8,
    pub label: &'static str,
    pub factory_fn_legend: &'static str,
    pub factory_fn_reserved: bool,
    /// USB HID Keyboard/Keypad Page (`0x07`) usage on stock firmware.
    /// `None` only for physical `Fn` (which uses `[0x01, 0x00, 0x00, 0x00]`).
    pub factory_hid_usage: Option<u8>,
}

#[allow(clippy::too_many_arguments)]
const fn key_meta(
    key: PhysicalKey,
    slug: &'static str,
    row: u8,
    col: u8,
    label: &'static str,
    factory_fn_legend: &'static str,
    factory_fn_reserved: bool,
    factory_hid_usage: Option<u8>,
) -> PhysicalKeyMeta {
    PhysicalKeyMeta {
        key,
        index: key as usize,
        slug,
        row,
        col,
        pos: row * (MATRIX_COLS as u8) + col,
        label,
        factory_fn_legend,
        factory_fn_reserved,
        factory_hid_usage,
    }
}

pub const PHYSICAL_KEYS: [PhysicalKeyMeta; PHYSICAL_KEY_COUNT] = [
    // Row 1
    key_meta(
        PhysicalKey::Esc,
        "esc",
        1,
        0,
        "Esc",
        "' \"",
        true,
        Some(0x29),
    ),
    key_meta(
        PhysicalKey::Num1,
        "num_1",
        1,
        1,
        "1",
        "F1",
        true,
        Some(0x1E),
    ),
    key_meta(
        PhysicalKey::Num2,
        "num_2",
        1,
        2,
        "2",
        "F2",
        true,
        Some(0x1F),
    ),
    key_meta(
        PhysicalKey::Num3,
        "num_3",
        1,
        3,
        "3",
        "F3",
        true,
        Some(0x20),
    ),
    key_meta(
        PhysicalKey::Num4,
        "num_4",
        1,
        4,
        "4",
        "F4",
        true,
        Some(0x21),
    ),
    key_meta(
        PhysicalKey::Num5,
        "num_5",
        1,
        5,
        "5",
        "F5",
        true,
        Some(0x22),
    ),
    key_meta(
        PhysicalKey::Num6,
        "num_6",
        1,
        6,
        "6",
        "F6",
        true,
        Some(0x23),
    ),
    key_meta(
        PhysicalKey::Num7,
        "num_7",
        1,
        7,
        "7",
        "F7",
        true,
        Some(0x24),
    ),
    key_meta(
        PhysicalKey::Num8,
        "num_8",
        1,
        8,
        "8",
        "F8",
        true,
        Some(0x25),
    ),
    key_meta(
        PhysicalKey::Num9,
        "num_9",
        1,
        9,
        "9",
        "F9",
        true,
        Some(0x26),
    ),
    key_meta(
        PhysicalKey::Num0,
        "num_0",
        1,
        10,
        "0",
        "F10",
        true,
        Some(0x27),
    ),
    key_meta(
        PhysicalKey::Minus,
        "minus",
        1,
        11,
        "-",
        "F11",
        true,
        Some(0x2D),
    ),
    key_meta(
        PhysicalKey::Equal,
        "equal",
        1,
        12,
        "=",
        "F12",
        true,
        Some(0x2E),
    ),
    key_meta(
        PhysicalKey::Backspace,
        "backspace",
        1,
        14,
        "Bksp",
        "",
        false,
        Some(0x2A),
    ),
    key_meta(
        PhysicalKey::Del,
        "del",
        1,
        16,
        "Del",
        "RGB",
        true,
        Some(0x4C),
    ),
    // Row 2
    key_meta(PhysicalKey::Tab, "tab", 2, 0, "Tab", "", false, Some(0x2B)),
    key_meta(PhysicalKey::Q, "q", 2, 1, "Q", "REC", true, Some(0x14)),
    key_meta(PhysicalKey::W, "w", 2, 2, "W", "", false, Some(0x1A)),
    key_meta(PhysicalKey::E, "e", 2, 3, "E", "", false, Some(0x08)),
    key_meta(PhysicalKey::R, "r", 2, 4, "R", "", false, Some(0x15)),
    key_meta(PhysicalKey::T, "t", 2, 5, "T", "", false, Some(0x17)),
    key_meta(PhysicalKey::Y, "y", 2, 6, "Y", "", false, Some(0x1C)),
    key_meta(PhysicalKey::U, "u", 2, 7, "U", "", false, Some(0x18)),
    key_meta(PhysicalKey::I, "i", 2, 8, "I", "", false, Some(0x0C)),
    key_meta(PhysicalKey::O, "o", 2, 9, "O", "", false, Some(0x12)),
    key_meta(PhysicalKey::P, "p", 2, 10, "P", "PrtSc", true, Some(0x13)),
    key_meta(
        PhysicalKey::Acute,
        "acute",
        2,
        11,
        "´",
        "ScrLk",
        true,
        Some(0x2F),
    ),
    key_meta(
        PhysicalKey::LeftBracket,
        "left_bracket",
        2,
        12,
        "[",
        "",
        false,
        Some(0x30),
    ),
    key_meta(
        PhysicalKey::Home,
        "home",
        2,
        16,
        "Home",
        "RGB",
        true,
        Some(0x4A),
    ),
    // Row 3
    key_meta(
        PhysicalKey::CapsLock,
        "caps_lock",
        3,
        0,
        "CapsLk",
        "",
        false,
        Some(0x39),
    ),
    key_meta(PhysicalKey::A, "a", 3, 2, "A", "Play", true, Some(0x04)),
    key_meta(PhysicalKey::S, "s", 3, 3, "S", "Prev", true, Some(0x16)),
    key_meta(PhysicalKey::D, "d", 3, 4, "D", "Next", true, Some(0x07)),
    key_meta(PhysicalKey::F, "f", 3, 5, "F", "Mute", true, Some(0x09)),
    key_meta(PhysicalKey::G, "g", 3, 6, "G", "Vol-", true, Some(0x0A)),
    key_meta(PhysicalKey::H, "h", 3, 7, "H", "Vol+", true, Some(0x0B)),
    key_meta(PhysicalKey::J, "j", 3, 8, "J", "Ins", true, Some(0x0D)),
    key_meta(PhysicalKey::K, "k", 3, 9, "K", "Pause", true, Some(0x0E)),
    key_meta(PhysicalKey::L, "l", 3, 10, "L", "", false, Some(0x0F)),
    key_meta(
        PhysicalKey::Cedilla,
        "cedilla",
        3,
        11,
        "Ç",
        "",
        false,
        Some(0x33),
    ),
    key_meta(
        PhysicalKey::Tilde,
        "tilde",
        3,
        12,
        "~",
        "",
        false,
        Some(0x34),
    ),
    key_meta(
        PhysicalKey::RightBracket,
        "right_bracket",
        3,
        13,
        "]",
        "",
        false,
        Some(0x32),
    ),
    key_meta(
        PhysicalKey::Enter,
        "enter",
        3,
        14,
        "Enter",
        "",
        false,
        Some(0x28),
    ),
    key_meta(
        PhysicalKey::PgUp,
        "pg_up",
        3,
        16,
        "PgUp",
        "FW",
        true,
        Some(0x4B),
    ),
    // Row 4
    key_meta(
        PhysicalKey::LeftShift,
        "left_shift",
        4,
        0,
        "LShift",
        "",
        false,
        Some(0xE1),
    ),
    key_meta(
        PhysicalKey::IntlBackslash,
        "intl_backslash",
        4,
        1,
        "\\",
        "",
        false,
        Some(0x64),
    ),
    key_meta(PhysicalKey::Z, "z", 4, 2, "Z", "", false, Some(0x1D)),
    key_meta(PhysicalKey::X, "x", 4, 3, "X", "", false, Some(0x1B)),
    key_meta(PhysicalKey::C, "c", 4, 4, "C", "", false, Some(0x06)),
    key_meta(PhysicalKey::V, "v", 4, 5, "V", "", false, Some(0x19)),
    key_meta(PhysicalKey::B, "b", 4, 6, "B", "", false, Some(0x05)),
    key_meta(PhysicalKey::N, "n", 4, 7, "N", "", false, Some(0x11)),
    key_meta(PhysicalKey::M, "m", 4, 8, "M", "", false, Some(0x10)),
    key_meta(
        PhysicalKey::Comma,
        "comma",
        4,
        9,
        ",",
        "",
        false,
        Some(0x36),
    ),
    key_meta(
        PhysicalKey::Period,
        "period",
        4,
        10,
        ".",
        "",
        false,
        Some(0x37),
    ),
    key_meta(
        PhysicalKey::Slash,
        "slash",
        4,
        11,
        "/",
        "",
        false,
        Some(0x87),
    ),
    key_meta(
        PhysicalKey::RightShift,
        "right_shift",
        4,
        13,
        "RShift",
        "",
        false,
        Some(0xE5),
    ),
    key_meta(PhysicalKey::Up, "up", 4, 15, "↑", "Bri+", true, Some(0x52)),
    key_meta(
        PhysicalKey::PgDn,
        "pg_dn",
        4,
        16,
        "PgDn",
        "End",
        true,
        Some(0x4E),
    ),
    // Row 5
    key_meta(
        PhysicalKey::LeftCtrl,
        "left_ctrl",
        5,
        0,
        "LCtrl",
        "",
        false,
        Some(0xE0),
    ),
    key_meta(
        PhysicalKey::Win,
        "win",
        5,
        1,
        "Win",
        "Lock",
        true,
        Some(0xE3),
    ),
    key_meta(
        PhysicalKey::LeftAlt,
        "left_alt",
        5,
        2,
        "LAlt",
        "",
        false,
        Some(0xE2),
    ),
    key_meta(
        PhysicalKey::Space,
        "space",
        5,
        6,
        "Space",
        "",
        false,
        Some(0x2C),
    ),
    key_meta(
        PhysicalKey::RightAlt,
        "right_alt",
        5,
        9,
        "RAlt",
        "",
        false,
        Some(0xE6),
    ),
    key_meta(PhysicalKey::Fn, "fn", 5, 11, "Fn", "Fn", true, None),
    key_meta(
        PhysicalKey::RightCtrl,
        "right_ctrl",
        5,
        12,
        "RCtrl",
        "",
        false,
        Some(0xE4),
    ),
    key_meta(
        PhysicalKey::Left,
        "left",
        5,
        14,
        "←",
        "Spd-",
        true,
        Some(0x50),
    ),
    key_meta(
        PhysicalKey::Down,
        "down",
        5,
        15,
        "↓",
        "Bri-",
        true,
        Some(0x51),
    ),
    key_meta(
        PhysicalKey::Right,
        "right",
        5,
        16,
        "→",
        "Spd+",
        true,
        Some(0x4F),
    ),
];

pub const UNUSED_SLOTS: [u8; UNUSED_SLOT_COUNT] = [
    // Row 0 (22)
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21,
    // Row 1 (7): cols 13, 15, 17..=21
    35, 37, 39, 40, 41, 42, 43, // Row 2 (8): cols 13..=15, 17..=21
    57, 58, 59, 61, 62, 63, 64, 65, // Row 3 (7): cols 1, 15, 17..=21
    67, 81, 83, 84, 85, 86, 87, // Row 4 (7): cols 12, 14, 17..=21
    100, 102, 105, 106, 107, 108, 109, // Row 5 (12): cols 3..=5, 7..=8, 10, 13, 17..=21
    113, 114, 115, 117, 118, 120, 123, 127, 128, 129, 130, 131,
];

impl PhysicalKey {
    pub const fn meta(self) -> &'static PhysicalKeyMeta {
        &PHYSICAL_KEYS[self as usize]
    }

    pub const fn index(self) -> usize {
        self as usize
    }

    pub const fn pos(self) -> u8 {
        self.meta().pos
    }

    pub const fn slug(self) -> &'static str {
        self.meta().slug
    }

    pub const fn factory_hid_usage(self) -> Option<u8> {
        self.meta().factory_hid_usage
    }

    pub const fn is_factory_fn_reserved(self) -> bool {
        self.meta().factory_fn_reserved
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        PHYSICAL_KEYS
            .iter()
            .find(|meta| meta.slug == slug)
            .map(|meta| meta.key)
    }

    pub fn from_pos(pos: u8) -> Option<Self> {
        PHYSICAL_KEYS
            .iter()
            .find(|meta| meta.pos == pos)
            .map(|meta| meta.key)
    }
}

impl Serialize for PhysicalKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.slug())
    }
}

impl<'de> Deserialize<'de> for PhysicalKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let slug = String::deserialize(deserializer)?;
        PhysicalKey::from_slug(&slug)
            .ok_or_else(|| de::Error::unknown_variant(&slug, &["valid ABNT2 physical key slug"]))
    }
}
