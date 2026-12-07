//! PLUS custom programmer wire protocol, extracted for reuse by the PRO port.
//! No serial or storage access. This does not implement a stock-radio adapter.
#![no_std]
#![forbid(unsafe_code)]

pub mod frame;

pub const HANDSHAKE: &[u8] = b"PROGRAMBF-5RH";
pub const ACK: u8 = 0x06;
pub const BAUD_RATE: u32 = 115200;
pub const CHANNEL_BYTES: usize = 32;
pub const CHANNEL_COUNT: usize = 1000;
pub const BAND_COUNT: usize = 16;
pub const RECORD_COUNT: usize = CHANNEL_COUNT + BAND_COUNT;

#[derive(Debug, PartialEq, Eq)]
pub enum EncodeError {
    PayloadTooLarge,
    OutputTooSmall,
}

pub fn encode_checked(
    out: &mut [u8],
    command: u8,
    address: u16,
    data: &[u8],
) -> Result<usize, EncodeError> {
    if data.len() > frame::MAX_DATA {
        return Err(EncodeError::PayloadTooLarge);
    }
    if out.len() < data.len() + 8 {
        return Err(EncodeError::OutputTooSmall);
    }
    Ok(frame::encode(out, command, address, data))
}

#[derive(Default)]
pub struct HandshakeDetector {
    matched: usize,
}

impl HandshakeDetector {
    pub const fn new() -> Self {
        Self { matched: 0 }
    }
    pub fn feed(&mut self, byte: u8) -> bool {
        if byte == HANDSHAKE[self.matched] {
            self.matched += 1;
            if self.matched == HANDSHAKE.len() {
                self.matched = 0;
                return true;
            }
        } else {
            self.matched = usize::from(byte == HANDSHAKE[0]);
        }
        false
    }
}

pub fn crc16_xmodem(bytes: &[u8]) -> u16 {
    let mut crc = 0u16;
    for &byte in bytes {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}
