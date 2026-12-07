//! Board-independent parts of the PRO hardware port.
#![no_std]

use pro_gps_core::{Date, Time};
pub mod storage;
pub mod calibration;
pub mod ptt;
pub mod manual_tx;
pub mod clock;
pub mod message;
pub mod local_time;
pub mod tx_audio;
pub mod boot_fade;
pub mod backlight;
pub mod menu_radio;
pub mod launcher;
pub mod aprs;
pub mod boot_tune;
pub mod indicators;
pub mod channel_state;

/// Published PRO stock voltage routine0x08008380, displayed as volts by its
/// caller0x08014fc4. Stock resolution is0.1V; preserve its low/high behavior.
pub fn battery_voltage_cv(raw: u16) -> Option<u16> {
    if raw > 4095 { return None; }
    let decivolts = 58 + raw.saturating_sub(1552) / 26;
    Some(if decivolts > 82 { 840 } else { decivolts * 10 })
}

/// Battery icon levels from published PRO stock routine 0x080065f4.
/// These are raw 12-bit ADC thresholds, not PLUS calibration or voltage units.
pub fn battery_bars(raw: u16) -> Option<u8> {
    if raw > 4095 {
        return None;
    }
    Some(match raw {
        0..=0x648 => 0,
        0x649..=0x730 => 1,
        0x731..=0x7b0 => 2,
        0x7b1..=0x810 => 3,
        _ => 4,
    })
}

/// Fixed-capacity serial queue. Overflow discards the partial stream rather
/// than joining the tail of one NMEA sentence to the beginning of another.
pub struct ByteQueue<const N: usize> {
    data: [u8; N],
    head: usize,
    len: usize,
}
impl<const N: usize> Default for ByteQueue<N> {
    fn default() -> Self {
        Self::new()
    }
}
impl<const N: usize> ByteQueue<N> {
    pub const fn new() -> Self {
        Self {
            data: [0; N],
            head: 0,
            len: 0,
        }
    }
    pub fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }
    pub fn push(&mut self, byte: u8) -> bool {
        if N == 0 || self.len == N {
            self.clear();
            return false;
        }
        self.data[(self.head + self.len) % N] = byte;
        self.len += 1;
        true
    }
    pub fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let byte = self.data[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(byte)
    }
}

/// RF serial bus from published PRO read/write routines (E2/E3, MSB first).
pub trait TwoWire {
    fn start(&mut self);
    fn stop(&mut self);
    fn write(&mut self, byte: u8) -> bool;
    fn read(&mut self, acknowledge: bool) -> u8;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoAcknowledgement;

pub fn rf_write(bus: &mut impl TwoWire, reg: u8, value: u16) -> Result<(), NoAcknowledgement> {
    bus.start();
    let result = (|| {
        for byte in [0xe2, reg, (value >> 8) as u8, value as u8] {
            if !bus.write(byte) {
                return Err(NoAcknowledgement);
            }
        }
        Ok(())
    })();
    bus.stop();
    result
}

pub fn rf_read(bus: &mut impl TwoWire, reg: u8) -> Result<u16, NoAcknowledgement> {
    bus.start();
    let result = (|| {
        if !bus.write(0xe2) || !bus.write(reg) {
            return Err(NoAcknowledgement);
        }
        bus.start();
        if !bus.write(0xe3) {
            return Err(NoAcknowledgement);
        }
        Ok(u16::from_be_bytes([bus.read(true), bus.read(false)]))
    })();
    bus.stop();
    result
}

/// Convert a stock 48-byte channel into the unchanged PLUS 32-byte wire record.
/// Empty/inactive entries stay empty; unsupported tone/modulation data is not
/// silently claimed to have been migrated. TX is blank in this RX-only build.
pub fn stock_channel(raw: &[u8; 48], active: bool, scan: bool) -> [u8; 32] {
    let valid_bcd = raw[..4].iter().all(|b| b >> 4 < 10 && b & 15 < 10);
    if !active || !valid_bcd || raw[..4] == [0; 4] {
        return [0xff; 32];
    }
    let mut out = [0; 32];
    out[..4].copy_from_slice(&raw[..4]);
    out[4..8].fill(0xff); // No transmitter until PRO calibration is established.
    out[14] = 0; // Low power in PLUS encoding.
    out[15] = if raw[16] & 4 == 0 { 0x40 } else { 0 };
    if scan {
        out[15] |= 0x04;
    }
    for (dst, src) in out[20..32].iter_mut().zip(&raw[32..44]) {
        *dst = if (32..127).contains(src) { *src } else { 0 };
    }
    out
}

/// GPS UTC to Unix seconds. Checked against the u32 ABI range; leap-second
/// reports and dates outside that range do not wrap into a plausible time.
pub fn unix_seconds(date: Date, time: Time) -> Option<u32> {
    if date.year < 1970
        || date.month == 0
        || date.month > 12
        || time.hour > 23
        || time.minute > 59
        || time.second > 59
    {
        return None;
    }
    let leap = |y: u16| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let lengths = [
        31,
        if leap(date.year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if date.day == 0 || date.day > lengths[date.month as usize - 1] {
        return None;
    }
    let mut days = 0u64;
    for y in 1970..date.year {
        days += if leap(y) { 366 } else { 365 };
    }
    for &d in &lengths[..date.month as usize - 1] {
        days += d as u64;
    }
    days += date.day as u64 - 1;
    let seconds =
        days * 86400 + time.hour as u64 * 3600 + time.minute as u64 * 60 + time.second as u64;
    u32::try_from(seconds).ok()
}

/// The PLUS app ABI uses the2000 epoch, not Unix1970.
pub fn app_utc_seconds(date: Date, time: Time) -> Option<u32> {
    unix_seconds(date, time)?.checked_sub(946_684_800)
}

#[cfg(test)]
mod tests {
    #[test]
    fn pro_voltage_matches_stock_edges_and_rejects_invalid_adc() {
        for (raw, cv) in [(0,580),(1552,580),(1577,580),(1578,590),
            (1608,600),(2068,770),(2070,770),(2153,810),(2201,820),(2202,840),(4095,840)] {
            assert_eq!(super::battery_voltage_cv(raw),Some(cv));
        }
        assert_eq!(super::battery_voltage_cv(4096),None);
        assert_eq!(super::battery_voltage_cv(u16::MAX),None);
    }
    #[test]
    fn pro_battery_threshold_edges_and_invalid_adc() {
        for (raw, bars) in [(0, 0), (1608, 0), (1609, 1), (1840, 1), (1841, 2),
                            (1968, 2), (1969, 3), (2064, 3), (2065, 4), (4095, 4)] {
            assert_eq!(super::battery_bars(raw), Some(bars));
        }
        assert_eq!(super::battery_bars(4096), None);
        assert_eq!(super::battery_bars(u16::MAX), None);
    }
    extern crate std;
    use super::*;
    use std::vec::Vec;
    #[derive(Debug, PartialEq)]
    enum Op {
        Start,
        Stop,
        Write(u8),
        Read(bool),
    }
    struct Bus {
        ops: Vec<Op>,
        fail: Option<usize>,
        writes: usize,
    }
    impl TwoWire for Bus {
        fn start(&mut self) {
            self.ops.push(Op::Start);
        }
        fn stop(&mut self) {
            self.ops.push(Op::Stop);
        }
        fn write(&mut self, b: u8) -> bool {
            self.ops.push(Op::Write(b));
            self.writes += 1;
            self.fail != Some(self.writes)
        }
        fn read(&mut self, ack: bool) -> u8 {
            self.ops.push(Op::Read(ack));
            if ack {
                0x48
            } else {
                0x29
            }
        }
    }
    fn bus() -> Bus {
        Bus {
            ops: Vec::new(),
            fail: None,
            writes: 0,
        }
    }
    #[test]
    fn queue_wrap_and_overflow_discard_partial_stream() {
        let mut q = ByteQueue::<3>::new();
        assert_eq!(q.pop(), None);
        assert!(q.push(1));
        assert!(q.push(2));
        assert_eq!(q.pop(), Some(1));
        assert!(q.push(3));
        assert!(q.push(4));
        assert_eq!(q.pop(), Some(2));
        assert!(q.push(5));
        assert!(!q.push(6));
        assert_eq!(q.pop(), None);
        assert!(q.push(7));
        assert_eq!(q.pop(), Some(7));
        assert!(!ByteQueue::<0>::new().push(1));
    }
    #[test]
    fn write_order() {
        let mut b = bus();
        assert_eq!(rf_write(&mut b, 0x30, 0xbff1), Ok(()));
        assert_eq!(
            b.ops,
            [
                Op::Start,
                Op::Write(0xe2),
                Op::Write(0x30),
                Op::Write(0xbf),
                Op::Write(0xf1),
                Op::Stop
            ]
        );
    }
    #[test]
    fn read_repeated_start_and_last_nack() {
        let mut b = bus();
        assert_eq!(rf_read(&mut b, 0), Ok(0x4829));
        assert_eq!(
            b.ops,
            [
                Op::Start,
                Op::Write(0xe2),
                Op::Write(0),
                Op::Start,
                Op::Write(0xe3),
                Op::Read(true),
                Op::Read(false),
                Op::Stop
            ]
        );
    }
    #[test]
    fn nack_always_stops_and_short_circuits() {
        for fail in 1..=4 {
            let mut b = bus();
            b.fail = Some(fail);
            assert!(rf_write(&mut b, 0x30, 0xbff1).is_err());
            assert_eq!(b.ops.last(), Some(&Op::Stop));
            assert_eq!(b.writes, fail);
        }
        for fail in 1..=3 {
            let mut b = bus();
            b.fail = Some(fail);
            assert!(rf_read(&mut b, 0).is_err());
            assert_eq!(b.ops.last(), Some(&Op::Stop));
            assert!(!b.ops.iter().any(|op| matches!(op, Op::Read(_))));
        }
    }
    #[test]
    fn inactive_or_corrupt_channels_are_empty() {
        assert_eq!(stock_channel(&[0xff; 48], true, true), [0xff; 32]);
        let mut raw = [0; 48];
        raw[..4].copy_from_slice(&[0, 0, 0x65, 0x14]);
        assert_eq!(stock_channel(&raw, false, true), [0xff; 32]);
        raw[1] = 0xfa;
        assert_eq!(stock_channel(&raw, true, true), [0xff; 32]);
    }
    #[test]
    fn channel_is_rx_only_and_names_are_bounded() {
        let mut raw = [0; 48];
        raw[..4].copy_from_slice(&[0, 0, 0x65, 0x14]);
        raw[16] = 4;
        raw[32..36].copy_from_slice(b"TEST");
        let out = stock_channel(&raw, true, true);
        assert_eq!(&out[..4], &raw[..4]);
        assert_eq!(&out[4..8], &[0xff; 4]);
        assert_eq!(&out[20..24], b"TEST");
        assert_eq!(out[15], 0x04);
    }
    #[test]
    fn application_utc_uses_the_2000_epoch() {
        let midnight = Time {
            hour: 0,
            minute: 0,
            second: 0,
        };
        assert_eq!(
            app_utc_seconds(
                Date {
                    year: 2000,
                    month: 1,
                    day: 1
                },
                midnight
            ),
            Some(0)
        );
        assert_eq!(
            app_utc_seconds(
                Date {
                    year: 2026,
                    month: 12,
                    day: 6
                },
                midnight
            ),
            Some(849830400)
        );
        assert_eq!(
            app_utc_seconds(
                Date {
                    year: 1999,
                    month: 12,
                    day: 31
                },
                midnight
            ),
            None
        );
    }
    #[test]
    fn utc_epoch_leap_and_overflow() {
        let midnight = Time {
            hour: 0,
            minute: 0,
            second: 0,
        };
        assert_eq!(
            unix_seconds(
                Date {
                    year: 1970,
                    month: 1,
                    day: 1
                },
                midnight
            ),
            Some(0)
        );
        assert_eq!(
            unix_seconds(
                Date {
                    year: 2000,
                    month: 3,
                    day: 1
                },
                midnight
            ),
            Some(951868800)
        );
        assert_eq!(
            unix_seconds(
                Date {
                    year: 2026,
                    month: 12,
                    day: 6
                },
                midnight
            ),
            Some(1796515200)
        );
        assert_eq!(
            unix_seconds(
                Date {
                    year: 2100,
                    month: 2,
                    day: 29
                },
                midnight
            ),
            None
        );
        assert_eq!(
            unix_seconds(
                Date {
                    year: 2200,
                    month: 1,
                    day: 1
                },
                midnight
            ),
            None
        );
    }
}
