//! Deep `KeyboardSession` module encapsulating handshake probing and Lighting Apply.
//!
//! Invariant: any `HidError` closes the underlying `HidTransport` handle before returning.

use std::time::Duration;

use hhailstorm_core::domain::Lighting;
use hhailstorm_core::protocol::{
    EffectsCapabilities, FirmwareInfo, Opcode, encode_effects_query, encode_firmware_query,
    encode_lighting, parse_effects_reply, parse_firmware_reply,
};

use crate::transport::{Clock, DeviceInfo, HidError, HidTransport, MAX_READ_TIMEOUT};

const MAX_QUERY_READ_ATTEMPTS: usize = 4;
const POST_LIGHTING_SLEEP: Duration = Duration::from_millis(30);

pub struct KeyboardSession<T: HidTransport, C: Clock> {
    transport: T,
    clock: C,
}

impl<T: HidTransport, C: Clock> KeyboardSession<T, C> {
    pub fn new(transport: T, clock: C) -> Self {
        Self { transport, clock }
    }

    pub fn is_open(&self) -> bool {
        self.transport.is_open()
    }

    pub fn disconnect(&mut self) {
        self.transport.close();
    }

    /// Detects and opens the Keyboard, then probes firmware (`0x0D`) and capabilities (`0x0A`)
    /// without writing any configuration to onboard memory.
    pub fn probe(&mut self) -> Result<DeviceInfo, HidError> {
        let path = self.transport.detect_and_open()?;

        let result = (|| -> Result<DeviceInfo, HidError> {
            let firmware = self.query_firmware()?;
            let capabilities = self.query_effects()?;
            Ok(DeviceInfo {
                path,
                firmware,
                capabilities,
            })
        })();

        if result.is_err() {
            self.transport.close();
        }
        result
    }

    /// Writes a verified `0x07` global Lighting packet and waits 30 ms.
    pub fn apply_lighting(&mut self, lighting: &Lighting) -> Result<(), HidError> {
        if !self.transport.is_open() {
            return Err(HidError::Disconnected);
        }

        let report = encode_lighting(lighting, self.clock.epoch_ms_low16());
        if let Err(err) = self.transport.write_report(&report) {
            self.transport.close();
            return Err(err);
        }

        self.clock.sleep(POST_LIGHTING_SLEEP);
        Ok(())
    }

    fn query_firmware(&mut self) -> Result<FirmwareInfo, HidError> {
        self.transport.drain_input()?;
        self.transport.write_report(&encode_firmware_query())?;

        for _ in 0..MAX_QUERY_READ_ATTEMPTS {
            let Some(raw) = self.transport.read_report(MAX_READ_TIMEOUT)? else {
                return Err(HidError::Timeout {
                    opcode: Opcode::FirmwareQuery,
                });
            };
            if let Some(info) = parse_firmware_reply(&raw) {
                return Ok(info);
            }
        }

        Err(HidError::UnexpectedReply {
            opcode: Opcode::FirmwareQuery,
        })
    }

    fn query_effects(&mut self) -> Result<EffectsCapabilities, HidError> {
        self.transport.drain_input()?;
        self.transport.write_report(&encode_effects_query())?;

        for _ in 0..MAX_QUERY_READ_ATTEMPTS {
            let Some(raw) = self.transport.read_report(MAX_READ_TIMEOUT)? else {
                return Err(HidError::Timeout {
                    opcode: Opcode::EffectsQuery,
                });
            };
            if let Some(caps) = parse_effects_reply(&raw) {
                return Ok(caps);
            }
        }

        Err(HidError::UnexpectedReply {
            opcode: Opcode::EffectsQuery,
        })
    }
}
