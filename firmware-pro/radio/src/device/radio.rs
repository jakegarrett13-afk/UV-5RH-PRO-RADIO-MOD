#![allow(dead_code)]

use crate::board;
use crate::drivers::fd6818b::{AfOutState, Fd6818};
pub use crate::drivers::fd6818b::{Modulation, Power, RawTone, SubAudio};
use crate::hal::pac;
use crate::hal::{adc, delay};
use cortex_m::peripheral::SYST;

const SEND_TAIL_HOLD_MS: u32 = 300;

/// Tone sequences are `(hz / 10, ms / 10)` pairs; a frequency of 0 is a rest.
/// 600Hz/60ms
const BEEP_TONES: [(u8, u8); 1] = [(60, 6)];
/// 1000Hz/80ms, 850Hz/80ms
const ROGER_TONES: [(u8, u8); 2] = [(100, 8), (85, 8)];
/// B5 then a held E6: the classic coin-pickup interval.
const COIN_TONES: [(u8, u8); 2] = [(99, 8), (132, 35)];
/// Morse K, "over": dah dit dah at 800Hz.
const MORSE_K_TONES: [(u8, u8); 5] = [(80, 15), (0, 5), (80, 5), (0, 5), (80, 15)];
/// Three quick rising notes.
const CHIRP_TONES: [(u8, u8); 3] = [(90, 4), (135, 4), (180, 6)];

const TONE_SETTLE_MS: u32 = 2;

/// OpenGD77-style boot-tune note table: standard 12-tone equal temperament,
/// A2=110Hz, values in `hz_div_10`. Index 0 is `tone_index` 1 (A2), so a
/// boot-tune pair looks up `BOOT_TUNE_HZ_DIV_10[tone_index - 1]`.
pub const BOOT_TUNE_HZ_DIV_10: [u16; 45] = [
    11, 12, 12, 13, 14, 15, 16, 16, 17, 19, 20, 21, 22, 23, 25, 26, 28, 29, 31, 33, 35, 37, 39, 42,
    44, 47, 49, 52, 55, 59, 62, 66, 70, 74, 78, 83, 88, 93, 99, 105, 111, 117, 124, 132, 140,
];

/// One period unit in an OpenGD77-style boot-tune `(tone_index, duration)`
/// pair.
const BOOT_TUNE_PERIOD_MS: u32 = 30;

struct LocalBootPlayer<'a,'b,F> {
    radio: &'a mut Radio<'b>,
    syst: &'a mut SYST,
    abort: F,
    speaker_connected: bool,
}
impl<F: FnMut(&mut SYST)->bool> pro_hardware_core::boot_tune::LocalTone for LocalBootPlayer<'_,'_,F> {
    fn now_ms(&self)->u32 { crate::hal::uptime::now_ms() }
    fn note(&mut self,index:u8) {
        let hz=pro_hardware_core::boot_tune::preview_pitch_div10(index);
        self.radio.fd6818.tx_single_tone_on(self.syst,hz,false);
        if !self.speaker_connected {
            delay::ms(self.syst,TONE_SETTLE_MS);
            self.radio.set_speaker(true);
            self.speaker_connected=true;
        }
    }
    fn silence(&mut self) { self.radio.fd6818.afsk_disable_tones(self.syst); }
    fn wait_ms(&mut self,ms:u32)->bool {
        delay::ms(self.syst,ms);
        (self.abort)(self.syst)
    }
}

/// `txOffTone`: what plays right after PTT release, before the tail
/// elimination tone (if any) and the return to RX.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RogerTone {
    Off,
    /// roger beep
    Roger,
    /// MDC1200 burst
    Mdc1200,
    Coin,
    MorseK,
    Chirp,
}

impl RogerTone {
    pub fn from_u8(v: u8) -> RogerTone {
        match v {
            1 => RogerTone::Roger,
            2 => RogerTone::Mdc1200,
            3 => RogerTone::Coin,
            4 => RogerTone::MorseK,
            5 => RogerTone::Chirp,
            _ => RogerTone::Off,
        }
    }
}

/// ADC channel for VOX mic level (PA0 = ADC_IN0).
pub const VOX_ADC_CHANNEL: u8 = 0;
/// PRO battery sense is PC0/ADC1 channel10 (stock routine 0x08006814).
pub const BATT_ADC_CHANNEL: u8 = 10;

// TX frequency allow-list
/// A closed frequency window in Hz: `[low_hz, high_hz]`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FreqRange {
    pub low_hz: u32,
    pub high_hz: u32,
}

impl FreqRange {
    pub const fn contains(&self, freq_hz: u32) -> bool {
        freq_hz >= self.low_hz && freq_hz <= self.high_hz
    }
}

const MAX_FREQ_RANGES: usize = 8;

#[derive(Clone, Copy)]
pub struct FreqRanges {
    ranges: [FreqRange; MAX_FREQ_RANGES],
    count: u8,
}

impl FreqRanges {
    pub const fn empty() -> Self {
        FreqRanges {
            ranges: [FreqRange {
                low_hz: 0,
                high_hz: 0,
            }; MAX_FREQ_RANGES],
            count: 0,
        }
    }

    pub fn from_slice(windows: &[FreqRange]) -> Self {
        let mut out = Self::empty();
        for &w in windows.iter().take(MAX_FREQ_RANGES) {
            out.ranges[out.count as usize] = w;
            out.count += 1;
        }
        out
    }

    /// The FD6818B's own synthesizer capability, from datasheet -- same
    /// underlying BK48xx PLL as K6's FD6818, chip-generic.
    pub fn hardware() -> Self {
        Self::from_slice(&[
            FreqRange {
                low_hz: 16_000_000,
                high_hz: 560_000_000,
            },
            FreqRange {
                low_hz: 740_000_000,
                high_hz: 1_120_000_000,
            },
        ])
    }

    pub fn allows(&self, freq_hz: u32) -> bool {
        self.ranges[..self.count as usize]
            .iter()
            .any(|r| r.contains(freq_hz))
    }

    /// Overall `(lowest low_hz, highest high_hz)` across all defined
    /// windows, for wrapping a stepped scan at the outer edges, not a
    /// membership test (the gap between disjoint windows, if any, isn't
    /// considered).
    pub fn bounds(&self) -> (u32, u32) {
        let active = &self.ranges[..self.count as usize];
        let lo = active.iter().map(|r| r.low_hz).min().unwrap_or(0);
        let hi = active.iter().map(|r| r.high_hz).max().unwrap_or(u32::MAX);
        (lo, hi)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BandLock {
    /// EU & CN amateur: 144-146MHz + 430-440MHz
    Ce,
    /// US amateur: 144-148MHz + 420-450MHz.
    Fcc,
    /// UK amateur: 144-148MHz + 430-440MHz.
    Gb,
    /// 137-174MHz + 400-430MHz.
    Mhz430,
    /// 137-174MHz + 400-438MHz.
    Mhz438,
    /// PMR446: 446.00625-446.19375MHz.
    Pmr,
    /// FRS/GMRS (462.550-462.725MHz + 467.550-467.725MHz) plus the 5 fixed
    /// MURS channels.
    GmrsFrsMurs,
    /// Canadian amateur: 144-148MHz + 430-450MHz.
    Ca,
    /// TX disabled on every frequency.
    All,
    /// No restriction beyond the hardware's own synthesizer range
    None,
}

impl BandLock {
    pub fn from_u8(v: u8) -> BandLock {
        match v {
            1 => BandLock::Fcc,
            2 => BandLock::Gb,
            3 => BandLock::Mhz430,
            4 => BandLock::Mhz438,
            5 => BandLock::Pmr,
            6 => BandLock::GmrsFrsMurs,
            7 => BandLock::Ca,
            8 => BandLock::All,
            9 => BandLock::None,
            _ => BandLock::Ce,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            BandLock::Ce => "CE HAM",
            BandLock::Fcc => "FCC HAM",
            BandLock::Gb => "GB HAM",
            BandLock::Mhz430 => "400-430",
            BandLock::Mhz438 => "400-438",
            BandLock::Pmr => "PMR446",
            BandLock::GmrsFrsMurs => "GMRS/FRS",
            BandLock::Ca => "CA HAM",
            BandLock::All => "ALL LOCK",
            BandLock::None => "UNLOCK",
        }
    }

    pub fn tx_ranges(self) -> FreqRanges {
        const fn r(low_hz: u32, high_hz: u32) -> FreqRange {
            FreqRange { low_hz, high_hz }
        }
        match self {
            BandLock::Fcc => FreqRanges::from_slice(&[
                r(144_000_000, 148_000_000),
                r(222_000_000, 225_000_000),
                r(420_000_000, 450_000_000),
                // FRS/GMRS
                r(462_550_000, 462_725_000),
                r(467_550_000, 467_725_000),
                // MURS
                r(151_820_000, 151_940_000),
                r(154_570_000, 154_600_000),
            ]),
            BandLock::Ce => {
                FreqRanges::from_slice(&[r(144_000_000, 146_000_000), r(430_000_000, 440_000_000)])
            }
            BandLock::Gb => {
                FreqRanges::from_slice(&[r(144_000_000, 148_000_000), r(430_000_000, 440_000_000)])
            }
            BandLock::Mhz430 => {
                FreqRanges::from_slice(&[r(137_000_000, 174_000_000), r(400_000_000, 430_000_000)])
            }
            BandLock::Mhz438 => {
                FreqRanges::from_slice(&[r(137_000_000, 174_000_000), r(400_000_000, 438_000_000)])
            }
            BandLock::Pmr => FreqRanges::from_slice(&[r(446_006_250, 446_193_750)]),
            BandLock::GmrsFrsMurs => FreqRanges::from_slice(&[
                r(462_550_000, 462_725_000),
                r(467_550_000, 467_725_000),
                r(151_820_000, 151_820_000),
                r(151_880_000, 151_880_000),
                r(151_940_000, 151_940_000),
                r(154_570_000, 154_570_000),
                r(154_600_000, 154_600_000),
            ]),
            BandLock::Ca => {
                FreqRanges::from_slice(&[r(144_000_000, 148_000_000), r(430_000_000, 450_000_000)])
            }
            BandLock::All => FreqRanges::empty(),
            BandLock::None => FreqRanges::hardware(),
        }
    }
}

// types
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Band {
    Vhf,
    Uhf,
}

impl Band {
    pub fn from_freq_hz(freq_hz: u32) -> Self {
        if freq_hz >= 300_000_000 {
            Band::Uhf
        } else {
            Band::Vhf
        }
    }
}

#[derive(Clone, Copy)]
pub struct ChannelConfig {
    pub freq_hz: u32,
    pub tx_freq_hz: u32,
    pub wide_band: bool,
    pub power: Power,
    pub subaudio_tx: SubAudio,
    pub subaudio_rx: SubAudio,
    pub modulation: Modulation,
}

#[derive(Clone, Copy)]
pub struct AniConfig {
    pub machine_id: [u8; 3],
    separator: u8,
}

/// Separator symbol table, indexed by the flash `separator` field (0-5):
/// A, B, C, D, `*`, `#`.
const SEPARATOR_SYMBOLS: [u8; 6] = [10, 11, 12, 13, 14, 15];

impl AniConfig {
    pub fn from_raw(machine_id: [u8; 3], separator_idx: u8) -> Self {
        let separator_idx = if separator_idx > 5 { 4 } else { separator_idx };
        AniConfig {
            machine_id,
            separator: SEPARATOR_SYMBOLS[separator_idx as usize],
        }
    }
}

pub struct Radio<'a> {
    pub(crate) fd6818: Fd6818<'a>,
    gpioa: &'a pac::Gpioa,
    gpiob: &'a pac::Gpiob,
    adc: adc::Adc<'a>,
    ptt_debouncer: pro_hardware_core::ptt::PttFilter,
    cfg: ChannelConfig,

    sql_level: u8,
    tail_elimination: bool,
    rptrl: u8,
    beeps_enabled: bool,
    roger_tone: RogerTone,
    scramble_level: u8,

    rit_offset_hz: i32,

    audio_open: bool,
    sq_debounce: u8,

    rf_parked: bool,

    rssi_open: bool,
    rssi_debounce: u8,

    tx_state: bool,

    ani: AniConfig,

    tx_allowed: FreqRanges,
    monitor: bool,

    speaker_on: bool,
    pro_tx_profile: Option<([u8;8],[u8;3],u8)>,
    rx_led: pro_hardware_core::indicators::Led,
    tx_led: pro_hardware_core::indicators::Led,
}

impl<'a> Radio<'a> {
    pub fn new(
        fd6818: Fd6818<'a>,
        gpioa: &'a pac::Gpioa,
        gpiob: &'a pac::Gpiob,
        adc_regs: &'a pac::Adc,
        cfg: ChannelConfig,
        ani: AniConfig,
    ) -> Self {
        Radio {
            fd6818,
            gpioa,
            gpiob,
            adc: adc::Adc::new(adc_regs),
            ptt_debouncer: pro_hardware_core::ptt::PttFilter::new(),
            cfg,
            sql_level: 3,
            tail_elimination: true,
            rptrl: 0,
            beeps_enabled: true,
            roger_tone: RogerTone::Off,
            scramble_level: 0,
            rit_offset_hz: 0,
            audio_open: false,
            sq_debounce: 0,
            rf_parked: false,
            rssi_open: false,
            rssi_debounce: 0,
            tx_state: false,
            ani,
            tx_allowed: FreqRanges::hardware(),
            monitor: false,
            speaker_on: false,
            pro_tx_profile: None,
            rx_led: pro_hardware_core::indicators::Led::unknown(),
            tx_led: pro_hardware_core::indicators::Led::unknown(),
        }
    }

    /// Cut all RF power immediately, for power-off.
    pub fn rf_off(&mut self, syst: &mut SYST) {
        crate::hal::manual_tx::stop(3);
        self.set_tx_led(syst, false);
        self.set_rx_led(syst, false);
        self.fd6818.rf_off(syst);
    }

    /// Park the two-way receiver while the FM broadcast chip is active.
    pub fn park_for_fm(&mut self, syst: &mut SYST) {
        self.fd6818.idle(syst);
        self.fd6818.pa_off(syst);
        self.set_speaker(false);
        self.set_tx_led(syst, false);
        self.set_rx_led(syst, false);
    }

    /// Indicator on BK4829 REG 0x33 (green GPIO1 / red GPIO2). The RF bus is
    /// written only when the state changes, and never while a transmission owns it.
    fn set_indicator(&mut self, syst: &mut SYST, tx: bool, on: bool) {
        use pro_hardware_core::indicators::{RX_LED_BIT, TX_LED_BIT};
        if crate::hal::manual_tx::active() {
            return;
        }
        let (cache, bit) = if tx { (&mut self.tx_led, TX_LED_BIT) } else { (&mut self.rx_led, RX_LED_BIT) };
        if let Some(state) = cache.request(on) {
            let ok = self.fd6818.set_led(syst, bit, state);
            cache.written(state, ok);
        }
    }

    fn set_rx_led(&mut self, syst: &mut SYST, on: bool) {
        self.set_indicator(syst, false, on);
    }

    fn set_tx_led(&mut self, syst: &mut SYST, on: bool) {
        self.set_indicator(syst, true, on);
    }

    /// Lit while a carrier is present or the speaker path is open (incl. monitor).
    fn update_rx_led(&mut self, syst: &mut SYST) {
        let on = self.rssi_open || self.audio_open;
        self.set_rx_led(syst, on);
    }

    pub fn set_speaker(&mut self, on: bool) {
        self.speaker_on = on;
        board::set_speaker_switch(self.gpiob, on);
    }

    /// Load PA calibration for the given TX frequency+power from flash,
    /// pushing it into the FD6818B driver. Returns `true` if a calibration
    /// address was found.
    pub fn apply_pa_calibration(
        &mut self,
        storage: &mut crate::device::storage::Storage<'_>,
        freq_hz: u32,
        power: Power,
    ) -> bool {
        self.pro_tx_profile=None;
        let Some(profile)=storage.pa_preview(freq_hz) else {return false;};
        let Some(factory)=storage.manual_factory_calibration() else {return false;};
        let Some((cts,dcs))=storage.factory_tone_gains() else {return false;};
        let index=match power {Power::Low=>0,Power::Mid=>1,Power::High=>2};
        if pro_hardware_core::manual_tx::VoiceCalibration::for_power(factory,profile.targets,index,true,0x3000).is_none() {return false;}
        self.fd6818.set_pro_tone_gains(cts,dcs);
        self.pro_tx_profile=Some((factory,profile.targets,cts));
        true
    }

    pub fn set_tx_allowed(&mut self, ranges: FreqRanges) {
        self.tx_allowed = ranges;
    }

    pub fn tx_frequency_allowed(&self, frequency: u32) -> bool {
        self.tx_allowed.allows(frequency)
    }

    // ADC

    const MIC_MUTE_SETTLE_US: u32 = 500;

    pub fn read_mic_level(&mut self, syst: &mut SYST) -> u8 {
        // While receive audio is open, don't pulse the amplifier off and on to
        // sample the mic: the pulses are heard as drilling in an earpiece
        // (UV-5RM #5). VOX ignores the level during reception anyway.
        if self.speaker_on && !self.tx_state {
            return 0;
        }
        let was_on = self.speaker_on;
        if was_on {
            self.set_speaker(false);
            delay::us(syst, Self::MIC_MUTE_SETTLE_US);
        }
        let level = (self.adc.read_channel(VOX_ADC_CHANNEL) >> 4) as u8;
        if was_on {
            self.set_speaker(true);
        }
        level
    }

    pub fn read_battery_raw(&mut self) -> u16 {
        self.adc.read_channel(BATT_ADC_CHANNEL)
    }

    // PTT

    /// Poll the hardware PTT line. Returns `Some(true)` on press,
    /// `Some(false)` on release, `None` when steady.
    pub fn poll_ptt(&mut self) -> Option<bool> {
        self.ptt_debouncer.sample(board::read_ptt(self.gpioa), crate::hal::uptime::now_ms())
    }

    pub fn ptt_diagnostic(&self) -> (bool, bool, u16, u32) {
        self.ptt_debouncer.diagnostic()
    }

    /// Raw PTT state, for power-on latch timing.
    pub fn ptt_asserted(&self) -> bool {
        board::read_ptt(self.gpioa)
    }

    // band
    fn band(&self) -> Band {
        Band::from_freq_hz(self.cfg.freq_hz)
    }

    fn band_of(freq_hz: u32) -> Band {
        Band::from_freq_hz(freq_hz)
    }

    fn assert_band(&mut self, syst: &mut SYST, band: Band) {
        match band {
            Band::Uhf => self.fd6818.set_band_uhf(syst),
            Band::Vhf => self.fd6818.set_band_vhf(syst),
        }
    }

    // config setters
    pub fn set_frequency(&mut self, freq_hz: u32) {
        self.cfg.freq_hz = freq_hz;
    }

    pub fn set_tx_frequency(&mut self, freq_hz: u32) {
        self.cfg.tx_freq_hz = freq_hz;
    }

    pub fn tx_freq_hz(&self) -> u32 {
        self.cfg.tx_freq_hz
    }

    pub fn power(&self) -> Power {
        self.cfg.power
    }

    pub fn set_power(&mut self, power: Power) {
        self.cfg.power = power;
    }

    pub fn set_subaudio_tx(&mut self, sub: SubAudio) {
        self.cfg.subaudio_tx = sub;
    }

    pub fn set_subaudio_rx(&mut self, sub: SubAudio) {
        self.cfg.subaudio_rx = sub;
    }

    pub fn set_modulation(&mut self, modulation: Modulation) {
        self.cfg.modulation = modulation;
    }

    pub fn set_wide_bandwidth(&mut self, wide: bool) {
        self.cfg.wide_band = wide;
    }

    pub fn set_sql_level(&mut self, syst: &mut SYST, level: u8) {
        self.sql_level = level;
        self.fd6818.set_squelch_level(syst, self.cfg.freq_hz, level);
    }

    pub fn set_tail_elimination(&mut self, enabled: bool) {
        self.tail_elimination = enabled;
    }

    pub fn set_rptrl(&mut self, steps: u8) {
        self.rptrl = steps;
    }

    pub fn set_beeps_enabled(&mut self, enabled: bool) {
        self.beeps_enabled = enabled;
    }

    pub fn set_mic_gain_setting(&mut self, setting: u8) {
        self.fd6818.set_mic_gain_setting(setting);
    }

    pub fn set_roger_tone(&mut self, tone: RogerTone) {
        self.roger_tone = tone;
    }

    /// Takes effect the next time the radio enters RX or TX.
    pub fn set_scramble_value(&mut self, level: u8) {
        self.scramble_level = level;
    }

    pub fn set_rit_offset(&mut self, hz: i32) {
        self.rit_offset_hz = hz;
    }

    // DTMF
    pub fn send_dtmf_digits(&mut self, syst: &mut SYST, digits: &[u8]) {
        const LEAD_IN_MS: u32 = 100;
        const TONE_MS: u32 = 80;
        const GAP_MS: u32 = 80;
        self.fd6818.enter_dtmf_mode(syst, true);
        delay::ms(syst, LEAD_IN_MS);
        for &digit in digits {
            self.fd6818.set_dtmf_digit(syst, Some(digit));
            delay::ms(syst, TONE_MS);
            self.fd6818.set_dtmf_digit(syst, None);
            delay::ms(syst, GAP_MS);
        }
        self.fd6818.exit_dtmf_mode(syst);
        self.fd6818.set_scramble(syst, self.scramble_level);
        self.fd6818.enter_dtmf_mode(syst, false);
    }

    pub fn send_ani(&mut self, syst: &mut SYST, target: [u8; 3]) {
        let digits = [
            target[0],
            target[1],
            target[2],
            self.ani.separator,
            self.ani.machine_id[0],
            self.ani.machine_id[1],
            self.ani.machine_id[2],
        ];
        self.send_dtmf_digits(syst, &digits);
    }

    // tones
    pub fn play_beep(&mut self, syst: &mut SYST) {
        if !self.beeps_enabled || self.audio_open {
            return;
        }
        if self.rf_parked {
            self.fd6818.wake(syst);
            self.rf_parked = false;
        }
        self.play_tone_sequence(syst, &BEEP_TONES, false, true);
    }

    /// Local-speaker-only tone sequence; never keys the transmitter.
    pub fn play_cue(&mut self, syst: &mut SYST, tones: &[(u8, u8)]) {
        if !self.beeps_enabled || self.audio_open {
            return;
        }
        if self.rf_parked {
            self.fd6818.wake(syst);
            self.rf_parked = false;
        }
        self.play_tone_sequence(syst, tones, false, true);
    }

    fn play_roger_tone(&mut self, syst: &mut SYST, tones: &[(u8, u8)]) {
        self.play_tone_sequence(syst, tones, true, false);
    }

    /// Plays a boot-tune melody: `(tone_index, duration)` pairs,
    /// `tone_index` 0 = rest (silence for `duration` periods), 1..=45
    /// indexes `BOOT_TUNE_HZ_DIV_10`. A `(0, 0)` pair ends the tune early,
    /// and so does any `tone_index` outside `0..=45`. Sidetone only (never
    /// keys the transmitter) -- called once at boot, before the radio has
    /// entered RX. See `bfk6-fw/src/device/radio.rs`'s copy of this function
    /// for the full rationale (unchanged here).
    pub fn play_boot_tune(
        &mut self,
        syst: &mut SYST,
        tune: &[(u8, u8); 48],
        mut should_abort: impl FnMut(&mut SYST) -> bool,
    ) -> bool {
        if *tune == pro_hardware_core::boot_tune::STARTUP_TUNE {
            let mut player=LocalBootPlayer{radio:self,syst,abort:should_abort,speaker_connected:false};
            let complete=pro_hardware_core::boot_tune::play_once(&mut player);
            player.radio.set_speaker(false);
            player.radio.fd6818.tx_single_tone_off(player.syst,false);
            player.radio.fd6818.set_af_out(player.syst,AfOutState::Mute,
                player.radio.cfg.wide_band,player.radio.cfg.modulation);
            player.radio.fd6818.set_scramble(player.syst,player.radio.scramble_level);
            return !complete;
        }
        let mut speaker_connected = false;

        for &(tone_index, duration) in tune {
            if tone_index == 0 && duration == 0 {
                break;
            }
            let hz_div_10 = if tone_index == 0 {
                0 // rest
            } else {
                match BOOT_TUNE_HZ_DIV_10.get((tone_index - 1) as usize) {
                    Some(&hz) => hz,
                    None => break,
                }
            };
            self.fd6818.tx_single_tone_on(syst, hz_div_10, false);
            if !speaker_connected {
                delay::ms(syst, TONE_SETTLE_MS);
                self.set_speaker(true);
                speaker_connected = true;
            }

            let mut remaining_ms = duration as u32 * BOOT_TUNE_PERIOD_MS;
            while remaining_ms > 0 {
                let slice = remaining_ms.min(BOOT_TUNE_PERIOD_MS);
                delay::ms(syst, slice);
                remaining_ms -= slice;
                if should_abort(syst) {
                    self.set_speaker(false);
                    self.fd6818.tx_single_tone_off(syst, false);
                    return true;
                }
            }
        }
        self.set_speaker(false);
        self.fd6818.tx_single_tone_off(syst, false);

        let state = if self.audio_open {
            AfOutState::RxAudio
        } else {
            AfOutState::Mute
        };
        self.fd6818
            .set_af_out(syst, state, self.cfg.wide_band, self.cfg.modulation);
        self.fd6818.set_scramble(syst, self.scramble_level);
        self.set_speaker(self.audio_open);
        false
    }

    fn play_mdc1200_tone(&mut self, syst: &mut SYST) {
        self.fd6818.enter_mdc1200_mode(syst);
        self.fd6818.mdc1200_tone_tx(syst);
        self.fd6818.exit_mdc1200_mode(syst);
    }

    fn play_tone_sequence(
        &mut self,
        syst: &mut SYST,
        tones: &[(u8, u8)],
        key_tx: bool,
        local_speaker: bool,
    ) {
        let mut speaker_connected = false;
        for &(hz_div_10, duration_10ms) in tones {
            self.fd6818
                .tx_single_tone_on(syst, hz_div_10 as u16, key_tx);
            if local_speaker && !speaker_connected {
                delay::ms(syst, TONE_SETTLE_MS);
                self.set_speaker(true);
                speaker_connected = true;
            }
            delay::ms(syst, duration_10ms as u32 * 10);
        }
        if local_speaker {
            self.set_speaker(false);
        }
        if key_tx {
            self.fd6818.finish_tx_audio(syst);
            return;
        }
        self.fd6818.tx_single_tone_off(syst, false);
        self.fd6818.set_scramble(syst, self.scramble_level);

        let state = if self.audio_open {
            AfOutState::RxAudio
        } else {
            AfOutState::Mute
        };
        self.fd6818
            .set_af_out(syst, state, self.cfg.wide_band, self.cfg.modulation);
        self.fd6818.set_scramble(syst, self.scramble_level);
        if local_speaker {
            self.set_speaker(self.audio_open);
        }
    }

    pub fn rtone_on(&mut self, syst: &mut SYST, hz_div_10: u16) {
        self.fd6818.tx_single_tone_on(syst, hz_div_10, true);
    }

    pub fn rtone_off(&mut self, syst: &mut SYST) {
        self.fd6818.tx_single_tone_off(syst, true);
        self.fd6818.set_scramble(syst, self.scramble_level);
    }

    /// Local-only sidetone
    pub fn sidetone_on(&mut self, syst: &mut SYST, hz_div_10: u16) {
        self.fd6818.tx_single_tone_on(syst, hz_div_10, false);
        self.set_speaker(true);
    }

    pub fn sidetone_off(&mut self, syst: &mut SYST) {
        self.set_speaker(false);
        self.fd6818.tx_single_tone_off(syst, false);
        self.fd6818.set_scramble(syst, self.scramble_level);
    }

    pub fn toggle_monitor(&mut self) {
        self.monitor = !self.monitor;
    }

    pub fn set_monitor(&mut self, on: bool) {
        self.monitor = on;
    }

    pub fn is_monitor(&self) -> bool {
        self.monitor
    }

    // squelch / RSSI

    pub fn rssi_open(&self) -> bool {
        self.rssi_open
    }

    pub fn chip_squelch_open(&mut self, syst: &mut SYST) -> bool {
        self.fd6818.squelch_open(syst)
    }

    pub fn poll_squelch(&mut self, syst: &mut SYST, debounce_ticks: u8) -> bool {
        if self.audio_open && self.fd6818.tail_detected(syst) && !self.monitor {
            self.audio_open = false;
            self.sq_debounce = 0;
            self.fd6818.set_af_out(
                syst,
                AfOutState::Mute,
                self.cfg.wide_band,
                self.cfg.modulation,
            );
            self.set_speaker(false);
            self.update_rx_led(syst);
            return false;
        }

        let rssi_open = self.fd6818.squelch_open(syst);

        if rssi_open != self.rssi_open {
            self.rssi_debounce += 1;
            if self.rssi_debounce >= debounce_ticks {
                self.rssi_open = rssi_open;
                self.rssi_debounce = 0;
            }
        } else {
            self.rssi_debounce = 0;
        }

        let tone_ok = match self.cfg.subaudio_rx {
            SubAudio::None => true,
            SubAudio::Ctcss(_) | SubAudio::Dcs { .. } => self.fd6818.subaudio_matched(syst),
        };
        let open = self.monitor || (rssi_open && tone_ok);
        if open != self.audio_open {
            self.sq_debounce += 1;
            if self.sq_debounce >= debounce_ticks {
                self.audio_open = open;
                self.sq_debounce = 0;
                let state = if open {
                    AfOutState::RxAudio
                } else {
                    AfOutState::Mute
                };
                self.fd6818
                    .set_af_out(syst, state, self.cfg.wide_band, self.cfg.modulation);
                self.set_speaker(open);
            }
        } else {
            self.sq_debounce = 0;
        }
        self.update_rx_led(syst);
        self.audio_open
    }

    pub fn stop_for_app(&mut self, syst: &mut SYST) {
        // An app gets a clean audio path; leaving it re-enters RX, which
        // restores the channel's scramble.
        self.fd6818.set_scramble(syst, 0);
        self.fd6818.set_af_out(
            syst,
            AfOutState::Mute,
            self.cfg.wide_band,
            self.cfg.modulation,
        );
        self.audio_open = false;
        self.sq_debounce = 0;
        self.rssi_open = false;
        self.rssi_debounce = 0;
        self.set_rx_led(syst, false);
        self.set_speaker(false);
        self.rf_sleep(syst);
    }

    pub fn rssi(&mut self, syst: &mut SYST) -> u16 {
        self.fd6818.get_rssi(syst)
    }

    pub fn set_agc_fix(&mut self, syst: &mut SYST, rank: Option<u8>) {
        self.fd6818.set_agc_fix(syst, rank);
    }

    pub fn app_af_out(&mut self, syst: &mut SYST, on: bool) {
        let state = if on {
            AfOutState::RxAudio
        } else {
            AfOutState::Mute
        };
        self.fd6818
            .set_af_out(syst, state, self.cfg.wide_band, self.cfg.modulation);
        self.audio_open = on;
        self.set_speaker(on);
        self.update_rx_led(syst);
    }

    pub fn audio_is_open(&self) -> bool {
        self.audio_open
    }

    pub fn read_rf_gains(&mut self, syst: &mut SYST) -> (u8, u8, u8, u16) {
        self.fd6818.read_rf_gains(syst)
    }

    pub fn adjust_rf_gain(&mut self, syst: &mut SYST, menu: u8, up: bool) {
        self.fd6818.adjust_rf_gain(syst, menu, up);
    }

    // TX / RX state machine
    pub fn end_manual_voice(&mut self, syst: &mut SYST) {
        crate::hal::manual_tx::stop(1);
        self.fd6818.manual_voice_restore(syst);
        self.enter_rx(syst);
    }

    pub fn manual_debug(&self) -> [u8; 36] { self.fd6818.manual_debug() }

    pub fn enter_rx(&mut self, syst: &mut SYST) {
        self.fd6818.idle(syst);
        self.fd6818.pa_off(syst);
        self.fd6818.set_tx_band_off(syst);
        self.fd6818.power_rx(syst);
        self.rf_parked = false;
        self.fd6818.set_scramble(syst, self.scramble_level);
        let tuned_freq_hz = if matches!(self.cfg.modulation, Modulation::Usb | Modulation::Cw) {
            self.cfg.freq_hz.saturating_add_signed(self.rit_offset_hz)
        } else {
            self.cfg.freq_hz
        };
        self.fd6818.set_frequency_hz(syst, tuned_freq_hz);
        self.fd6818.set_wide_bandwidth(syst, self.cfg.wide_band);
        self.fd6818
            .set_squelch_level(syst, self.cfg.freq_hz, self.sql_level);
        self.fd6818.enable_rx_subaudio(syst, self.cfg.subaudio_rx);
        self.fd6818.apply_modulation(syst, self.cfg.modulation);
        self.assert_band(syst, self.band());
        self.fd6818.rx_on(syst);

        self.fd6818.set_af_out(
            syst,
            AfOutState::Mute,
            self.cfg.wide_band,
            self.cfg.modulation,
        );
        self.audio_open = false;
        self.sq_debounce = 0;
        self.rssi_open = false;
        self.rssi_debounce = 0;
        // REG 0x33 may have been restored from a TX snapshot: always rewrite.
        self.tx_led.invalidate();
        self.rx_led.invalidate();
        self.set_tx_led(syst, false);
        self.set_rx_led(syst, false);
        self.set_speaker(false);
        self.fd6818.enter_dtmf_mode(syst, false);
        self.tx_state = false;
    }

    /// Lightweight frequency retune while staying in RX mode. Does not reset
    /// squelch, subaudio, or audio path, only programs the PLL, reasserts
    /// the front-end band, and re-enters RX.
    pub fn retune_rx(&mut self, syst: &mut SYST, freq_hz: u32, wide: bool) {
        self.cfg.freq_hz = freq_hz;
        self.cfg.wide_band = wide;
        self.assert_band(syst, Self::band_of(freq_hz));
        self.fd6818.set_frequency_hz(syst, freq_hz);
        self.fd6818.set_wide_bandwidth(syst, wide);
        self.fd6818.rx_on(syst);
    }

    #[must_use]
    pub fn enter_tx(&mut self, syst: &mut SYST) -> bool {
        self.enter_tx_kind(syst, false)
    }

    pub fn enter_packet_tx(&mut self, syst: &mut SYST) -> bool {
        self.enter_tx_kind(syst, true)
    }

    fn enter_tx_kind(&mut self, syst: &mut SYST, packet: bool) -> bool {
        if crate::HARDWARE_TEST {
            return false;
        }
        if !self.tx_allowed.allows(self.cfg.tx_freq_hz) || self.cfg.modulation != Modulation::Fm {
            return false;
        }
        let Some((factory,targets,cts))=self.pro_tx_profile.take() else {return false;};
        self.set_speaker(false);
        // Before keying: the TX sequence keeps REG 0x33's non-band bits as found,
        // so set the stock TX indicator state (green off, red on) now. A failed
        // start goes through enter_rx, which clears red; the PA cut clears it too.
        self.set_rx_led(syst, false);
        self.set_tx_led(syst, true);
        let power=match self.cfg.power {Power::Low=>0,Power::Mid=>1,Power::High=>2};
        let mic=Some(self.fd6818.pro_mic_step());
        let tail=if self.tail_elimination && !packet {Some(cts)} else {None};
        let result=self.fd6818.manual_voice_start(syst,self.cfg.tx_freq_hz,factory,targets,power,
            self.cfg.wide_band,mic,tail,false,self.cfg.subaudio_tx,self.scramble_level,packet);
        self.rf_parked = false;
        self.tx_state = result.is_some();
        if result.is_none() {self.enter_rx(syst);}
        result.is_some()
    }

    pub fn end_packet_tx(&mut self, syst: &mut SYST) {
        // Cut RF before touching generators/restoring voice state, on every exit.
        crate::hal::manual_tx::stop(1);
        self.set_tx_led(syst, false);
        self.fd6818.afsk_disable_tones(syst);
        self.fd6818.manual_voice_restore(syst);
        self.tx_state = false; // Controller restores the listening config, then RX.
    }

    /// `roger` is false when an app keyed the transmitter: its data shouldn't
    /// get a roger tone tacked on.
    pub fn end_tx(&mut self, syst: &mut SYST, roger: bool) {
        match if roger {
            self.roger_tone
        } else {
            RogerTone::Off
        } {
            RogerTone::Off => {}
            RogerTone::Roger => self.play_roger_tone(syst, &ROGER_TONES),
            RogerTone::Mdc1200 => self.play_mdc1200_tone(syst),
            RogerTone::Coin => self.play_roger_tone(syst, &COIN_TONES),
            RogerTone::MorseK => self.play_roger_tone(syst, &MORSE_K_TONES),
            RogerTone::Chirp => self.play_roger_tone(syst, &CHIRP_TONES),
        }
        self.fd6818.finish_tx_audio(syst);
        crate::hal::manual_tx::release();
        while crate::hal::manual_tx::active() {delay::ms(syst,1);}
        if self.rptrl > 0 {
            delay::ms(syst, self.rptrl as u32 * 100);
        }
        self.enter_rx(syst);
        self.fd6818.manual_voice_restore(syst);
        self.tx_state=false;
    }

    pub fn rf_sleep(&mut self, syst: &mut SYST) {
        self.fd6818.sleep(syst);
        self.rf_parked = true;
    }

    pub fn tune_search_candidate(&mut self, syst: &mut SYST, freq_hz: u32, uhf_path: bool) {
        self.fd6818.idle(syst);
        self.fd6818.set_frequency_hz(syst, freq_hz);
        self.fd6818.set_wide_bandwidth(syst, true);
        self.assert_band(syst, if uhf_path { Band::Uhf } else { Band::Vhf });
        self.fd6818.rx_on(syst);
    }

    pub fn freq_scan_enable(&mut self, syst: &mut SYST) {
        self.fd6818.freq_scan_enable(syst);
    }

    pub fn freq_scan_disable(&mut self, syst: &mut SYST) {
        self.fd6818.freq_scan_disable(syst);
    }

    pub fn check_freq_scan(&mut self, syst: &mut SYST) -> Option<u32> {
        self.fd6818.check_freq_scan(syst)
    }

    pub fn set_subaudio_scan_filter(&mut self, syst: &mut SYST, enabled: bool) {
        self.fd6818.set_subaudio_scan_filter(syst, enabled);
    }

    pub fn raw_read_register(&mut self, reg: u8) -> u16 {
        self.fd6818.raw_read_register(reg)
    }
    pub fn raw_write_register(&mut self, reg: u8, value: u16) -> bool {
        self.fd6818.raw_write_register(reg, value)
    }
    pub fn detect_subaudio_raw(&mut self, syst: &mut SYST) -> RawTone {
        self.fd6818.detect_subaudio_raw(syst)
    }

    pub fn correct_measured_freq_word(&self, raw_word: u32) -> u32 {
        self.fd6818.correct_measured_freq_word(raw_word)
    }
}

pub fn ctcss_raw_to_tenths_hz(raw: u16) -> u16 {
    Fd6818::ctcss_raw_to_tenths_hz(raw)
}

pub fn find_standard_ctcss(tenths_hz: u16, table: &[u16]) -> Option<u16> {
    Fd6818::find_standard_ctcss(tenths_hz, table)
}

pub fn find_standard_dcs(raw23: u32, table: &[u16]) -> Option<u16> {
    Fd6818::find_standard_dcs(raw23, table)
}
