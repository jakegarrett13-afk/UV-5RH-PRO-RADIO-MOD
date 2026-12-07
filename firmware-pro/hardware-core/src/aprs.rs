//! APRS uncompressed positions in AX.25 UI frames, then HDLC/NRZI Bell 202.
//! APRS101 chapter 3/6/8; reflected CRC-16/X.25, LSB first, no heap.
use core::fmt::{self, Write};
use pro_gps_core::Navigation;
pub const CONFIG_BYTES: usize = 32;
pub const STORE_ADDR: u32 = 0x19_b000; // physical 0x1f9000, dedicated 4 KiB.
pub const INTERVALS: [u32; 5] = [30_000, 60_000, 120_000, 300_000, 600_000];
pub const INTERVAL_LABELS: [&str; 5] = ["30s", "1m", "2m", "5m", "10m"];
pub const PATH_LABELS: [&str; 4] = ["DIRECT", "WIDE1-1", "WIDE2-1", "W1-1,W2-1"];
pub const TX_DELAYS: [u16; 4] = [100, 200, 300, 500];
pub const SYMBOLS: [u8; 3] = *b"[>-";
pub const SYMBOL_LABELS: [&str; 3] = ["Person", "Car", "Home"];
pub const MAX_FRAME: usize = 112;

/// The dedicated sector was zero-filled in this unit's original full backup.
/// Claim only a uniformly erased or uniformly zero-filled sector, never mixed
/// data or a damaged record. All 4096 bytes are checked before any write.
pub fn vacant_sector(mut read: impl FnMut(u32, &mut [u8])) -> bool {
    let mut erased = true;
    let mut zeroed = true;
    let mut page = [0u8; 256];
    for offset in (0..4096).step_by(256) {
        read(STORE_ADDR + offset, &mut page);
        erased &= page.iter().all(|&v| v == 0xff);
        zeroed &= page.iter().all(|&v| v == 0);
        if !erased && !zeroed { return false; }
    }
    erased || zeroed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Address { pub call: [u8; 6], pub ssid: u8 }
impl Address {
    pub fn parse(text: &[u8]) -> Option<Self> {
        let split = text.iter().position(|&b| b == b'-').unwrap_or(text.len());
        if !(1..=6).contains(&split) || !text[..split].iter().all(u8::is_ascii_alphanumeric)
            || !text[..split].iter().any(u8::is_ascii_alphabetic) { return None; }
        let mut call = [b' '; 6];
        for (dst, src) in call.iter_mut().zip(&text[..split]) { *dst = src.to_ascii_uppercase(); }
        let mut ssid = 0;
        if split < text.len() {
            let rest = &text[split + 1..];
            if rest.is_empty() || rest.len() > 2 || !rest.iter().all(u8::is_ascii_digit) { return None; }
            for &b in rest { ssid = ssid * 10 + b - b'0'; }
            if ssid > 15 { return None; }
        }
        Some(Self { call, ssid })
    }
    fn put(self, out: &mut Frame, command: bool, last: bool) -> Option<()> {
        for c in self.call { out.push(c << 1)?; }
        out.push(0x60 | (self.ssid << 1) | u8::from(last) | if command { 0x80 } else { 0 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool, pub interval: u8, pub frequency: u32,
    pub id: [u8; 9], pub callsign: [u8; 9],
    pub path: u8, pub power: u8, pub symbol: u8, pub tx_delay: u8,
}
impl Default for Config {
    fn default() -> Self { Self { enabled: false, interval: 3, frequency: 0,
        id: *b"UV5RH-1  ", callsign: [b' '; 9], path: 0, power: 0, symbol: 0, tx_delay: 2 } }
}
impl Config {
    pub fn id_bytes(&self) -> &[u8] {
        let end = self.id.iter().rposition(|&b| b != b' ').map_or(0, |i| i + 1);
        &self.id[..end]
    }
    pub fn callsign_bytes(&self) -> &[u8] {
        let end = self.callsign.iter().rposition(|&b| b != b' ').map_or(0, |i| i + 1);
        &self.callsign[..end]
    }
    pub fn source(&self) -> Option<Address> {
        Address::parse(if self.callsign_bytes().is_empty() { self.id_bytes() } else { self.callsign_bytes() })
    }
    pub fn to_bytes(self) -> [u8; CONFIG_BYTES] {
        let mut b = [0; CONFIG_BYTES]; b[..4].copy_from_slice(b"APR2");
        b[4] = u8::from(self.enabled); b[5] = self.interval;
        b[6..10].copy_from_slice(&self.frequency.to_le_bytes()); b[10..19].copy_from_slice(&self.id);
        b[19] = self.path; b[20] = self.power; b[21] = self.symbol; b[22] = self.tx_delay;
        b[23..32].copy_from_slice(&self.callsign); b
    }
    pub fn from_bytes(b: &[u8; CONFIG_BYTES]) -> Option<Self> {
        let legacy = &b[..4] == b"APR1";
        if (!legacy && &b[..4] != b"APR2") || b[4] > 1 || b[5] as usize >= INTERVALS.len() || b[19] >= 4 || b[20] >= 3
            || b[21] >= 3 || b[22] >= 4 || (legacy && b[23..].iter().any(|&v| v != 0)) { return None; }
        let frequency = u32::from_le_bytes(b[6..10].try_into().ok()?);
        if frequency != 0 && !valid_frequency(frequency) { return None; }
        let mut id = [b' '; 9]; id.copy_from_slice(&b[10..19]);
        if !id.iter().all(|&b| b.is_ascii_alphanumeric() || b == b' ' || b == b'-') { return None; }
        let mut callsign = [b' '; 9];
        if !legacy { callsign.copy_from_slice(&b[23..32]); }
        let result = Self { enabled: b[4] != 0, interval: b[5], frequency, id, callsign,
            path: b[19], power: b[20], symbol: b[21], tx_delay: b[22] };
        if !result.callsign_bytes().is_empty() && Address::parse(result.callsign_bytes()).is_none() { return None; }
        if result.enabled && result.source().is_none() { return None; }
        Some(result)
    }
    pub fn period(&self) -> u32 { INTERVALS[self.interval as usize] }
    pub fn preamble_flags(&self) -> u16 { (TX_DELAYS[self.tx_delay as usize] as u32 * 1200).div_ceil(8000) as u16 }
}
pub fn valid_frequency(hz: u32) -> bool {
    // Calibrated hardware windows; normal user TXINH/FLOCK still checked separately.
    crate::calibration::window(hz).is_some() && hz.is_multiple_of(100)
}
#[derive(Clone, Debug)]
pub struct Frame { pub bytes: [u8; MAX_FRAME], pub len: usize }
impl Default for Frame { fn default() -> Self { Self { bytes: [0; MAX_FRAME], len: 0 } } }
impl Frame {
    fn push(&mut self, b: u8) -> Option<()> {
        if self.len >= self.bytes.len() { return None; }
        self.bytes[self.len] = b; self.len += 1; Some(())
    }
    pub fn data(&self) -> &[u8] { &self.bytes[..self.len] }
}
impl Write for Frame {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for &b in s.as_bytes() { self.push(b).ok_or(fmt::Error)?; } Ok(())
    }
}
pub fn fcs(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &b in bytes { crc ^= b as u16; for _ in 0..8 { crc = (crc >> 1) ^ if crc & 1 != 0 { 0x8408 } else { 0 }; } }
    !crc
}
fn coordinate(out: &mut Frame, v: i32, latitude: bool) -> Option<()> {
    let abs = v.unsigned_abs(); let max = if latitude { 90 } else { 180 };
    if abs > max * 10_000_000 { return None; }
    // Round total hundredths of minutes before splitting, carrying 59.995 correctly.
    let hundredths = ((abs as u64 * 6000 + 5_000_000) / 10_000_000) as u32;
    let deg = hundredths / 6000; let min = hundredths % 6000;
    if latitude { write!(out, "{deg:02}{:02}.{:02}{}", min / 100, min % 100, if v < 0 { 'S' } else { 'N' }).ok()?; }
    else { write!(out, "{deg:03}{:02}.{:02}{}", min / 100, min % 100, if v < 0 { 'W' } else { 'E' }).ok()?; }
    Some(())
}
pub fn position_frame(config: &Config, nav: Navigation, out: &mut Frame) -> Option<()> {
    out.len = 0;
    let source = config.source()?; let position = nav.position?;
    Address::parse(b"APZUVR")?.put(out, true, false)?;
    source.put(out, false, config.path == 0)?;
    let paths: &[&[u8]] = match config.path {
        0 => &[], 1 => &[b"WIDE1-1"], 2 => &[b"WIDE2-1"], 3 => &[b"WIDE1-1", b"WIDE2-1"], _ => return None,
    };
    for (i, p) in paths.iter().enumerate() { Address::parse(p)?.put(out, false, i + 1 == paths.len())?; }
    out.push(0x03)?; out.push(0xf0)?; out.push(b'!')?; // UI, no layer 3, position/no messaging.
    coordinate(out, position.latitude_e7, true)?; out.push(b'/')?;
    coordinate(out, position.longitude_e7, false)?; out.push(*SYMBOLS.get(config.symbol as usize)?)?;
    if let (Some(course), Some(speed)) = (nav.course_cdeg, nav.speed_mm_s) {
        let bearing = ((course as u32 + 50) / 100) % 360;
        let bearing = if bearing == 0 { 360 } else { bearing };
        let knots = ((speed as u64 * 3600 + 926_000) / 1_852_000).min(999) as u32;
        write!(out, "{bearing:03}/{knots:03}").ok()?;
    }
    if let Some(alt) = nav.altitude_cm.filter(|&a| a >= 0) {
        let feet = ((alt as u64 * 100 + 1524) / 3048).min(999999);
        write!(out, "/A={feet:06}").ok()?;
    }
    out.write_str(" UV-5RH PRO").ok()?;
    if !config.callsign_bytes().is_empty() && !config.id_bytes().is_empty() {
        out.write_str(" ID:").ok()?;
        for &c in config.id_bytes() { out.push(c)?; }
    }
    let crc = fcs(out.data()); out.push(crc as u8)?; out.push((crc >> 8) as u8)
}

/// Streaming HDLC: unstuffed flags, stuffed frame+FCS, zero transitions for NRZI.
/// `true` selects 1200 Hz; `false` selects 2200 Hz. No BK proprietary FSK envelope.
pub struct Tones<'a> {
    data: &'a [u8], preamble: u16, trailer: u8, byte: usize, bit: u8,
    ones: u8, stuffed: bool, mark: bool,
}
impl<'a> Tones<'a> {
    pub fn new(data: &'a [u8], preamble: u16) -> Self {
        Self { data, preamble, trailer: 3, byte: 0, bit: 0, ones: 0, stuffed: false, mark: true }
    }
}
impl Iterator for Tones<'_> {
    type Item = bool;
    fn next(&mut self) -> Option<bool> {
        let flag = self.preamble > 0 || self.byte >= self.data.len();
        let bit;
        if self.stuffed { bit = false; self.stuffed = false; self.ones = 0; }
        else {
            if self.preamble == 0 && self.byte >= self.data.len() && self.trailer == 0 { return None; }
            let value = if flag { 0x7e } else { self.data[self.byte] };
            bit = value & (1 << self.bit) != 0;
            self.bit += 1;
            if self.bit == 8 {
                self.bit = 0;
                if self.preamble > 0 { self.preamble -= 1; }
                else if flag { self.trailer -= 1; } else { self.byte += 1; }
            }
            if !flag {
                self.ones = if bit { self.ones + 1 } else { 0 };
                if self.ones == 5 { self.stuffed = true; }
            }
        }
        // The stuffed zero after a final fifth one must precede closing flags.
        if !bit { self.mark = !self.mark; }
        Some(self.mark)
    }
}

/// Fractional 1200 baud deadlines with no per-bit rounding drift, including wrap.
pub struct BitClock { next: u32, whole: u32, rem: u32, fraction: u32 }
impl BitClock {
    pub fn new(now: u32, hz: u32) -> Self { Self { next: now, whole: hz / 1200, rem: hz % 1200, fraction: 0 } }
    pub fn advance(&mut self) -> u32 {
        self.next = self.next.wrapping_add(self.whole); self.fraction += self.rem;
        if self.fraction >= 1200 { self.next = self.next.wrapping_add(1); self.fraction -= 1200; } self.next
    }
}
pub fn reached(now: u32, target: u32) -> bool { now.wrapping_sub(target) < 0x8000_0000 }
#[derive(Clone, Copy, Debug)]
pub struct Schedule { pub next: u32 }
impl Schedule {
    pub fn new(now: u32, interval: u32) -> Self { Self { next: now.wrapping_add(interval) } }
    pub fn due(&self, now: u32) -> bool { reached(now, self.next) }
    pub fn defer(&mut self, now: u32) { self.next = now.wrapping_add(5000); }
    pub fn sent(&mut self, now: u32, interval: u32) { self.next = now.wrapping_add(interval); }
}
