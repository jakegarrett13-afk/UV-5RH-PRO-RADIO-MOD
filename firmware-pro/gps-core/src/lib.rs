//! Allocation-free GNSS state for the PRO port. No MCU, pin or UART assumptions.
//! Feed NMEA bytes from the eventual board driver with a wrapping millisecond tick.
//! RMC and GGA positions expire independently of other incoming sentences.
#![no_std]
#![forbid(unsafe_code)]

const MAX_LINE: usize = 160;
pub const FIX_TIMEOUT_MS: u32 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Time {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub year: u16,
    pub month: u8,
    pub day: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub latitude_e7: i32,
    pub longitude_e7: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub position: Option<Position>,
    pub altitude_cm: Option<i32>,
    pub speed_mm_s: Option<u32>,
    pub course_cdeg: Option<u16>,
    pub satellites_used: Option<u8>,
    pub time: Option<Time>,
    pub date: Option<Date>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sentence {
    Rmc,
    Gga,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    TooLong,
    Checksum,
    Format,
    Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Pending,
    Ignored,
    Accepted(Sentence),
    Rejected(Error),
}

pub struct Parser {
    line: [u8; MAX_LINE],
    len: usize,
    collecting: bool,
    navigation: Navigation,
    last_position_ms: Option<u32>,
    last_altitude_ms: Option<u32>,
    last_motion_ms: Option<u32>,
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

impl Parser {
    pub const fn new() -> Self {
        Self {
            line: [0; MAX_LINE],
            len: 0,
            collecting: false,
            navigation: Navigation {
                position: None,
                altitude_cm: None,
                speed_mm_s: None,
                course_cdeg: None,
                satellites_used: None,
                time: None,
                date: None,
            },
            last_position_ms: None,
            last_altitude_ms: None,
            last_motion_ms: None,
        }
    }

    /// Coordinates and motion become unavailable when stale. Date/time are
    /// the last receiver-reported UTC values; this parser does not run a clock.
    pub fn snapshot(&self, now_ms: u32) -> Navigation {
        let mut state = self.navigation;
        if !fresh(self.last_position_ms, now_ms) {
            state.position = None;
        }
        if state.position.is_none() || !fresh(self.last_altitude_ms, now_ms) {
            state.altitude_cm = None;
        }
        if state.position.is_none() || !fresh(self.last_motion_ms, now_ms) {
            state.speed_mm_s = None;
            state.course_cdeg = None;
        }
        state
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn feed(&mut self, byte: u8, now_ms: u32) -> Event {
        if byte == b'$' {
            self.len = 0;
            self.collecting = true;
            return Event::Pending;
        }
        if !self.collecting {
            return Event::Pending;
        }
        if byte == b'\r' || byte == b'\n' {
            self.collecting = false;
            let result = self.parse(now_ms);
            return result.unwrap_or_else(Event::Rejected);
        }
        if self.len == MAX_LINE {
            self.collecting = false;
            return Event::Rejected(Error::TooLong);
        }
        self.line[self.len] = byte;
        self.len += 1;
        Event::Pending
    }

    fn parse(&mut self, now_ms: u32) -> Result<Event, Error> {
        let line = &self.line[..self.len];
        let star = line.iter().position(|&b| b == b'*').ok_or(Error::Format)?;
        if star + 3 != line.len() {
            return Err(Error::Format);
        }
        let expected = hex(line[star + 1]).ok_or(Error::Checksum)? * 16
            + hex(line[star + 2]).ok_or(Error::Checksum)?;
        if line[..star].iter().fold(0, |sum, &b| sum ^ b) != expected {
            return Err(Error::Checksum);
        }
        let mut fields = [&b""[..]; 20];
        for (index, field) in line[..star].split(|&b| b == b',').enumerate() {
            if index >= fields.len() {
                return Err(Error::Format);
            }
            fields[index] = field;
        }
        let id = fields[0];
        if id.len() != 5
            || !matches!(
                &id[..2],
                b"GP" | b"GN" | b"BD" | b"GB" | b"GL" | b"GA" | b"GQ"
            )
        {
            return Ok(Event::Ignored);
        }
        // Parse into a temporary value: malformed numeric fields cannot leave
        // a partially updated fix or date behind.
        let mut next = self.navigation;
        match &id[2..] {
            b"RMC" => {
                let valid = match fields[2] {
                    b"A" => true,
                    b"V" => false,
                    _ => return Err(Error::Value),
                };
                if !valid {
                    let time = parse_time(fields[1]);
                    let date = parse_date(fields[9]);
                    self.invalidate_position();
                    self.navigation.time = time;
                    self.navigation.date = date;
                    return Ok(Event::Accepted(Sentence::Rmc));
                }
                let time = parse_time(fields[1]).ok_or(Error::Value)?;
                let date = parse_date(fields[9]).ok_or(Error::Value)?;
                let position = parse_position(fields[3], fields[4], fields[5], fields[6])
                    .ok_or(Error::Value)?;
                let mode = fields[12];
                // Invalid, dead reckoning, manual and simulator modes do not
                // represent a live satellite fix.
                if matches!(mode, b"N" | b"E" | b"M" | b"S") {
                    self.invalidate_position();
                    self.navigation.time = Some(time);
                    self.navigation.date = Some(date);
                    return Ok(Event::Accepted(Sentence::Rmc));
                }
                if !matches!(mode, b"" | b"A" | b"D" | b"F" | b"R" | b"P") {
                    return Err(Error::Value);
                }
                next.position = Some(position);
                next.time = Some(time);
                next.date = Some(date);
                next.speed_mm_s = if fields[7].is_empty() {
                    None
                } else {
                    let speed = decimal(fields[7], 3).ok_or(Error::Value)?;
                    if !(0..=1_000_000).contains(&speed) {
                        return Err(Error::Value);
                    }
                    Some((speed * 1852 / 3600) as u32)
                };
                next.course_cdeg = if fields[8].is_empty() {
                    None
                } else {
                    let course = decimal(fields[8], 2).ok_or(Error::Value)?;
                    if !(0..=36_000).contains(&course) {
                        return Err(Error::Value);
                    }
                    Some((course % 36_000) as u16)
                };
                self.last_position_ms = Some(now_ms);
                self.last_motion_ms = Some(now_ms);
                self.navigation = next;
                Ok(Event::Accepted(Sentence::Rmc))
            }
            b"GGA" => {
                let quality = unsigned(fields[6])
                    .filter(|&q| q <= 8)
                    .ok_or(Error::Value)?;
                if quality == 0 || quality >= 6 {
                    let time = parse_time(fields[1]);
                    let satellites = unsigned(fields[7]).filter(|&n| n <= 99).map(|n| n as u8);
                    self.invalidate_position();
                    self.navigation.time = time;
                    self.navigation.satellites_used = satellites;
                    return Ok(Event::Accepted(Sentence::Gga));
                }
                let time = parse_time(fields[1]).ok_or(Error::Value)?;
                let satellites = unsigned(fields[7])
                    .filter(|&n| n <= 99)
                    .ok_or(Error::Value)? as u8;
                let position = parse_position(fields[2], fields[3], fields[4], fields[5])
                    .ok_or(Error::Value)?;
                let altitude = if fields[9].is_empty() {
                    None
                } else {
                    if fields[10] != b"M" {
                        return Err(Error::Value);
                    }
                    let alt = decimal(fields[9], 2).ok_or(Error::Value)?;
                    if !(-10_000_000..=10_000_000).contains(&alt) {
                        return Err(Error::Value);
                    }
                    Some(alt as i32)
                };
                next.position = Some(position);
                next.time = Some(time);
                next.satellites_used = Some(satellites);
                next.altitude_cm = altitude;
                self.last_position_ms = Some(now_ms);
                self.last_altitude_ms = Some(now_ms);
                self.navigation = next;
                Ok(Event::Accepted(Sentence::Gga))
            }
            _ => Ok(Event::Ignored),
        }
    }

    fn invalidate_position(&mut self) {
        self.navigation.position = None;
        self.navigation.altitude_cm = None;
        self.navigation.speed_mm_s = None;
        self.navigation.course_cdeg = None;
        self.last_position_ms = None;
        self.last_altitude_ms = None;
        self.last_motion_ms = None;
    }
}

fn fresh(last: Option<u32>, now: u32) -> bool {
    last.is_some_and(|tick| now.wrapping_sub(tick) <= FIX_TIMEOUT_MS)
}

fn hex(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn unsigned(field: &[u8]) -> Option<u32> {
    if field.is_empty() {
        return None;
    }
    field.iter().try_fold(0u32, |n, &b| {
        if !b.is_ascii_digit() {
            return None;
        }
        n.checked_mul(10)?.checked_add((b - b'0') as u32)
    })
}

fn decimal(field: &[u8], places: u32) -> Option<i64> {
    let (negative, field) = match field.first()? {
        b'-' => (true, &field[1..]),
        _ => (false, field),
    };
    let dot = field.iter().position(|&b| b == b'.').unwrap_or(field.len());
    let scale = 10i64.pow(places);
    let mut value = (unsigned(&field[..dot])? as i64).checked_mul(scale)?;
    if dot < field.len() {
        let fraction = &field[dot + 1..];
        if fraction.is_empty() || !fraction.iter().all(u8::is_ascii_digit) {
            return None;
        }
        for (index, &b) in fraction.iter().take(places as usize).enumerate() {
            value = value.checked_add((b - b'0') as i64 * 10i64.pow(places - index as u32 - 1))?;
        }
    }
    Some(if negative { -value } else { value })
}

fn parse_time(field: &[u8]) -> Option<Time> {
    if field.len() < 6
        || (field.len() > 6
            && (field[6] != b'.' || field.len() == 7 || !field[7..].iter().all(u8::is_ascii_digit)))
    {
        return None;
    }
    let hour = unsigned(&field[..2])?;
    let minute = unsigned(&field[2..4])?;
    let second = unsigned(&field[4..6])?;
    if hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(Time {
        hour: hour as u8,
        minute: minute as u8,
        second: second as u8,
    })
}

fn parse_date(field: &[u8]) -> Option<Date> {
    if field.len() != 6 {
        return None;
    }
    let day = unsigned(&field[..2])?;
    let month = unsigned(&field[2..4])?;
    let yy = unsigned(&field[4..])?;
    let year = if yy >= 80 { 1900 + yy } else { 2000 + yy };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => return None,
    };
    if day == 0 || day > days {
        return None;
    }
    Some(Date {
        year: year as u16,
        month: month as u8,
        day: day as u8,
    })
}

fn coordinate(field: &[u8], hemisphere: &[u8], latitude: bool) -> Option<i32> {
    let degrees_len = if latitude { 2 } else { 3 };
    let dot = field.iter().position(|&b| b == b'.').unwrap_or(field.len());
    if dot != degrees_len + 2 {
        return None;
    }
    let degrees = unsigned(&field[..degrees_len])? as i64;
    let minutes = decimal(&field[degrees_len..], 7)?;
    let max = if latitude { 90 } else { 180 };
    if degrees > max || !(0..600_000_000).contains(&minutes) || degrees == max && minutes != 0 {
        return None;
    }
    let negative = match (latitude, hemisphere) {
        (true, b"N") | (false, b"E") => false,
        (true, b"S") | (false, b"W") => true,
        _ => return None,
    };
    let value = degrees * 10_000_000 + minutes / 60;
    Some(if negative {
        -(value as i32)
    } else {
        value as i32
    })
}

fn parse_position(lat: &[u8], ns: &[u8], lon: &[u8], ew: &[u8]) -> Option<Position> {
    Some(Position {
        latitude_e7: coordinate(lat, ns, true)?,
        longitude_e7: coordinate(lon, ew, false)?,
    })
}
