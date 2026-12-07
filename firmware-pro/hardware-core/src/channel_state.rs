//! Power-cut-safe persistence of the selected channel/VFO mode, channel
//! number, modulation and A/B side.
//!
//! The PLUS base saved this record only from its soft power key. The PRO's
//! volume knob cuts power directly, so the record is instead saved once the
//! state has been stable for `SAVE_DELAY_MS` (not per keypress while scrolling;
//! the wear-leveled region also skips identical records).
//!
//! Record (8 bytes, unchanged layout): side `h` uses bytes `3h` (1 = channel
//! mode), `3h+1..3h+3` (little-endian channel number) and `6+h` (modulation).
//! Bit 7 of byte 6, previously always zero, now holds the selected side, so
//! older records load as side A.

pub const BYTES: usize = 8;
/// Byte 6 bit carrying the selected (master) side.
pub const MASTER_FLAG: u8 = 0x80;
/// Stable time before an automatic save.
pub const SAVE_DELAY_MS: u32 = 2000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideState {
    pub channel_mode: bool,
    pub number: u16,
    /// Raw modulation code (0..=0x7f).
    pub modulation: u8,
}

pub fn encode(sides: [SideState; 2], master: usize) -> [u8; BYTES] {
    let mut buf = [0u8; BYTES];
    for (half, s) in sides.iter().enumerate() {
        buf[half * 3] = s.channel_mode as u8;
        buf[half * 3 + 1..half * 3 + 3].copy_from_slice(&s.number.to_le_bytes());
        buf[6 + half] = s.modulation & !MASTER_FLAG;
    }
    if master == 1 {
        buf[6] |= MASTER_FLAG;
    }
    buf
}

pub fn decode(buf: &[u8; BYTES]) -> ([SideState; 2], usize) {
    let side = |half: usize| SideState {
        channel_mode: buf[half * 3] != 0,
        number: u16::from_le_bytes([buf[half * 3 + 1], buf[half * 3 + 2]]),
        modulation: buf[6 + half] & !MASTER_FLAG,
    };
    ([side(0), side(1)], usize::from(buf[6] & MASTER_FLAG != 0))
}

/// Decides when the current record must be written.
#[derive(Clone, Copy, Debug)]
pub struct Saver {
    saved: Option<[u8; BYTES]>,
    pending: Option<([u8; BYTES], u32)>,
}

impl Saver {
    /// `saved`: the record currently stored, if any.
    pub const fn new(saved: Option<[u8; BYTES]>) -> Self {
        Saver { saved, pending: None }
    }

    /// The record to write now, if `current` differs from storage and has been
    /// unchanged for `SAVE_DELAY_MS`. `busy` (TX, scanning) defers the write.
    /// Call `stored` after writing.
    pub fn poll(&mut self, current: [u8; BYTES], now_ms: u32, busy: bool) -> Option<[u8; BYTES]> {
        if self.saved == Some(current) {
            self.pending = None;
            return None;
        }
        match self.pending {
            Some((bytes, since)) if bytes == current => {
                (!busy && now_ms.wrapping_sub(since) >= SAVE_DELAY_MS).then_some(current)
            }
            _ => {
                self.pending = Some((current, now_ms));
                None
            }
        }
    }

    /// Record a write (automatic or explicit).
    pub fn stored(&mut self, bytes: [u8; BYTES]) {
        self.saved = Some(bytes);
        self.pending = None;
    }
}
