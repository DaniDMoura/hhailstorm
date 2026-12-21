//! Live-verified USB HID wire protocol codecs and compile-time opcode allowlist.
//!
//! Safety invariant: `VerifiedReport` can ONLY be constructed inside this module and only
//! with a closed `Opcode` variant (`0x07`, `0x09`, `0x0A`, `0x0D`, `0x18`, `0x19`), making
//! unverified / MCU-hanging opcodes unrepresentable at compile time.

use crate::domain::{Layer, Lighting, LightingEffect};
use crate::matrix::{MATRIX_SLOTS, PHYSICAL_KEYS};

pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0x01;
pub const LAYER_PACKETS_PER_LAYER: usize = 10;
pub const MACRO_SLOT_COUNT: u8 = 10;
pub const MACRO_PACKETS_PER_SLOT: usize = 5;

pub const VENDOR_ID: u16 = 0x4A4C;
pub const PRODUCT_ID: u16 = 0xE987;
pub const CONTROL_INTERFACE: i32 = 2;
pub const CONTROL_USAGE_PAGE: u16 = 0xFF1B;
pub const CONTROL_USAGE: u16 = 0x0091;

const BASE_LAYER_WIRE_ID: u8 = 0x00;
const FN_LAYER_WIRE_ID: u8 = 0x02;
const LAYER_ENTRIES_PER_FULL_PACKET: usize = 14;
const MACRO_FULL_PACKET_LEN: u8 = 0x3A;
const MACRO_FINAL_PACKET_LEN: u8 = 0x18;

/// Closed allowlist of live-verified wire opcodes on `MK69_JLRGB,1.04`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Opcode {
    Lighting = 0x07,
    PerKeyRgb = 0x09,
    EffectsQuery = 0x0A,
    FirmwareQuery = 0x0D,
    LayerBindings = 0x18,
    Macro = 0x19,
}

impl Opcode {
    pub const fn wire_byte(self) -> u8 {
        self as u8
    }

    pub const fn from_wire_byte(byte: u8) -> Option<Self> {
        match byte {
            0x07 => Some(Self::Lighting),
            0x09 => Some(Self::PerKeyRgb),
            0x0A => Some(Self::EffectsQuery),
            0x0D => Some(Self::FirmwareQuery),
            0x18 => Some(Self::LayerBindings),
            0x19 => Some(Self::Macro),
            _ => None,
        }
    }
}

/// Opaque 64-byte HID Output Report guaranteed to carry a verified wire opcode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifiedReport {
    opcode: Opcode,
    bytes: [u8; REPORT_LEN],
}

impl VerifiedReport {
    fn new(opcode: Opcode, mut bytes: [u8; REPORT_LEN]) -> Self {
        bytes[0] = REPORT_ID;
        bytes[1] = opcode.wire_byte();
        Self { opcode, bytes }
    }

    pub const fn opcode(&self) -> Opcode {
        self.opcode
    }

    pub const fn as_bytes(&self) -> &[u8; REPORT_LEN] {
        &self.bytes
    }
}

/// Encodes the `0x0D` firmware info query (`[0x01, 0x0D, 0x00...]`).
pub fn encode_firmware_query() -> VerifiedReport {
    VerifiedReport::new(Opcode::FirmwareQuery, [0u8; REPORT_LEN])
}

/// Encodes the `0x0A` supported Lighting Effects & step counts query (`[0x01, 0x0A, 0x00...]`).
pub fn encode_effects_query() -> VerifiedReport {
    VerifiedReport::new(Opcode::EffectsQuery, [0u8; REPORT_LEN])
}

/// Encodes the `0x07` global Lighting packet.
///
/// Verified invariants (`docs/hardware/wire-protocol-verified.md`):
/// - `dir` (`p[12]`) is always `0x00`
/// - `on` (`p[14]`) is always `0x01` (`bright = 0` turns LEDs off)
/// - `colourful` (`p[16]`) is forced `0x00` on `Static (0)` and `Custom (10)`
/// - `ms` (`p[62..64]`) is `0x0000` on `Custom (10)`, otherwise `epoch_ms_low16.to_be_bytes()`
pub fn encode_lighting(lighting: &Lighting, epoch_ms_low16: u16) -> VerifiedReport {
    let mut buf = [0u8; REPORT_LEN];
    buf[5] = 0x0E; // Payload length (14 bytes: p[6..20])
    buf[6] = lighting.effect.wire_id();
    buf[7] = lighting.clamped_brightness();
    buf[8] = lighting.clamped_speed();
    buf[9] = lighting.color.r;
    buf[10] = lighting.color.g;
    buf[11] = lighting.color.b;
    buf[12] = 0x00; // dir (ignored by firmware; always 0x00)
    buf[13] = 0x00; // modeType
    buf[14] = 0x01; // on (ignored by firmware; always 0x01)
    buf[15] = 0x00; // update
    buf[16] = u8::from(lighting.effective_colourful());

    let ms = if lighting.effect == LightingEffect::Custom {
        0u16
    } else {
        epoch_ms_low16
    };
    let [ms_hi, ms_lo] = ms.to_be_bytes();
    buf[62] = ms_hi;
    buf[63] = ms_lo;

    VerifiedReport::new(Opcode::Lighting, buf)
}

/// Complete packet sequence for a software Factory Reset (`0x07` + 20× `0x18` + 50× `0x19`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryResetPackets {
    pub lighting: VerifiedReport,
    pub layer_bindings: Vec<VerifiedReport>,
    pub macro_clears: Vec<VerifiedReport>,
}

/// Encodes all 10 `0x18` packets for the factory default **Key Bindings** of a **Layer**.
///
/// Unbound **Physical Keys** carry their verified ABNT2 factory default HID usage
/// (`[0x00, usage, 0x00, 0x00]`, or `[0x01, 0x00, 0x00, 0x00]` for `Fn`); all 63 unused
/// matrix slots remain `[0x00, 0x00, 0x00, 0x00]`.
pub fn encode_factory_layer(layer: Layer) -> [VerifiedReport; LAYER_PACKETS_PER_LAYER] {
    let layer_byte = match layer {
        Layer::Base => BASE_LAYER_WIRE_ID,
        Layer::Fn => FN_LAYER_WIRE_ID,
    };

    let mut entries = [[0u8; 4]; MATRIX_SLOTS];
    for meta in &PHYSICAL_KEYS {
        entries[meta.pos as usize] = match meta.factory_hid_usage {
            Some(usage) => [0x00, usage, 0x00, 0x00],
            None => [0x01, 0x00, 0x00, 0x00],
        };
    }

    std::array::from_fn(|pkt_idx| {
        let start = pkt_idx * LAYER_ENTRIES_PER_FULL_PACKET;
        let count = (MATRIX_SLOTS - start).min(LAYER_ENTRIES_PER_FULL_PACKET);
        let len = (count * 4) as u8;

        let mut buf = [0u8; REPORT_LEN];
        buf[2] = layer_byte;
        buf[3] = 0x00;
        buf[4] = pkt_idx as u8;
        buf[5] = len;

        for (i, entry) in entries[start..start + count].iter().enumerate() {
            let off = 6 + i * 4;
            buf[off..off + 4].copy_from_slice(entry);
        }

        VerifiedReport::new(Opcode::LayerBindings, buf)
    })
}

/// Encodes the 5 zero-payload `0x19` packets that clear a single onboard **Macro Slot** (`0..=9`).
pub fn encode_macro_slot_clear(slot: u8) -> [VerifiedReport; MACRO_PACKETS_PER_SLOT] {
    assert!(
        slot < MACRO_SLOT_COUNT,
        "macro slot {slot} out of range (0..{MACRO_SLOT_COUNT})"
    );

    std::array::from_fn(|pkt_idx| {
        let mut buf = [0u8; REPORT_LEN];
        buf[2] = slot;
        buf[3] = 0x00;
        buf[4] = pkt_idx as u8;
        buf[5] = if pkt_idx + 1 < MACRO_PACKETS_PER_SLOT {
            MACRO_FULL_PACKET_LEN
        } else {
            MACRO_FINAL_PACKET_LEN
        };
        VerifiedReport::new(Opcode::Macro, buf)
    })
}

/// Encodes the complete verified software **Factory Reset** sequence:
/// `0x07` (`Wave`) + 20× `0x18` (Base + FN factory layers) + 50× `0x19` (all 10 Macro Slots cleared).
pub fn encode_factory_reset(epoch_ms_low16: u16) -> FactoryResetPackets {
    let lighting = encode_lighting(&Lighting::factory_default(), epoch_ms_low16);

    let mut layer_bindings = Vec::with_capacity(LAYER_PACKETS_PER_LAYER * 2);
    layer_bindings.extend(encode_factory_layer(Layer::Base));
    layer_bindings.extend(encode_factory_layer(Layer::Fn));

    let mut macro_clears = Vec::with_capacity((MACRO_SLOT_COUNT as usize) * MACRO_PACKETS_PER_SLOT);
    for slot in 0..MACRO_SLOT_COUNT {
        macro_clears.extend(encode_macro_slot_clear(slot));
    }

    FactoryResetPackets {
        lighting,
        layer_bindings,
        macro_clears,
    }
}

/// Matches a verified `0x19` Macro ACK reply (`r.len() > 1 && r[1] == 0x19`).
pub const fn is_macro_ack(report: &[u8]) -> bool {
    report.len() > 1 && report[1] == Opcode::Macro.wire_byte()
}

/// Parsed response to a `0x0D` firmware info query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirmwareInfo {
    pub raw_csv: String,
    pub model: String,
    pub version: Option<String>,
}

pub fn parse_firmware_reply(report: &[u8]) -> Option<FirmwareInfo> {
    if report.len() <= 6 || report[1] != Opcode::FirmwareQuery.wire_byte() {
        return None;
    }
    let payload = &report[6..];
    let end = payload
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(payload.len());
    let text = std::str::from_utf8(&payload[..end]).ok()?.trim();
    if text.is_empty() {
        return None;
    }

    let mut parts = text.split(',').map(str::trim).filter(|s| !s.is_empty());
    let model = parts.next()?.to_owned();
    let version = parts.next_back().map(ToOwned::to_owned);

    Some(FirmwareInfo {
        raw_csv: text.to_owned(),
        model,
        version,
    })
}

/// Parsed response to a `0x0A` lighting effects capability query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectsCapabilities {
    pub effects: Vec<LightingEffect>,
    pub raw_effect_ids: Vec<u8>,
    pub speed_steps: u8,
    pub bright_steps: u8,
}

const DEFAULT_STEP_FALLBACK: u8 = 5;

pub fn parse_effects_reply(report: &[u8]) -> Option<EffectsCapabilities> {
    if report.len() <= 6 || report[1] != Opcode::EffectsQuery.wire_byte() {
        return None;
    }

    let payload = &report[6..];
    let mut raw_effect_ids = Vec::new();
    let mut idx = 0;
    let mut found_sentinel = false;

    while idx < payload.len() {
        let byte = payload[idx];
        if byte == 0xA5 || byte == 0x5A {
            found_sentinel = true;
            break;
        }
        raw_effect_ids.push(byte);
        idx += 1;
    }

    if !found_sentinel {
        return None;
    }

    // Skip one or more consecutive sentinel bytes (e.g. [..., 0xA5, 0x5A, speed, bright])
    while idx < payload.len() && (payload[idx] == 0xA5 || payload[idx] == 0x5A) {
        idx += 1;
    }

    let raw_speed = payload.get(idx).copied().unwrap_or(0);
    let raw_bright = payload.get(idx + 1).copied().unwrap_or(0);

    let speed_steps = if raw_speed == 0 {
        DEFAULT_STEP_FALLBACK
    } else {
        raw_speed
    };
    let bright_steps = if raw_bright == 0 {
        DEFAULT_STEP_FALLBACK
    } else {
        raw_bright
    };

    let effects = raw_effect_ids
        .iter()
        .copied()
        .filter_map(LightingEffect::from_wire_id)
        .collect();

    Some(EffectsCapabilities {
        effects,
        raw_effect_ids,
        speed_steps,
        bright_steps,
    })
}
