//! USB HID Keyboard/Keypad Page (`0x07`) key catalog for Husky Hailstorm 65% ABNT2.
//!
//! Covers standard ABNT2 keys (including verified `]` = `0x32` and `/` = `0x87`),
//! `F1`–`F24`, navigation keys, numpad keys, and bare left/right modifiers (`0xE0..=0xE7`).

/// Grouping used in the Screen 3 searchable key dropdown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HidKeyCategory {
    Letters,
    Numbers,
    Abnt2AndSymbols,
    Function,
    Navigation,
    Modifiers,
    Numpad,
}

impl HidKeyCategory {
    pub const ALL: [HidKeyCategory; 7] = [
        Self::Letters,
        Self::Numbers,
        Self::Abnt2AndSymbols,
        Self::Function,
        Self::Navigation,
        Self::Modifiers,
        Self::Numpad,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HidKeyInfo {
    pub usage: u8,
    pub category: HidKeyCategory,
    pub label: &'static str,
    pub short_label: &'static str,
    pub search_aliases: &'static str,
}

const fn info(
    usage: u8,
    category: HidKeyCategory,
    label: &'static str,
    short_label: &'static str,
    search_aliases: &'static str,
) -> HidKeyInfo {
    HidKeyInfo {
        usage,
        category,
        label,
        short_label,
        search_aliases,
    }
}

pub const HID_KEY_CATALOG: &[HidKeyInfo] = &[
    // Letters (A-Z)
    info(0x04, HidKeyCategory::Letters, "A", "A", "a"),
    info(0x05, HidKeyCategory::Letters, "B", "B", "b"),
    info(0x06, HidKeyCategory::Letters, "C", "C", "c"),
    info(0x07, HidKeyCategory::Letters, "D", "D", "d"),
    info(0x08, HidKeyCategory::Letters, "E", "E", "e"),
    info(0x09, HidKeyCategory::Letters, "F", "F", "f"),
    info(0x0A, HidKeyCategory::Letters, "G", "G", "g"),
    info(0x0B, HidKeyCategory::Letters, "H", "H", "h"),
    info(0x0C, HidKeyCategory::Letters, "I", "I", "i"),
    info(0x0D, HidKeyCategory::Letters, "J", "J", "j"),
    info(0x0E, HidKeyCategory::Letters, "K", "K", "k"),
    info(0x0F, HidKeyCategory::Letters, "L", "L", "l"),
    info(0x10, HidKeyCategory::Letters, "M", "M", "m"),
    info(0x11, HidKeyCategory::Letters, "N", "N", "n"),
    info(0x12, HidKeyCategory::Letters, "O", "O", "o"),
    info(0x13, HidKeyCategory::Letters, "P", "P", "p"),
    info(0x14, HidKeyCategory::Letters, "Q", "Q", "q"),
    info(0x15, HidKeyCategory::Letters, "R", "R", "r"),
    info(0x16, HidKeyCategory::Letters, "S", "S", "s"),
    info(0x17, HidKeyCategory::Letters, "T", "T", "t"),
    info(0x18, HidKeyCategory::Letters, "U", "U", "u"),
    info(0x19, HidKeyCategory::Letters, "V", "V", "v"),
    info(0x1A, HidKeyCategory::Letters, "W", "W", "w"),
    info(0x1B, HidKeyCategory::Letters, "X", "X", "x"),
    info(0x1C, HidKeyCategory::Letters, "Y", "Y", "y"),
    info(0x1D, HidKeyCategory::Letters, "Z", "Z", "z"),
    // Numbers (top row)
    info(0x1E, HidKeyCategory::Numbers, "1 !", "1", "1 ! um one"),
    info(0x1F, HidKeyCategory::Numbers, "2 @", "2", "2 @ dois two"),
    info(0x20, HidKeyCategory::Numbers, "3 #", "3", "3 # tres three"),
    info(0x21, HidKeyCategory::Numbers, "4 $", "4", "4 $ quatro four"),
    info(0x22, HidKeyCategory::Numbers, "5 %", "5", "5 % cinco five"),
    info(0x23, HidKeyCategory::Numbers, "6 ¨", "6", "6 seis six"),
    info(0x24, HidKeyCategory::Numbers, "7 &", "7", "7 & sete seven"),
    info(0x25, HidKeyCategory::Numbers, "8 *", "8", "8 * oito eight"),
    info(0x26, HidKeyCategory::Numbers, "9 (", "9", "9 ( nove nine"),
    info(0x27, HidKeyCategory::Numbers, "0 )", "0", "0 ) zero"),
    // ABNT2 & Symbols / Core editing
    info(
        0x28,
        HidKeyCategory::Abnt2AndSymbols,
        "Enter",
        "Enter",
        "enter return retorno",
    ),
    info(
        0x29,
        HidKeyCategory::Abnt2AndSymbols,
        "Esc",
        "Esc",
        "esc escape",
    ),
    info(
        0x2A,
        HidKeyCategory::Abnt2AndSymbols,
        "Backspace",
        "Bksp",
        "backspace bksp apagar",
    ),
    info(0x2B, HidKeyCategory::Abnt2AndSymbols, "Tab", "Tab", "tab"),
    info(
        0x2C,
        HidKeyCategory::Abnt2AndSymbols,
        "Space",
        "Space",
        "space espaco barra",
    ),
    info(
        0x2D,
        HidKeyCategory::Abnt2AndSymbols,
        "- _",
        "-",
        "minus menos hifen underscore",
    ),
    info(
        0x2E,
        HidKeyCategory::Abnt2AndSymbols,
        "= +",
        "=",
        "equal igual mais plus",
    ),
    info(
        0x2F,
        HidKeyCategory::Abnt2AndSymbols,
        "´ ` (Agudo)",
        "´",
        "acute agudo crase dead",
    ),
    info(
        0x30,
        HidKeyCategory::Abnt2AndSymbols,
        "[ { (Colchete Esq)",
        "[",
        "left bracket colchete chave",
    ),
    info(
        0x32,
        HidKeyCategory::Abnt2AndSymbols,
        "] } (Colchete Dir)",
        "]",
        "right bracket colchete chave abnt2",
    ),
    info(
        0x33,
        HidKeyCategory::Abnt2AndSymbols,
        "Ç (Cedilha)",
        "Ç",
        "c cedilla cedilha abnt2",
    ),
    info(
        0x34,
        HidKeyCategory::Abnt2AndSymbols,
        "~ ^ (Til)",
        "~",
        "tilde til circunflexo",
    ),
    info(
        0x35,
        HidKeyCategory::Abnt2AndSymbols,
        "' \" (Aspas)",
        "'",
        "quote aspas grave",
    ),
    info(
        0x36,
        HidKeyCategory::Abnt2AndSymbols,
        ", < (Vírgula)",
        ",",
        "comma virgula menor",
    ),
    info(
        0x37,
        HidKeyCategory::Abnt2AndSymbols,
        ". > (Ponto)",
        ".",
        "period dot ponto maior",
    ),
    info(
        0x38,
        HidKeyCategory::Abnt2AndSymbols,
        "; : (Ponto e Vírgula)",
        ";",
        "semicolon ponto e virgula",
    ),
    info(
        0x39,
        HidKeyCategory::Abnt2AndSymbols,
        "Caps Lock",
        "Caps",
        "caps lock capslk",
    ),
    info(
        0x64,
        HidKeyCategory::Abnt2AndSymbols,
        "\\ | (Barra Invertida)",
        "\\",
        "backslash pipe barra invertida abnt2 intl",
    ),
    info(
        0x65,
        HidKeyCategory::Abnt2AndSymbols,
        "Menu (Application)",
        "Menu",
        "menu context application",
    ),
    info(
        0x87,
        HidKeyCategory::Abnt2AndSymbols,
        "/ ? (Barra ABNT2)",
        "/",
        "slash barra interrogacao abnt2 ro",
    ),
    // Function keys (F1-F24)
    info(0x3A, HidKeyCategory::Function, "F1", "F1", "f1"),
    info(0x3B, HidKeyCategory::Function, "F2", "F2", "f2"),
    info(0x3C, HidKeyCategory::Function, "F3", "F3", "f3"),
    info(0x3D, HidKeyCategory::Function, "F4", "F4", "f4"),
    info(0x3E, HidKeyCategory::Function, "F5", "F5", "f5"),
    info(0x3F, HidKeyCategory::Function, "F6", "F6", "f6"),
    info(0x40, HidKeyCategory::Function, "F7", "F7", "f7"),
    info(0x41, HidKeyCategory::Function, "F8", "F8", "f8"),
    info(0x42, HidKeyCategory::Function, "F9", "F9", "f9"),
    info(0x43, HidKeyCategory::Function, "F10", "F10", "f10"),
    info(0x44, HidKeyCategory::Function, "F11", "F11", "f11"),
    info(0x45, HidKeyCategory::Function, "F12", "F12", "f12"),
    info(0x68, HidKeyCategory::Function, "F13", "F13", "f13"),
    info(0x69, HidKeyCategory::Function, "F14", "F14", "f14"),
    info(0x6A, HidKeyCategory::Function, "F15", "F15", "f15"),
    info(0x6B, HidKeyCategory::Function, "F16", "F16", "f16"),
    info(0x6C, HidKeyCategory::Function, "F17", "F17", "f17"),
    info(0x6D, HidKeyCategory::Function, "F18", "F18", "f18"),
    info(0x6E, HidKeyCategory::Function, "F19", "F19", "f19"),
    info(0x6F, HidKeyCategory::Function, "F20", "F20", "f20"),
    info(0x70, HidKeyCategory::Function, "F21", "F21", "f21"),
    info(0x71, HidKeyCategory::Function, "F22", "F22", "f22"),
    info(0x72, HidKeyCategory::Function, "F23", "F23", "f23"),
    info(0x73, HidKeyCategory::Function, "F24", "F24", "f24"),
    // Navigation & System
    info(
        0x46,
        HidKeyCategory::Navigation,
        "Print Screen",
        "PrtSc",
        "print screen prtsc screenshot",
    ),
    info(
        0x47,
        HidKeyCategory::Navigation,
        "Scroll Lock",
        "ScrLk",
        "scroll lock scrlk",
    ),
    info(
        0x48,
        HidKeyCategory::Navigation,
        "Pause / Break",
        "Pause",
        "pause break",
    ),
    info(
        0x49,
        HidKeyCategory::Navigation,
        "Insert",
        "Ins",
        "insert ins",
    ),
    info(
        0x4A,
        HidKeyCategory::Navigation,
        "Home",
        "Home",
        "home inicio",
    ),
    info(
        0x4B,
        HidKeyCategory::Navigation,
        "Page Up",
        "PgUp",
        "page up pgup",
    ),
    info(
        0x4C,
        HidKeyCategory::Navigation,
        "Delete",
        "Del",
        "delete del excluir",
    ),
    info(0x4D, HidKeyCategory::Navigation, "End", "End", "end fim"),
    info(
        0x4E,
        HidKeyCategory::Navigation,
        "Page Down",
        "PgDn",
        "page down pgdn",
    ),
    info(
        0x4F,
        HidKeyCategory::Navigation,
        "Arrow Right (→)",
        "→",
        "right arrow seta direita",
    ),
    info(
        0x50,
        HidKeyCategory::Navigation,
        "Arrow Left (←)",
        "←",
        "left arrow seta esquerda",
    ),
    info(
        0x51,
        HidKeyCategory::Navigation,
        "Arrow Down (↓)",
        "↓",
        "down arrow seta baixo",
    ),
    info(
        0x52,
        HidKeyCategory::Navigation,
        "Arrow Up (↑)",
        "↑",
        "up arrow seta cima",
    ),
    // Bare Modifiers (0xE0..=0xE7)
    info(
        0xE0,
        HidKeyCategory::Modifiers,
        "Left Ctrl",
        "LCtrl",
        "left ctrl control esquerdo lctrl",
    ),
    info(
        0xE1,
        HidKeyCategory::Modifiers,
        "Left Shift",
        "LShift",
        "left shift esquerdo lshift",
    ),
    info(
        0xE2,
        HidKeyCategory::Modifiers,
        "Left Alt",
        "LAlt",
        "left alt esquerdo lalt",
    ),
    info(
        0xE3,
        HidKeyCategory::Modifiers,
        "Left Win / Super",
        "LWin",
        "left win super meta gui esquerdo lwin",
    ),
    info(
        0xE4,
        HidKeyCategory::Modifiers,
        "Right Ctrl",
        "RCtrl",
        "right ctrl control direito rctrl",
    ),
    info(
        0xE5,
        HidKeyCategory::Modifiers,
        "Right Shift",
        "RShift",
        "right shift direito rshift",
    ),
    info(
        0xE6,
        HidKeyCategory::Modifiers,
        "Right Alt (AltGr)",
        "RAlt",
        "right alt altgr direito ralt",
    ),
    info(
        0xE7,
        HidKeyCategory::Modifiers,
        "Right Win / Super",
        "RWin",
        "right win super meta gui direito rwin",
    ),
    // Numpad
    info(
        0x53,
        HidKeyCategory::Numpad,
        "Num Lock",
        "NumLk",
        "num lock numlk numpad",
    ),
    info(
        0x54,
        HidKeyCategory::Numpad,
        "Numpad /",
        "KP/",
        "numpad kp divide barra",
    ),
    info(
        0x55,
        HidKeyCategory::Numpad,
        "Numpad *",
        "KP*",
        "numpad kp multiply asterisco",
    ),
    info(
        0x56,
        HidKeyCategory::Numpad,
        "Numpad -",
        "KP-",
        "numpad kp minus menos",
    ),
    info(
        0x57,
        HidKeyCategory::Numpad,
        "Numpad +",
        "KP+",
        "numpad kp plus mais",
    ),
    info(
        0x58,
        HidKeyCategory::Numpad,
        "Numpad Enter",
        "KPEnt",
        "numpad kp enter",
    ),
    info(
        0x59,
        HidKeyCategory::Numpad,
        "Numpad 1",
        "KP1",
        "numpad kp 1",
    ),
    info(
        0x5A,
        HidKeyCategory::Numpad,
        "Numpad 2",
        "KP2",
        "numpad kp 2",
    ),
    info(
        0x5B,
        HidKeyCategory::Numpad,
        "Numpad 3",
        "KP3",
        "numpad kp 3",
    ),
    info(
        0x5C,
        HidKeyCategory::Numpad,
        "Numpad 4",
        "KP4",
        "numpad kp 4",
    ),
    info(
        0x5D,
        HidKeyCategory::Numpad,
        "Numpad 5",
        "KP5",
        "numpad kp 5",
    ),
    info(
        0x5E,
        HidKeyCategory::Numpad,
        "Numpad 6",
        "KP6",
        "numpad kp 6",
    ),
    info(
        0x5F,
        HidKeyCategory::Numpad,
        "Numpad 7",
        "KP7",
        "numpad kp 7",
    ),
    info(
        0x60,
        HidKeyCategory::Numpad,
        "Numpad 8",
        "KP8",
        "numpad kp 8",
    ),
    info(
        0x61,
        HidKeyCategory::Numpad,
        "Numpad 9",
        "KP9",
        "numpad kp 9",
    ),
    info(
        0x62,
        HidKeyCategory::Numpad,
        "Numpad 0",
        "KP0",
        "numpad kp 0",
    ),
    info(
        0x63,
        HidKeyCategory::Numpad,
        "Numpad .",
        "KP.",
        "numpad kp dot decimal ponto",
    ),
];

pub fn hid_key_info(usage: u8) -> Option<&'static HidKeyInfo> {
    HID_KEY_CATALOG.iter().find(|entry| entry.usage == usage)
}

pub fn hid_usage_label(usage: u8) -> String {
    hid_key_info(usage)
        .map(|entry| entry.label.to_string())
        .unwrap_or_else(|| format!("HID 0x{usage:02X}"))
}

pub fn hid_usage_short_label(usage: u8) -> String {
    hid_key_info(usage)
        .map(|entry| entry.short_label.to_string())
        .unwrap_or_else(|| format!("0x{usage:02X}"))
}

pub fn search_hid_keys(query: &str) -> Vec<&'static HidKeyInfo> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return HID_KEY_CATALOG.iter().collect();
    }

    HID_KEY_CATALOG
        .iter()
        .filter(|entry| {
            entry.label.to_ascii_lowercase().contains(&needle)
                || entry.short_label.to_ascii_lowercase().contains(&needle)
                || entry.search_aliases.contains(&needle)
                || format!("0x{:02x}", entry.usage).contains(&needle)
        })
        .collect()
}
