//! Display-only time zone. Bytes 0..10 of the shared record belong to band
//! selection; byte 10 belongs to MIC. Leave those and byte 15 untouched.
pub fn offset_minutes(record: &[u8; 16]) -> i16 {
    let steps = record[14] as i8;
    if &record[11..14] == b"TZ1" && (-48..=56).contains(&steps) {
        steps as i16 * 15
    } else {
        0
    }
}

pub fn adjust(record: &mut [u8; 16], direction: i16) {
    let steps = (offset_minutes(record) / 15 + direction.signum()).clamp(-48, 56);
    record[11..14].copy_from_slice(b"TZ1");
    record[14] = steps as i8 as u8;
}

pub fn seconds_of_day(utc: u32, offset_minutes: i16) -> u32 {
    ((utc % 86400) as i32 + offset_minutes as i32 * 60).rem_euclid(86400) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_wraps_midnight_and_supports_fractional_zones() {
        assert_eq!(seconds_of_day(0, -480), 16 * 3600);
        assert_eq!(seconds_of_day(23 * 3600, 345), 4 * 3600 + 45 * 60);
        assert_eq!(seconds_of_day(86400 + 61, -15), 85561);
        assert_eq!(seconds_of_day(u32::MAX, 0), u32::MAX % 86400);
    }
    #[test]
    fn tagged_offset_preserves_band_mic_and_other_storage() {
        let mut b = [0xa5; 16];
        let original = b;
        assert_eq!(offset_minutes(&b), 0);
        adjust(&mut b, -1);
        assert_eq!(offset_minutes(&b), -15);
        assert_eq!(&b[..11], &original[..11]);
        assert_eq!(b[15], original[15]);
        for _ in 0..200 { adjust(&mut b, -1); }
        assert_eq!(offset_minutes(&b), -720);
        for _ in 0..200 { adjust(&mut b, 1); }
        assert_eq!(offset_minutes(&b), 840);
        b[14] = 57;
        assert_eq!(offset_minutes(&b), 0);
    }
}
