//! Live-verified USB HID wire protocol codecs and compile-time opcode allowlist.
//!
//! Safety invariant: `VerifiedReport` can ONLY be constructed inside this module and only
//! with a closed `Opcode` variant (`0x07`, `0x09`, `0x0A`, `0x0D`, `0x18`, `0x19`), making
//! unverified / MCU-hanging opcodes unrepresentable at compile time.

use std::collections::HashMap;

use uuid::Uuid;

use crate::domain::{
    KeyBinding, KeyBindingError, Layer, Lighting, LightingEffect, MAX_MACRO_SLOTS, Macro,
    MacroError, MacroEvent, MacroInput, MacroLibrary, PerKeyMap, ProfileLayers,
};
use crate::matrix::{MATRIX_SLOTS, PHYSICAL_KEYS, PhysicalKey};

pub const REPORT_LEN: usize = 64;
pub const REPORT_ID: u8 = 0x01;
pub const PER_KEY_PACKET_COUNT: usize = 8;
const PER_KEY_SLOTS_PER_PACKET: usize = 18;
pub const LAYER_PACKETS_PER_LAYER: usize = 10;
pub const LAYER_TOTAL_PACKETS: usize = LAYER_PACKETS_PER_LAYER * 2;
pub const LAYER_ENTRIES_PER_FULL_PACKET: usize = 14;
pub const LAYER_ENTRIES_LAST_PACKET: usize = 6;
pub const MACRO_PACKETS_PER_SLOT: usize = 5;
pub const MACRO_TOTAL_PACKETS: usize = MAX_MACRO_SLOTS * MACRO_PACKETS_PER_SLOT;
pub const MACRO_BLOCK_LEN: usize = 256;
pub const MACRO_HEADER_LEN: usize = 8;
pub const MACRO_FULL_PACKET_PAYLOAD_LEN: usize = 0x3A;
pub const MACRO_LAST_PACKET_PAYLOAD_LEN: usize = 0x18;

pub const VENDOR_ID: u16 = 0x4A4C;
pub const PRODUCT_ID: u16 = 0xE987;
pub const CONTROL_INTERFACE: i32 = 2;
pub const CONTROL_USAGE_PAGE: u16 = 0xFF1B;
pub const CONTROL_USAGE: u16 = 0x0091;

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

/// Encodes all 8 `0x09` Per-Key RGB packets covering the 132-slot matrix (`slot = 0`).
///
/// Verified wire layout:
/// - `n = 0..=6`: `len = 54` (`18` slots × 3 RGB bytes)
/// - `n = 7`: `len = 18` (`6` slots × 3 RGB bytes)
/// - All 63 unused matrix slots are guaranteed `[0, 0, 0]`.
pub fn encode_per_key_rgb(map: &PerKeyMap) -> [VerifiedReport; PER_KEY_PACKET_COUNT] {
    let mut matrix = [[0u8; 3]; MATRIX_SLOTS];
    for meta in &PHYSICAL_KEYS {
        if let Some(color) = map.get(meta.key) {
            matrix[usize::from(meta.pos)] = [color.r, color.g, color.b];
        }
    }

    std::array::from_fn(|n| {
        let start = n * PER_KEY_SLOTS_PER_PACKET;
        let count = (MATRIX_SLOTS - start).min(PER_KEY_SLOTS_PER_PACKET);
        let payload_len = count * 3;
        let mut buf = [0u8; REPORT_LEN];
        buf[2] = 0x00; // slot = 0 (live-verified onboard slot)
        buf[3] = 0x00;
        buf[4] = n as u8;
        buf[5] = payload_len as u8;

        for (slot_idx, rgb) in matrix[start..start + count].iter().enumerate() {
            let offset = 6 + slot_idx * 3;
            buf[offset..offset + 3].copy_from_slice(rgb);
        }

        VerifiedReport::new(Opcode::PerKeyRgb, buf)
    })
}

/// Encodes all 20 `0x18` Key Binding reports: 10 packets for Base Layer (`LAYER = 0x00`)
/// followed by 10 packets for FN Layer (`LAYER = 0x02`).
///
/// Verified invariants (`docs/hardware/wire-protocol-verified.md`):
/// - `9 × 14` entries (`LEN = 0x38`) + `1 × 6` entries (`LEN = 0x18`) per layer
/// - Unbound Physical Keys on BOTH layers carry their verified ABNT2 factory `Dec` default
///   (including `]` = `0x32`, `/` = `0x87`, and `[0x01, 0, 0, 0]` for physical `Fn`)
/// - Firmware-reserved FN Layer keys always encode factory default
/// - Disabled keys and all 63 unused matrix slots encode `[0x00, 0x00, 0x00, 0x00]`
pub fn encode_layer_bindings(
    layers: &ProfileLayers,
) -> Result<[VerifiedReport; LAYER_TOTAL_PACKETS], KeyBindingError> {
    layers.validate()?;

    let mut macro_slots: HashMap<(Layer, PhysicalKey), u8> = HashMap::new();
    for (slot, (layer, key, _)) in layers.macro_slot_assignments().into_iter().enumerate() {
        macro_slots.insert((layer, key), slot as u8);
    }

    let mut reports = Vec::with_capacity(LAYER_TOTAL_PACKETS);
    for layer in [Layer::Base, Layer::Fn] {
        let mut table = [[0u8; 4]; MATRIX_SLOTS];
        for meta in &PHYSICAL_KEYS {
            let entry = if layer == Layer::Fn && meta.factory_fn_reserved {
                factory_default_entry(meta.key)
            } else {
                let binding = layers.binding(layer, meta.key);
                let slot = macro_slots.get(&(layer, meta.key)).copied();
                encode_entry(meta.key, &binding, slot)
            };
            table[usize::from(meta.pos)] = entry;
        }

        for pkt_idx in 0..LAYER_PACKETS_PER_LAYER {
            let entry_count = if pkt_idx < LAYER_PACKETS_PER_LAYER - 1 {
                LAYER_ENTRIES_PER_FULL_PACKET
            } else {
                LAYER_ENTRIES_LAST_PACKET
            };
            let start_pos = pkt_idx * LAYER_ENTRIES_PER_FULL_PACKET;
            let payload_len = (entry_count * 4) as u8;

            let mut buf = [0u8; REPORT_LEN];
            buf[2] = layer.wire_byte();
            buf[3] = 0x00;
            buf[4] = pkt_idx as u8;
            buf[5] = payload_len;

            for i in 0..entry_count {
                let offset = 6 + i * 4;
                buf[offset..offset + 4].copy_from_slice(&table[start_pos + i]);
            }

            reports.push(VerifiedReport::new(Opcode::LayerBindings, buf));
        }
    }

    Ok(reports
        .try_into()
        .expect("2 layers x 10 packets == LAYER_TOTAL_PACKETS"))
}

const fn factory_default_entry(key: PhysicalKey) -> [u8; 4] {
    match key.factory_hid_usage() {
        Some(dec) => [0x00, dec, 0x00, 0x00],
        None => [0x01, 0x00, 0x00, 0x00],
    }
}

fn encode_entry(key: PhysicalKey, binding: &KeyBinding, macro_slot: Option<u8>) -> [u8; 4] {
    match binding {
        KeyBinding::Default => factory_default_entry(key),
        KeyBinding::Disabled => [0x00, 0x00, 0x00, 0x00],
        KeyBinding::Standard { usage } => [0x00, *usage, 0x00, 0x00],
        KeyBinding::Fn => [0x01, 0x00, 0x00, 0x00],
        KeyBinding::Combo { modifiers, usage } => match modifiers.second() {
            None => [0x13, modifiers.first().usage(), *usage, 0x00],
            Some(mod2) => [0x13, modifiers.first().usage(), mod2.usage(), *usage],
        },
        KeyBinding::Media { action } => [0x07, action.witmod_code(), 0x00, 0x00],
        KeyBinding::Mouse { action } => action.wire_entry(),
        KeyBinding::Macro { .. } => {
            let key_dec = key.factory_hid_usage().unwrap_or(0xF6);
            let slot = macro_slot.unwrap_or(0);
            [0x10, key_dec, slot, 0x00]
        }
    }
}

/// Encoded active onboard Macro Slot (`0..10`) paired with its deterministic trigger key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedMacroSlot {
    pub slot: u8,
    pub layer: Layer,
    pub key: PhysicalKey,
    pub macro_id: Uuid,
    pub packets: [VerifiedReport; MACRO_PACKETS_PER_SLOT],
}

/// Complete deterministic Macro Slot packing for a full-Profile Apply:
/// active `0x19` slots (`0..used`) plus zero-clear `0x19` packets for unused slots (`used..10`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedMacroSlots {
    pub active_slots: Vec<PackedMacroSlot>,
    pub clear_slots: Vec<[VerifiedReport; MACRO_PACKETS_PER_SLOT]>,
}

impl PackedMacroSlots {
    pub fn used_slots(&self) -> usize {
        self.active_slots.len()
    }
}

/// Encodes one Macro into 5 `0x19` packets covering a 256-byte block (`LEN = 0x3A × 4, 0x18`).
///
/// Verified hardware invariants (`docs/hardware/wire-protocol-verified.md` §3):
/// - 8-byte header: `[0x00, mode_0_based, 0x00, (events.len() * 4) as u8, 0x00, repeat, 0x00, 0x00]`
/// - 4-byte event record: `[code, (pressed << 4) | is_mouse, wait_hi, wait_lo]`
/// - Post-event delays are **plain `u16` big-endian milliseconds** clamped to `0..=9999` (never BCD).
pub fn encode_macro_slot(
    slot: u8,
    macro_def: &Macro,
) -> Result<[VerifiedReport; MACRO_PACKETS_PER_SLOT], MacroError> {
    if usize::from(slot) >= MAX_MACRO_SLOTS {
        return Err(MacroError::SlotOutOfRange(slot));
    }
    macro_def.validate()?;
    let (mode_byte, repeat) = macro_def.playback_mode.wire_mode_and_repeat()?;

    let mut block = [0u8; MACRO_BLOCK_LEN];
    block[1] = mode_byte;
    block[3] = (macro_def.events.len() * 4) as u8;
    block[5] = repeat;

    for (idx, event) in macro_def.events.iter().enumerate() {
        let offset = MACRO_HEADER_LEN + idx * 4;
        let (code, is_mouse) = match event.input {
            MacroInput::Key { usage } => (usage, 0x00u8),
            MacroInput::Mouse { button } => (button.wire_code(), 0x01u8),
        };
        let event_type = (u8::from(event.pressed) << 4) | is_mouse;
        let clamped_delay = MacroEvent::clamp_delay(event.delay_ms);
        let [wait_hi, wait_lo] = clamped_delay.to_be_bytes();
        block[offset] = code;
        block[offset + 1] = event_type;
        block[offset + 2] = wait_hi;
        block[offset + 3] = wait_lo;
    }

    Ok(chunk_macro_block(slot, &block))
}

/// Encodes 5 all-zero `0x19` packets to clear an unused onboard Macro Slot (`0..10`).
pub fn encode_macro_clear_slot(
    slot: u8,
) -> Result<[VerifiedReport; MACRO_PACKETS_PER_SLOT], MacroError> {
    if usize::from(slot) >= MAX_MACRO_SLOTS {
        return Err(MacroError::SlotOutOfRange(slot));
    }
    Ok(chunk_macro_block(slot, &[0u8; MACRO_BLOCK_LEN]))
}

/// Deterministically packs up to 10 Macro Slots scanning Base Layer then FN Layer in ascending
/// matrix `pos` order, and generates zero-clear packets for all unused slots `used..10`.
pub fn pack_profile_macros(
    layers: &ProfileLayers,
    macros: &MacroLibrary,
) -> Result<PackedMacroSlots, MacroError> {
    let assignments = layers.macro_slot_assignments();
    if assignments.len() > MAX_MACRO_SLOTS {
        return Err(MacroError::TooManyMacroSlots {
            count: assignments.len(),
        });
    }

    let mut active_slots = Vec::with_capacity(assignments.len());
    for (slot_idx, (layer, key, macro_id)) in assignments.into_iter().enumerate() {
        let macro_def = macros
            .get(macro_id)
            .ok_or(MacroError::MissingMacro { macro_id })?;
        let slot = slot_idx as u8;
        let packets = encode_macro_slot(slot, macro_def)?;
        active_slots.push(PackedMacroSlot {
            slot,
            layer,
            key,
            macro_id,
            packets,
        });
    }

    let mut clear_slots = Vec::with_capacity(MAX_MACRO_SLOTS - active_slots.len());
    for slot_idx in active_slots.len()..MAX_MACRO_SLOTS {
        clear_slots.push(encode_macro_clear_slot(slot_idx as u8)?);
    }

    Ok(PackedMacroSlots {
        active_slots,
        clear_slots,
    })
}

/// Complete packet sequence for a software Factory Reset (`0x07` + 20× `0x18` + 50× `0x19`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryResetPackets {
    pub lighting: VerifiedReport,
    pub layer_bindings: [VerifiedReport; LAYER_TOTAL_PACKETS],
    pub macro_clears: Vec<VerifiedReport>,
}

/// Encodes the complete verified software **Factory Reset** sequence:
/// `0x07` (`Wave`) + 20× `0x18` (Base + FN factory layers) + 50× `0x19` (all 10 Macro Slots cleared).
pub fn encode_factory_reset(epoch_ms_low16: u16) -> FactoryResetPackets {
    let lighting = encode_lighting(&Lighting::factory_default(), epoch_ms_low16);
    let layer_bindings =
        encode_layer_bindings(&ProfileLayers::default()).expect("factory layers are valid");
    let mut macro_clears = Vec::with_capacity(MACRO_TOTAL_PACKETS);
    for slot in 0..MAX_MACRO_SLOTS {
        macro_clears.extend(
            encode_macro_clear_slot(slot as u8).expect("slot index in 0..MAX_MACRO_SLOTS is valid"),
        );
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

fn chunk_macro_block(
    slot: u8,
    block: &[u8; MACRO_BLOCK_LEN],
) -> [VerifiedReport; MACRO_PACKETS_PER_SLOT] {
    std::array::from_fn(|n| {
        let offset = n * MACRO_FULL_PACKET_PAYLOAD_LEN;
        let payload_len = if n < MACRO_PACKETS_PER_SLOT - 1 {
            MACRO_FULL_PACKET_PAYLOAD_LEN
        } else {
            MACRO_LAST_PACKET_PAYLOAD_LEN
        };
        let mut buf = [0u8; REPORT_LEN];
        buf[2] = slot;
        buf[3] = 0x00;
        buf[4] = n as u8;
        buf[5] = payload_len as u8;
        buf[6..6 + payload_len].copy_from_slice(&block[offset..offset + payload_len]);
        VerifiedReport::new(Opcode::Macro, buf)
    })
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
