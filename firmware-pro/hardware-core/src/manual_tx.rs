//! Physical PRO voice tests: one selected frequency, stock calibrated power.
pub const FREQUENCY_HZ: u32 = 462_650_000;
pub const LIMIT_MS: u32 = 3000;
pub const ARM_WINDOW_MS: u32 = 60_000;
pub const TAIL_MS: u32 = 300;
pub const TAIL_FREQUENCY_WORD: u16 = 0x0471; // PLUS-compatible55.1Hz, bank0.

/// A release tail consumes only time left in the original RF lease.
pub fn tail_budget_ms(now: u32, deadline: u32) -> u32 {
    let remaining = deadline.wrapping_sub(now);
    if remaining == 0 || remaining >= 0x8000_0000 { 0 } else { remaining.min(TAIL_MS) }
}

pub fn tail_control_word(factory_gain: u8) -> Option<u16> {
    if (1..=127).contains(&factory_gain) { Some(0x9000 | factory_gain as u16) } else { None }
}

/// Normal physical PTT retains the exact tested frequency and user TX locks.
pub fn normal_tx_allowed(rx: u32, tx: u32, fm: bool, rx_only: bool,
                         tx_inhibited: bool, band_allowed: bool) -> bool {
    frequency_allowed(rx,tx) && fm && !rx_only && !tx_inhibited && band_allowed
}

///0=the voice-tested default31; menu1..32 selects trim0..31. Legacy values
/// above32 select the same default without touching undocumented MIC bits.
pub fn mic_step_from_setting(setting: u8) -> u8 {
    if (1..=32).contains(&setting) { setting-1 } else { 31 }
}

pub fn arm_window_valid(now: u32, armed_at: u32) -> bool {
    now.wrapping_sub(armed_at) < ARM_WINDOW_MS
}

pub fn frequency_allowed(rx: u32, tx: u32) -> bool {
    rx == FREQUENCY_HZ && tx == FREQUENCY_HZ
}

/// PRO switch ordering from stock GPIO routine0x08005e54 and its RX/TX callers.
pub fn switch_word(previous: u16, transmitting: bool, uhf: bool) -> u16 {
    let selected = match (transmitting, uhf) {
        (false, false) => 0x08,
        (false, true) => 0x10,
        (true, false) => 0x20,
        (true, true) => 0x40,
    };
    (previous & !0x78) | selected
}

///0=continue,1=physical release,2=deadline. Works across the u32 clock wrap.
pub fn stop_reason(now: u32, deadline: u32, pressed: bool) -> u32 {
    if !pressed {
        1
    } else if now.wrapping_sub(deadline) < 0x8000_0000 {
        2
    } else {
        0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceCalibration {
    pub pa_word: u16,
    pub mic_word: u16,
    pub deviation_word: u16,
}

impl VoiceCalibration {
    /// Select stock0Low/1Mid/2High together with its factory table target.
    /// This prevents PLUS's different stored power ordering selecting a
    /// target with the wrong driver gain. No fallback for invalid levels.
    pub fn for_power(factory: [u8;8], targets: [u8;3], power: u8,
                     wide: bool, previous_deviation: u16) -> Option<Self> {
        let target=*targets.get(power as usize)?;
        let mut calibration=Self::new(factory,target,wide,previous_deviation)?;
        calibration.pa_word=crate::calibration::pa_word(target,power,factory[3])?;
        Some(calibration)
    }
    /// Change only the documented five-bit mic trim; retain factory routing/
    /// reserved bits, PA target and deviation. This override is volatile.
    pub fn with_mic_step(mut self, step: u8) -> Option<Self> {
        if step > 31 { return None; }
        self.mic_word = (self.mic_word & !0x1f) | step as u16;
        Some(self)
    }
    pub fn new(
        factory: [u8; 8],
        low_target: u8,
        wide: bool,
        previous_deviation: u16,
    ) -> Option<Self> {
        if factory[0] > 0x7f || previous_deviation == 0xffff {
            return None;
        }
        let offset = if wide { 4 } else { 6 };
        let deviation = u16::from_be_bytes([factory[offset], factory[offset + 1]]);
        if deviation == 0 || deviation > 0x0fff {
            return None;
        }
        Some(Self {
            pa_word: crate::calibration::pa_word(low_target, 0, factory[3])?,
            mic_word: (0xe950 & !0x1f) | factory[0] as u16,
            deviation_word: previous_deviation & 0xf000 | deviation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_selected_simplex_frequency_is_allowed() {
        assert!(frequency_allowed(462650000, 462650000));
        for (rx, tx) in [
            (462725000, 462725000),
            (462650000, 467650000),
            (0, 462650000),
        ] {
            assert!(!frequency_allowed(rx, tx));
        }
    }
    #[test]
    fn pro_switches_preserve_unrelated_outputs() {
        assert_eq!(switch_word(0xa078, false, false), 0xa008);
        assert_eq!(switch_word(0xa078, false, true), 0xa010);
        assert_eq!(switch_word(0xa078, true, false), 0xa020);
        assert_eq!(switch_word(0xa078, true, true), 0xa040);
    }
    #[test]
    fn release_and_timeout_stop_even_across_wrap() {
        assert_eq!(stop_reason(50, 100, true), 0);
        assert_eq!(stop_reason(50, 100, false), 1);
        assert_eq!(stop_reason(100, 100, true), 2);
        assert_eq!(stop_reason(u32::MAX - 5, 20, true), 0);
        assert_eq!(stop_reason(20, 20, true), 2);
        assert!(arm_window_valid(59999, 0));
        assert!(!arm_window_valid(60000, 0));
        assert!(arm_window_valid(30, u32::MAX - 20));
    }
    #[test]
    fn real_factory_voice_values_and_invalid_calibration() {
        let raw = [0x23, 0, 0, 0x3f, 4, 0xd0, 4, 0xd0];
        assert_eq!(
            VoiceCalibration::new(raw, 119, true, 0x3516),
            Some(VoiceCalibration {
                pa_word: 0x77a0,
                mic_word: 0xe963,
                deviation_word: 0x34d0
            })
        );
        assert_eq!(VoiceCalibration::new([255; 8], 119, true, 0x3516), None);
        assert_eq!(VoiceCalibration::new(raw, 255, true, 0x3516), None);
        assert_eq!(VoiceCalibration::new(raw, 119, true, 0xffff), None);
    }
    #[test]
    fn microphone_trim_never_changes_other_audio_bits_pa_or_deviation() {
        let base = VoiceCalibration::new([0x23,0,0,0x3f,4,0xd0,4,0xd0],119,true,0x3516).unwrap();
        for step in 0..=31 {
            let adjusted = base.with_mic_step(step).unwrap();
            assert_eq!(adjusted.mic_word,0xe960 | step as u16);
            assert_eq!(adjusted.pa_word,base.pa_word);
            assert_eq!(adjusted.deviation_word,base.deviation_word);
        }
        assert_eq!(base.with_mic_step(16).unwrap().mic_word,0xe970);
        assert_eq!(base.with_mic_step(32),None);
        assert_eq!(base.with_mic_step(255),None);
    }
    #[test]
    fn normal_ptt_respects_inhibit_band_lock_and_rx_only() {
        assert!(normal_tx_allowed(FREQUENCY_HZ,FREQUENCY_HZ,true,false,false,true));
        for (fm,rx_only,inhibited,band) in [(false,false,false,true),(true,true,false,true),
            (true,false,true,true),(true,false,false,false)] {
            assert!(!normal_tx_allowed(FREQUENCY_HZ,FREQUENCY_HZ,fm,rx_only,inhibited,band));
        }
        assert!(!normal_tx_allowed(FREQUENCY_HZ,467650000,true,false,false,true));
        assert!(!normal_tx_allowed(150000000,150000000,true,false,false,true));
    }
    #[test]
    fn mic_menu_default_and_all_steps_are_bounded() {
        assert_eq!(mic_step_from_setting(0),31);
        for setting in 1..=32 { assert_eq!(mic_step_from_setting(setting),setting-1); }
        for setting in 33..=255 { assert_eq!(mic_step_from_setting(setting),31); }
    }
    #[test]
    fn tail_budget_never_extends_rf_deadline_and_wraps() {
        assert_eq!(tail_budget_ms(1000,3000),300);
        assert_eq!(tail_budget_ms(2900,3000),100);
        assert_eq!(tail_budget_ms(3000,3000),0);
        assert_eq!(tail_budget_ms(3001,3000),0);
        assert_eq!(tail_budget_ms(u32::MAX-49,50),100);
        assert_eq!(tail_control_word(0x45),Some(0x9045));
        assert_eq!(tail_control_word(0),None);
        assert_eq!(tail_control_word(255),None);
    }

    #[test]
    fn selected_power_uses_matching_stock_target_and_driver_gain() {
        let factory=[0x23,0,0,0x3f,4,0xd0,4,0xd0];
        for (power,word) in [(0,0x77a0),(1,0xaba0),(2,0xf8bf)] {
            let c=VoiceCalibration::for_power(factory,[119,171,248],power,true,0x3516)
                .unwrap().with_mic_step(31).unwrap();
            assert_eq!(c.pa_word,word);
            assert_eq!(c.mic_word,0xe97f);
            assert_eq!(c.deviation_word,0x34d0);
        }
        for power in [3,255] {
            assert_eq!(VoiceCalibration::for_power(factory,[119,171,248],power,true,0x3516),None);
        }
        assert_eq!(VoiceCalibration::for_power(factory,[119,0,248],1,true,0x3516),None);
        let mut bad_gain=factory; bad_gain[3]=0x40;
        assert_eq!(VoiceCalibration::for_power(bad_gain,[119,171,248],2,true,0x3516),None);
    }
}
