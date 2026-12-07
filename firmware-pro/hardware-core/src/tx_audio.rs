//! BK4829 audio transitions while the calibrated PA remains keyed.
pub const VOICE_STATE: u16 = 0xc1fe;
pub const TONE_STATE: u16 = 0xc3fa;

/// The calibrated voice-start path's register policy. Generator cleanup must
/// pass the same policy as the subsequent PA setup, even when invoked by TEXT.
pub fn voice_write_allowed(register: u8, value: u16) -> bool {
    match register {
        0x30 => matches!(value, 0 | 0x0200 | VOICE_STATE | TONE_STATE),
        0x36 => value & 0xc0 == 0x80 && (1..=254).contains(&(value >> 8)),
        0x37 => value == 0x9d1f,
        0x33 => matches!(value & 0x78, 0x20 | 0x40),
        0x7d => value & 0xff80 == 0xe900,
        0x40 => value & 0xfff != 0,
        0x3f => value == 0,
        0x59 => value == 0x0028,
        0x70..=0x72 => value == 0,
        _ => false,
    }
}

pub fn clear_generators(mut write: impl FnMut(u8, u16) -> bool) -> bool {
    [(0x70, 0), (0x71, 0), (0x72, 0)].into_iter().all(|(r,v)| write(r,v))
}

pub fn start_tone(mut write: impl FnMut(u8, u16) -> bool, frequency: u16, tx: bool, active: bool) -> bool {
    // Silence old generators before changing frequency. Enable only TONE1.
    write(0x70, 0) && write(0x71, frequency)
        && (tx || active || write(0x30, 0))
        && write(0x30, if tx { TONE_STATE } else { 0x0302 })
        && write(0x70, 0xbc00)
}

pub fn finish(mut write: impl FnMut(u8, u16) -> bool) -> bool {
    // TONE_STATE keeps TX running with MIC ADC disabled. Zero tone gain
    // before zero frequency so no DC transient reaches the modulator.
    write(0x30, TONE_STATE) && write(0x70, 0) && write(0x71, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;
    #[test]
    fn voice_and_text_cleanup_pass_the_real_start_policy_before_calibrated_pa_setup() {
        let mut writes = Vec::new();
        assert!(clear_generators(|r,v| {
            if !voice_write_allowed(r,v) { return false; }
            writes.push((r,v)); true
        }));
        assert_eq!(writes, [(0x70,0),(0x71,0),(0x72,0)]);
        for pa in [0x77a0,0xaba0,0xf8bf] {
            assert!(voice_write_allowed(0x36,pa));
        }
        for r in 0x70..=0x72 {
            assert!(!voice_write_allowed(r,1));
        }
        assert!(!voice_write_allowed(0x50,0xffff));
    }
    #[test]
    fn keyed_roger_has_no_carrier_restart_or_live_mic_after_release() {
        let mut writes = Vec::new();
        let mut write = |r,v| { writes.push((r,v)); true };
        assert!(start_tone(&mut write, 1234, true, false));
        assert!(start_tone(&mut write, 2345, true, true));
        assert!(finish(&mut write));
        assert!(writes.iter().all(|&(r,v)| r != 0x30 || v == TONE_STATE));
        assert!(writes.iter().all(|&(r,_)| r != 0x36));
        assert_eq!(&writes[writes.len()-3..], &[(0x30,TONE_STATE),(0x70,0),(0x71,0)]);
        // Each frequency is installed with both previous tone generators off.
        for i in 0..writes.len() {
            if writes[i].0 == 0x71 && writes[i].1 != 0 {
                assert_eq!(writes[i-1], (0x70,0));
            }
        }
    }
    #[test]
    fn failed_cleanup_stops_before_any_new_tone_is_enabled() {
        let mut writes = Vec::new();
        assert!(!start_tone(|r,v| { writes.push((r,v)); r != 0x71 }, 1234,true,false));
        assert!(!writes.contains(&(0x70,0xbc00)));
        assert!(!writes.iter().any(|&(r,_)| r == 0x30));
    }
}
