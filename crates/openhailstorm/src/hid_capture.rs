//! Shared `iced::keyboard` → USB HID Keyboard/Keypad Page (`0x07`) usage translation
//! for live key capture (Screen 3) and Macro recording (Screen 4).

use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{Key, Location};

/// Maps an `iced::keyboard` press event to a USB HID Keyboard/Keypad Page (`0x07`) usage byte.
pub fn iced_key_to_hid_usage(physical: Physical, logical: &Key, location: Location) -> Option<u8> {
    if let Physical::Code(code) = physical
        && let Some(usage) = code_to_hid_usage(code)
    {
        return Some(usage);
    }
    logical_key_to_hid_usage(logical, location)
}

const fn code_to_hid_usage(code: Code) -> Option<u8> {
    match code {
        Code::KeyA => Some(0x04),
        Code::KeyB => Some(0x05),
        Code::KeyC => Some(0x06),
        Code::KeyD => Some(0x07),
        Code::KeyE => Some(0x08),
        Code::KeyF => Some(0x09),
        Code::KeyG => Some(0x0A),
        Code::KeyH => Some(0x0B),
        Code::KeyI => Some(0x0C),
        Code::KeyJ => Some(0x0D),
        Code::KeyK => Some(0x0E),
        Code::KeyL => Some(0x0F),
        Code::KeyM => Some(0x10),
        Code::KeyN => Some(0x11),
        Code::KeyO => Some(0x12),
        Code::KeyP => Some(0x13),
        Code::KeyQ => Some(0x14),
        Code::KeyR => Some(0x15),
        Code::KeyS => Some(0x16),
        Code::KeyT => Some(0x17),
        Code::KeyU => Some(0x18),
        Code::KeyV => Some(0x19),
        Code::KeyW => Some(0x1A),
        Code::KeyX => Some(0x1B),
        Code::KeyY => Some(0x1C),
        Code::KeyZ => Some(0x1D),
        Code::Digit1 => Some(0x1E),
        Code::Digit2 => Some(0x1F),
        Code::Digit3 => Some(0x20),
        Code::Digit4 => Some(0x21),
        Code::Digit5 => Some(0x22),
        Code::Digit6 => Some(0x23),
        Code::Digit7 => Some(0x24),
        Code::Digit8 => Some(0x25),
        Code::Digit9 => Some(0x26),
        Code::Digit0 => Some(0x27),
        Code::Enter => Some(0x28),
        Code::Escape => Some(0x29),
        Code::Backspace => Some(0x2A),
        Code::Tab => Some(0x2B),
        Code::Space => Some(0x2C),
        Code::Minus => Some(0x2D),
        Code::Equal => Some(0x2E),
        Code::BracketLeft => Some(0x2F),
        Code::BracketRight => Some(0x30),
        Code::Backslash => Some(0x32), // ABNT2 `]` live-verified usage
        Code::Semicolon => Some(0x33), // ABNT2 `Ç`
        Code::Quote => Some(0x34),     // ABNT2 `~`
        Code::Backquote => Some(0x35),
        Code::Comma => Some(0x36),
        Code::Period => Some(0x37),
        Code::Slash => Some(0x38),
        Code::CapsLock => Some(0x39),
        Code::F1 => Some(0x3A),
        Code::F2 => Some(0x3B),
        Code::F3 => Some(0x3C),
        Code::F4 => Some(0x3D),
        Code::F5 => Some(0x3E),
        Code::F6 => Some(0x3F),
        Code::F7 => Some(0x40),
        Code::F8 => Some(0x41),
        Code::F9 => Some(0x42),
        Code::F10 => Some(0x43),
        Code::F11 => Some(0x44),
        Code::F12 => Some(0x45),
        Code::PrintScreen => Some(0x46),
        Code::ScrollLock => Some(0x47),
        Code::Pause => Some(0x48),
        Code::Insert => Some(0x49),
        Code::Home => Some(0x4A),
        Code::PageUp => Some(0x4B),
        Code::Delete => Some(0x4C),
        Code::End => Some(0x4D),
        Code::PageDown => Some(0x4E),
        Code::ArrowRight => Some(0x4F),
        Code::ArrowLeft => Some(0x50),
        Code::ArrowDown => Some(0x51),
        Code::ArrowUp => Some(0x52),
        Code::NumLock => Some(0x53),
        Code::NumpadDivide => Some(0x54),
        Code::NumpadMultiply => Some(0x55),
        Code::NumpadSubtract => Some(0x56),
        Code::NumpadAdd => Some(0x57),
        Code::NumpadEnter => Some(0x58),
        Code::Numpad1 => Some(0x59),
        Code::Numpad2 => Some(0x5A),
        Code::Numpad3 => Some(0x5B),
        Code::Numpad4 => Some(0x5C),
        Code::Numpad5 => Some(0x5D),
        Code::Numpad6 => Some(0x5E),
        Code::Numpad7 => Some(0x5F),
        Code::Numpad8 => Some(0x60),
        Code::Numpad9 => Some(0x61),
        Code::Numpad0 => Some(0x62),
        Code::NumpadDecimal => Some(0x63),
        Code::IntlBackslash => Some(0x64),
        Code::ContextMenu => Some(0x65),
        Code::F13 => Some(0x68),
        Code::F14 => Some(0x69),
        Code::F15 => Some(0x6A),
        Code::F16 => Some(0x6B),
        Code::F17 => Some(0x6C),
        Code::F18 => Some(0x6D),
        Code::F19 => Some(0x6E),
        Code::F20 => Some(0x6F),
        Code::F21 => Some(0x70),
        Code::F22 => Some(0x71),
        Code::F23 => Some(0x72),
        Code::F24 => Some(0x73),
        Code::IntlRo => Some(0x87), // ABNT2 `/` live-verified usage
        Code::ControlLeft => Some(0xE0),
        Code::ShiftLeft => Some(0xE1),
        Code::AltLeft => Some(0xE2),
        Code::SuperLeft => Some(0xE3),
        Code::ControlRight => Some(0xE4),
        Code::ShiftRight => Some(0xE5),
        Code::AltRight => Some(0xE6),
        Code::SuperRight => Some(0xE7),
        _ => None,
    }
}

fn logical_key_to_hid_usage(logical: &Key, location: Location) -> Option<u8> {
    match logical {
        Key::Character(c) => {
            let s = c.as_str();
            if s.len() == 1 {
                let b = s.as_bytes()[0].to_ascii_lowercase();
                if b.is_ascii_lowercase() {
                    return Some(0x04 + (b - b'a'));
                }
                return match b {
                    b'1' => Some(0x1E),
                    b'2' => Some(0x1F),
                    b'3' => Some(0x20),
                    b'4' => Some(0x21),
                    b'5' => Some(0x22),
                    b'6' => Some(0x23),
                    b'7' => Some(0x24),
                    b'8' => Some(0x25),
                    b'9' => Some(0x26),
                    b'0' => Some(0x27),
                    b'-' => Some(0x2D),
                    b'=' => Some(0x2E),
                    b'[' => Some(0x30),
                    b']' => Some(0x32),
                    b'\'' => Some(0x35),
                    b',' => Some(0x36),
                    b'.' => Some(0x37),
                    b';' => Some(0x38),
                    b'/' => Some(0x87),
                    b'\\' => Some(0x64),
                    _ => None,
                };
            }
            match s {
                "ç" | "Ç" => Some(0x33),
                "´" | "`" => Some(0x2F),
                "~" | "^" => Some(0x34),
                _ => None,
            }
        }
        Key::Named(named) => match named {
            Named::Enter => Some(0x28),
            Named::Escape => Some(0x29),
            Named::Backspace => Some(0x2A),
            Named::Tab => Some(0x2B),
            Named::Space => Some(0x2C),
            Named::CapsLock => Some(0x39),
            Named::F1 => Some(0x3A),
            Named::F2 => Some(0x3B),
            Named::F3 => Some(0x3C),
            Named::F4 => Some(0x3D),
            Named::F5 => Some(0x3E),
            Named::F6 => Some(0x3F),
            Named::F7 => Some(0x40),
            Named::F8 => Some(0x41),
            Named::F9 => Some(0x42),
            Named::F10 => Some(0x43),
            Named::F11 => Some(0x44),
            Named::F12 => Some(0x45),
            Named::F13 => Some(0x68),
            Named::F14 => Some(0x69),
            Named::F15 => Some(0x6A),
            Named::F16 => Some(0x6B),
            Named::F17 => Some(0x6C),
            Named::F18 => Some(0x6D),
            Named::F19 => Some(0x6E),
            Named::F20 => Some(0x6F),
            Named::F21 => Some(0x70),
            Named::F22 => Some(0x71),
            Named::F23 => Some(0x72),
            Named::F24 => Some(0x73),
            Named::PrintScreen => Some(0x46),
            Named::ScrollLock => Some(0x47),
            Named::Pause => Some(0x48),
            Named::Insert => Some(0x49),
            Named::Home => Some(0x4A),
            Named::PageUp => Some(0x4B),
            Named::Delete => Some(0x4C),
            Named::End => Some(0x4D),
            Named::PageDown => Some(0x4E),
            Named::ArrowRight => Some(0x4F),
            Named::ArrowLeft => Some(0x50),
            Named::ArrowDown => Some(0x51),
            Named::ArrowUp => Some(0x52),
            Named::Control => Some(if location == Location::Right {
                0xE4
            } else {
                0xE0
            }),
            Named::Shift => Some(if location == Location::Right {
                0xE5
            } else {
                0xE1
            }),
            Named::Alt => Some(if location == Location::Right {
                0xE6
            } else {
                0xE2
            }),
            Named::Super => Some(if location == Location::Right {
                0xE7
            } else {
                0xE3
            }),
            _ => None,
        },
        Key::Unidentified => None,
    }
}
