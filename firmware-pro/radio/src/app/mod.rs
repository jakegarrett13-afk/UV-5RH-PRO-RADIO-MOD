mod convert;
mod input;
mod keyfn;
mod keys;
mod launcher;
mod modes;
pub(crate) mod overlay;
mod scan;
mod settings;
mod side;
mod side_ops;
mod tx;
mod physical_ptt;
pub(crate) mod aprs;

use convert::*;
use input::*;

use crate::device::flashlight::Flashlight;
use crate::device::fm_radio::FmRadio;
use crate::device::keypad::Keypad;
use crate::device::radio::{
    BandLock, ChannelConfig, Modulation, Power, Radio, RogerTone, SubAudio,
};
use crate::device::storage::Storage;
use crate::flash_map::{self, addr};
use cortex_m::peripheral::SYST;

pub const FIRMWARE_VERSION: &str = env!("GIT_VERSION");

const STEP_LIST_DECI_HZ: [u32; 9] = [250, 500, 625, 1000, 1250, 2000, 2500, 5000, 10000];
const DEFAULT_STEP_INDEX: u8 = 3;

const MAX_CHANNEL_NUM: u16 = 999;

const VFO_INPUT_DIGITS: usize = 6;
const CHANNEL_INPUT_DIGITS: usize = 3;

const DUAL_STANDBY_HOLD_TICKS: u16 = 10;
const TICKS_PER_SECOND: u16 = 100;

const NO_CHANNELS_HOLD_TICKS: u16 = 200;

const RX_BLINK_HALF_PERIOD: u16 = 5;

const DTMF_DIAL_MAX_DIGITS: usize = 16;

const POWER_SAVE_IDLE_TICKS: u16 = 1000;
const POWER_SAVE_AWAKE_TICKS: u16 = 10;
const POWER_SAVE_SLEEP_TICKS_PER_LEVEL: u16 = 10;


/// TODO: calibrate per band
const RSSI_DBM_BASE: i16 = 160 + 10;

pub fn rssi_raw_to_dbm(raw: u16) -> i32 {
    raw as i32 - RSSI_DBM_BASE as i32
}

pub fn s_meter_level_of(dbm: i32) -> u8 {
    let pos = (-dbm).clamp(53, 141);
    if pos >= 93 {
        map(pos, 141, 93, 1, 9).clamp(1, 9) as u8
    } else {
        (9 + map(pos, 93, 53, 0, 4).clamp(0, 4)) as u8
    }
}

pub fn s_meter_s_number_of(dbm: i32) -> u8 {
    map((-dbm).clamp(53, 141), 141, 93, 1, 9).clamp(1, 9) as u8
}

pub fn s_meter_over_s9_of(dbm: i32) -> i32 {
    (93 - (-dbm).clamp(53, 141)).max(0)
}

pub const BATTERY_CAL_REFERENCE_CV: u16 = 760;

const VOX_THRESHOLD_TABLE: [u8; 11] = [127, 52, 62, 72, 84, 95, 106, 117, 125, 132, 140];
const VOX_TX_HYSTERESIS: u8 = 8;
const VOX_HOLD_AFTER_RX_TICKS: u8 = 150;
const VOX_HOLD_AFTER_KEY_TICKS: u8 = 40;
const VOX_HOLD_AFTER_TX_FAIL_TICKS: u8 = 120;
const VOX_HOLD_AFTER_PTT_TICKS: u8 = 100;

const RTONE_HZ_DIV_10: [u16; 4] = [100, 145, 175, 210];

// Mode
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Standby,
    Gps,
    AppMenu,
    ToolsMenu,
    Aprs,
    Scan,
    ModeMenu,
    RangeInput,
    /// running external app from spi flash
    External(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ChVfoMode {
    Vfo,
    Channel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChannelDisplayMode {
    Frequency,
    Name,
    NameFreq,
}

pub struct App<'a> {
    pub radio: Radio<'a>,
    chip_id: u16,
    keypad: Keypad<'a>,
    storage: Storage<'a>,
    flashlight: Flashlight<'a>,
    mode: Mode,
    sides: [side::Side; 2],
    settings: flash_map::Settings,
    launcher_index: usize,
    tools_index: usize,
    pub(crate) aprs: aprs::State,
    chan_mode: u8,
    /// Name and short name of the selected band, read once when it's chosen.
    band_label: [u8; modes::BAND_LABEL],
    mode_menu_index: usize,
    range_lo_hz: u32,
    range_hi_hz: u32,
    range_stage: u8,
    range_err: bool,

    master: usize,
    watching: usize,
    /// Saves the selected channel/side once stable: the PRO has no soft power
    /// key, so power can be cut at any moment.
    channel_saver: pro_hardware_core::channel_state::Saver,
    last_signal_side: Option<usize>,

    last_signal_peak: Option<(u8, u8)>,
    signal_held: bool,

    input: DigitInput<VFO_INPUT_DIGITS>,
    key_lock: bool,
    transmitting: bool,
    manual_tx_started: bool,
    manual_tx_count: u16,
    manual_last_power: u8,
    manual_last_duration: u32,
    manual_last_word: u16,
    tx_prohibited: bool,
    dual_standby: bool,
    dual_hold_ticks: u16,
    tot_ticks: u16,

    key_idle_ticks: u16,
    vox_det_dly: u8,
    vox_work_dly: u8,
    vox_active: bool,
    rtone_sounding: bool,
    rtone_self_keyed: bool,

    /// Ticks remaining to show the "NO CHANNELS" overlay after a VFO/Channel
    /// toggle finds nothing programmed. 0 = not showing.
    no_channels_ticks: u16,
    blink_phase: u16,
    /// Runtime "current call target" override:
    /// sticky across PTTs, set by a 3-digit manual DTMF dial, cleared
    /// whenever the active channel changes. Falls back to the side's own
    /// `ani_target` (a contact-table index) when `None`.
    ani_target_override: Option<[u8; 3]>,
    /// `Some` while the standby DTMF dial input box (`*` key) is open;
    /// `None` the rest of the time (normal standby display).
    dtmf_dial: Option<DigitInput<DTMF_DIAL_MAX_DIGITS>>,

    battery_cal: [u8; addr::DEV_BATT_LEN],
    battery_bars: u8,
    battery_samples: [u16; 4],
    battery_sample_idx: usize,

    rssi_raw: u8,
    mic_level: u8,

    channel_display_mode: ChannelDisplayMode,

    power_save: bool,
    ps_asleep: bool,
    ps_idle_ticks: u16,
    ps_cycle_ticks: u16,

    bl_deadline_ms: u32,

    scan: scan::ScanState,

    /// fm radio chip drvier
    /// keep for overlay::api_fm_*
    fm_radio: FmRadio<'a>,

    /// UTC seconds since 2000-01-01T00:00:00Z, `abi::UTC_NOT_SET` until
    /// somebody sets it
    utc_secs: u32,
    /// 10ms ticks not yet carried into `utc_secs`.
    utc_frac: u16,
}

impl<'a> App<'a> {
    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
    #[inline(never)]
    pub fn new(
        mut radio: Radio<'a>,
        chip_id: u16,
        keypad: Keypad<'a>,
        mut storage: Storage<'a>,
        flashlight: Flashlight<'a>,
        fm_radio: FmRadio<'a>,
        default_cfg: ChannelConfig,
        syst: &mut SYST,
    ) -> Self {
        let vfo_payload = storage.load_vfo_raw();
        let settings = storage
            .load_settings()
            .unwrap_or(flash_map::Settings::DEFAULT);
        let battery_cal = storage.read_battery_calibration();

        let mut sides = [
            side::Side {
                vfo_chan: ChVfoMode::Vfo,
                channel_num: 0,
                freq_step: DEFAULT_STEP_INDEX,
                rx_freq_hz: default_cfg.freq_hz,
                tx_freq_hz: default_cfg.tx_freq_hz,
                freq_dir: 0,
                offset_hz: 0,
                reversed: false,
                rx_only: false,
                ani_target: None,
                scramble: 0,
                busy_lock: false,
                cfg: default_cfg,
                name: [0; 12],
                vfo_backup: side::VfoBackup {
                    rx_freq_hz: default_cfg.freq_hz,
                    freq_dir: 0,
                    offset_hz: 0,
                    wide_band: default_cfg.wide_band,
                    power: default_cfg.power,
                    subaudio_tx: default_cfg.subaudio_tx,
                    subaudio_rx: default_cfg.subaudio_rx,
                    ani_target: None,
                    scramble: 0,
                    busy_lock: false,
                },
            },
            side::Side {
                vfo_chan: ChVfoMode::Vfo,
                channel_num: 0,
                freq_step: DEFAULT_STEP_INDEX,
                rx_freq_hz: default_cfg.freq_hz,
                tx_freq_hz: default_cfg.tx_freq_hz,
                freq_dir: 0,
                offset_hz: 0,
                reversed: false,
                rx_only: false,
                ani_target: None,
                scramble: 0,
                busy_lock: false,
                cfg: default_cfg,
                name: [0; 12],
                vfo_backup: side::VfoBackup {
                    rx_freq_hz: default_cfg.freq_hz,
                    freq_dir: 0,
                    offset_hz: 0,
                    wide_band: default_cfg.wide_band,
                    power: default_cfg.power,
                    subaudio_tx: default_cfg.subaudio_tx,
                    subaudio_rx: default_cfg.subaudio_rx,
                    ani_target: None,
                    scramble: 0,
                    busy_lock: false,
                },
            },
        ];

        if let Some(buf) = vfo_payload {
            for (half, s) in sides.iter_mut().enumerate() {
                let bytes: [u8; addr::VFO_SIZE as usize] = buf
                    [half * addr::VFO_SIZE as usize..(half + 1) * addr::VFO_SIZE as usize]
                    .try_into()
                    .unwrap();
                let vfo = flash_map::VfoMode::from_bytes(&bytes);
                if vfo.freq_deci_hz() != 0 {
                    s.load_vfo(&vfo);
                }
            }
        }

        // Restore each side's last active mode (VFO vs Channel), modulation
        // and the selected A/B side.
        let stored_channel_state = storage.load_channel_state();
        let mut master = 0;
        if let Some(state) = stored_channel_state {
            let (saved_sides, saved_master) = pro_hardware_core::channel_state::decode(&state);
            master = saved_master;
            for (s, saved) in sides.iter_mut().zip(saved_sides) {
                let num = saved.number.min(MAX_CHANNEL_NUM);
                if saved.channel_mode && !storage.is_channel_empty(num) {
                    let ch = storage.read_channel(num);
                    s.load_channel(num, &ch);
                }
                // Channels take their modulation from their band.
                if s.vfo_chan == ChVfoMode::Vfo {
                    s.cfg.modulation = modulation_from_raw(saved.modulation);
                }
            }
        }

        // First power-on: open on channel 1 rather than a bare VFO.
        if stored_channel_state.is_none() && !storage.is_channel_empty(0) {
            let ch = storage.read_channel(0);
            for s in sides.iter_mut() {
                s.load_channel(0, &ch);
            }
        }

        let (chan_mode, range_lo_hz, range_hi_hz) = modes::restore(&settings, &mut storage);
        let band_label =
            modes::band_label(&mut storage, chan_mode).unwrap_or([0; modes::BAND_LABEL]);

        let selected = &sides[master];
        radio.set_frequency(selected.cfg.freq_hz);
        radio.set_tx_frequency(selected.cfg.tx_freq_hz);
        radio.set_power(selected.cfg.power);
        radio.set_subaudio_tx(selected.cfg.subaudio_tx);
        radio.set_subaudio_rx(selected.cfg.subaudio_rx);
        radio.set_modulation(selected.cfg.modulation);
        radio.set_scramble_value(selected.scramble);

        let aprs = aprs::State::new(storage.load_aprs().unwrap_or_default());
        let mut app = App {
            radio,
            chip_id,
            keypad,
            storage,
            mode: Mode::Standby,
            sides,
            settings,
            launcher_index: 0,
            tools_index: 0,
            aprs,
            chan_mode,
            band_label,
            mode_menu_index: 0,
            range_lo_hz,
            range_hi_hz,
            range_stage: 0,
            range_err: false,
            master,
            watching: master,
            channel_saver: pro_hardware_core::channel_state::Saver::new(stored_channel_state),
            last_signal_side: None,
            last_signal_peak: None,
            signal_held: false,
            input: DigitInput::new(),
            key_lock: false,
            transmitting: false,
            manual_tx_started: false,
            manual_tx_count: 0,
            manual_last_power: 255,
            manual_last_duration: 0,
            manual_last_word: 0,
            tx_prohibited: false,
            flashlight,
            dual_standby: settings.dual_standby,
            dual_hold_ticks: DUAL_STANDBY_HOLD_TICKS,
            tot_ticks: 0,
            key_idle_ticks: 0,
            vox_det_dly: 0,
            vox_work_dly: 0,
            vox_active: false,
            rtone_sounding: false,
            rtone_self_keyed: false,
            no_channels_ticks: 0,
            blink_phase: 0,
            ani_target_override: None,
            dtmf_dial: None,
            battery_cal,
            battery_bars: 4,
            battery_samples: [u16::MAX; 4],
            battery_sample_idx: 0,
            rssi_raw: 0,
            mic_level: 0,
            channel_display_mode: channel_display_mode_from_u8(settings.channel_display_mode),
            power_save: false,
            ps_asleep: false,
            ps_idle_ticks: POWER_SAVE_IDLE_TICKS,
            ps_cycle_ticks: 0,
            bl_deadline_ms: pro_hardware_core::backlight::deadline(crate::hal::uptime::now_ms(),settings.backlight_time),
            scan: scan::ScanState::new(),
            fm_radio,
            utc_secs: bf5rh_abi::UTC_NOT_SET,
            utc_frac: 0,
        };
        app.apply_settings_to_hw(syst);
        app
    }

    pub(crate) fn apply_settings_to_hw(&mut self, syst: &mut SYST) {
        let s = self.settings;
        self.radio.set_sql_level(syst, s.sql_level);
        self.radio.set_tail_elimination(s.tail_elimination);
        self.radio.set_rptrl(s.rptrl);
        self.radio.set_beeps_enabled(s.beeps_switch);
        self.radio.set_mic_gain_setting(s.boot_text_line2[10]);
        self.radio.set_roger_tone(RogerTone::from_u8(s.roger_tone));
        self.radio.set_rit_offset(s.rit_offset as i32 * 10);
        self.radio
            .set_tx_allowed(BandLock::from_u8(s.band_lock).tx_ranges());
        self.set_dual_standby(syst, s.dual_standby);
        self.set_channel_display_mode(channel_display_mode_from_u8(s.channel_display_mode));
        self.note_backlight_activity();
    }

    // UTC wall clock
    pub fn utc_offset_minutes(&self) -> i16 {
        pro_hardware_core::local_time::offset_minutes(&self.settings.boot_text_line2)
    }

    pub fn adjust_utc_offset(&mut self, direction: i16) {
        pro_hardware_core::local_time::adjust(&mut self.settings.boot_text_line2, direction);
        self.save_settings();
    }

    pub fn local_clock(&self) -> Option<u32> {
        if crate::hal::gps::navigation().position.is_none() || self.utc_secs == bf5rh_abi::UTC_NOT_SET {
            return None;
        }
        Some(pro_hardware_core::local_time::seconds_of_day(self.utc_secs, self.utc_offset_minutes()))
    }

    pub fn utc_secs(&self) -> u32 {
        self.utc_secs
    }

    pub fn set_utc_secs(&mut self, secs: u32) {
        self.utc_secs = secs;
        self.utc_frac = 0;
    }

    /// `ticks` is 10ms units, same cadence as `poll_tot`. An unset clock stays
    /// unset rather than counting up from the epoch.
    pub fn poll_clock(&mut self, ticks: u16) {
        if self.utc_secs == bf5rh_abi::UTC_NOT_SET {
            return;
        }
        self.utc_frac += ticks;
        while self.utc_frac >= 100 {
            self.utc_frac -= 100;
            self.utc_secs = self.utc_secs.wrapping_add(1);
        }
    }

    // dual standby
    pub fn set_dual_standby(&mut self, syst: &mut SYST, enabled: bool) {
        self.dual_standby = enabled;
        self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;

        // force radio to watch current master side
        if !enabled && self.watching != self.master {
            self.watching = self.master;
            self.apply_watching_to_radio(syst);
        }
    }

    pub fn poll_dual_standby(&mut self, syst: &mut SYST, signal_present: bool) {
        if signal_present {
            self.last_signal_side = Some(self.watching);
        }
        if signal_present && !self.radio.is_monitor() && !matches!(self.mode, Mode::External(_)) {
            let peak = match self.last_signal_peak {
                Some((_, peak)) if self.signal_held => peak.max(self.rssi_raw),
                _ => self.rssi_raw,
            };
            self.last_signal_peak = Some((self.watching as u8, peak));
            self.signal_held = true;
        } else {
            self.signal_held = false;
        }
        if !self.dual_standby || self.mode != Mode::Standby || self.transmitting {
            return;
        }
        if self.power_save {
            return;
        }
        if self.radio.is_monitor() {
            if self.watching != self.master {
                self.watching = self.master;
                self.apply_watching_to_radio(syst);
            }
            self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
            return;
        }
        if signal_present {
            self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
            return;
        }
        if self.dual_hold_ticks > 0 {
            self.dual_hold_ticks -= 1;
            return;
        }
        self.dual_hold_ticks = DUAL_STANDBY_HOLD_TICKS;
        self.watching = 1 - self.watching;
        self.apply_watching_to_radio(syst);
    }

    fn note_power_save_activity(&mut self, syst: &mut SYST) {
        if self.ps_asleep {
            self.radio.enter_rx(syst);
            self.ps_asleep = false;
        }
        self.power_save = false;
        self.ps_idle_ticks = POWER_SAVE_IDLE_TICKS;
        self.ps_cycle_ticks = 0;
    }

    fn reset_power_save(&mut self, syst: &mut SYST) {
        self.note_power_save_activity(syst);
    }

    pub fn power_save_is_asleep(&self) -> bool {
        self.ps_asleep
    }

    pub fn poll_power_save(&mut self, syst: &mut SYST) {
        if self.settings.save_level == 0 || self.mode != Mode::Standby || self.transmitting {
            if self.ps_idle_ticks != POWER_SAVE_IDLE_TICKS || self.ps_asleep {
                self.note_power_save_activity(syst);
            }
            return;
        }

        if !self.ps_asleep && (self.radio.rssi_open() || self.radio.audio_is_open()) {
            self.power_save = false;
            self.ps_idle_ticks = POWER_SAVE_IDLE_TICKS;
            self.ps_cycle_ticks = 0;
            return;
        }

        if self.ps_idle_ticks > 0 {
            self.ps_idle_ticks -= 1;
            return;
        }

        self.power_save = true;
        if self.ps_cycle_ticks > 0 {
            self.ps_cycle_ticks -= 1;
            return;
        }

        if self.ps_asleep {
            self.radio.enter_rx(syst);
            self.ps_asleep = false;
            self.ps_cycle_ticks = POWER_SAVE_AWAKE_TICKS;
        } else {
            // About to sleep: if dual-standby is on, hand the *next* wake
            // to the other side. Only the cached config is pushed here,
            // the side we just woke up on already got its fair squelch
            // check during the awake window that's ending now.
            if self.dual_standby {
                self.watching = 1 - self.watching;
                self.push_watching_config();
            }
            self.radio.rf_sleep(syst);
            self.ps_asleep = true;
            self.ps_cycle_ticks =
                self.settings.save_level as u16 * POWER_SAVE_SLEEP_TICKS_PER_LEVEL;
        }
    }

    // backlight
    fn note_backlight_activity(&mut self) {
        self.bl_deadline_ms = pro_hardware_core::backlight::deadline(crate::hal::uptime::now_ms(),self.settings.backlight_time);
    }

    pub fn poll_backlight(&mut self) {
        if self.radio.audio_is_open() {
            self.note_backlight_activity();
        }
    }

    pub fn backlight_should_be_on(&self) -> bool {
        pro_hardware_core::backlight::on(crate::hal::uptime::now_ms(),self.bl_deadline_ms,self.settings.backlight_time,self.transmitting)
    }

    pub fn backlight_remaining_ms(&self) -> u32 {
        pro_hardware_core::backlight::remaining(crate::hal::uptime::now_ms(),self.bl_deadline_ms)
    }

    pub fn reset_backlight_timeout(&mut self) { self.note_backlight_activity(); }

    // persistence
    fn save_vfo(&mut self) {
        let mut buf = [0u8; 64];
        for (half, s) in self.sides.iter().enumerate() {
            buf[half * 32..(half + 1) * 32].copy_from_slice(&s.to_vfo_bytes());
        }
        self.storage.save_vfo_raw(&buf);
    }

    fn save_settings(&mut self) {
        self.storage.save_settings(&self.settings);
    }

    fn channel_state_bytes(&self) -> [u8; pro_hardware_core::channel_state::BYTES] {
        use pro_hardware_core::channel_state::{encode, SideState};
        let state_of = |s: &side::Side| SideState {
            channel_mode: matches!(s.vfo_chan, ChVfoMode::Channel),
            number: s.channel_num,
            modulation: modulation_to_raw(s.cfg.modulation),
        };
        encode([state_of(&self.sides[0]), state_of(&self.sides[1])], self.master)
    }

    pub fn save_channel_state(&mut self) {
        let buf = self.channel_state_bytes();
        self.storage.save_channel_state(&buf);
        self.channel_saver.stored(buf);
    }

    /// Saves the selected channel/side after it has been stable for a moment,
    /// deferred while transmitting or scanning.
    pub fn poll_channel_state(&mut self) {
        let current = self.channel_state_bytes();
        let busy = self.transmitting || self.manual_tx_started || self.mode == Mode::Scan;
        if let Some(buf) = self.channel_saver.poll(current, crate::hal::uptime::now_ms(), busy) {
            self.storage.save_channel_state(&buf);
            self.channel_saver.stored(buf);
        }
    }

    pub(super) fn refresh_channel_display(&mut self, num: u16) {
        side_ops::refresh_channel_display(self, num);
    }

    fn load_channel_num(&mut self, num: u16) {
        side_ops::load_channel_num(self, num);
    }

    fn sync_watching_to_master(&mut self, syst: &mut SYST) {
        side_ops::sync_watching_to_master(self, syst);
    }

    // radio sync
    fn push_watching_config(&mut self) {
        side_ops::push_watching_config(self);
    }

    fn apply_watching_to_radio(&mut self, syst: &mut SYST) {
        side_ops::apply_watching_to_radio(self, syst);
    }

    // frequency / channel stepping
    fn step(&mut self, syst: &mut SYST, up: bool) {
        side_ops::step(self, syst, up);
    }

    fn commit_input(&mut self, syst: &mut SYST) {
        side_ops::commit_input(self, syst);
    }

    fn toggle_vfo_channel(&mut self, syst: &mut SYST) {
        side_ops::toggle_vfo_channel(self, syst);
    }

    fn switch_side(&mut self, syst: &mut SYST) {
        side_ops::switch_side(self, syst);
    }

    fn toggle_reverse(&mut self, syst: &mut SYST) {
        side_ops::toggle_reverse(self, syst);
    }

    fn toggle_power(&mut self, syst: &mut SYST) {
        side_ops::toggle_power(self, syst);
    }

    fn toggle_wide_narrow(&mut self, syst: &mut SYST) {
        side_ops::toggle_wide_narrow(self, syst);
    }

    fn toggle_modulation(&mut self, syst: &mut SYST) {
        side_ops::toggle_modulation(self, syst);
    }

    fn commit_side_change(&mut self, syst: &mut SYST) {
        side_ops::commit_side_change(self, syst);
    }

    // auto-lock
    fn reset_key_idle(&mut self) {
        self.key_idle_ticks = self.settings.key_auto_lock as u16 * 50;
    }

    pub fn poll_auto_lock(&mut self, syst: &mut SYST, rx_active: bool) {
        if self.settings.key_auto_lock == 0
            || self.key_lock
            || self.mode != Mode::Standby
            || self.transmitting
            || rx_active
        {
            return;
        }
        if self.key_idle_ticks > 0 {
            self.key_idle_ticks -= 1;
            if self.key_idle_ticks == 0 {
                self.key_lock = true;
                self.radio.play_beep(syst);
            }
        }
    }

    // VOX
    pub fn poll_vox(&mut self, syst: &mut SYST, mic_level: u8, rx_active: bool) {
        if self.vox_det_dly > 0 {
            self.vox_det_dly -= 1;
        }
        if self.vox_work_dly > 0 {
            self.vox_work_dly -= 1;
        }
        if !self.settings.vox_switch {
            return;
        }
        if self.mode != Mode::Standby || (!self.transmitting && rx_active) {
            self.vox_det_dly = VOX_HOLD_AFTER_RX_TICKS;
            return;
        }
        if self.vox_det_dly != 0 {
            return;
        }

        let level = self.settings.vox_level.clamp(1, 9) as usize;
        let mut threshold = VOX_THRESHOLD_TABLE[level];
        if self.transmitting {
            threshold = threshold.saturating_sub(VOX_TX_HYSTERESIS);
        }

        if mic_level > threshold {
            self.vox_work_dly = 50 + self.settings.vox_delay.min(15) * 10;
            if !self.transmitting {
                self.set_ptt(syst, true);
                if self.transmitting {
                    self.vox_active = true;
                } else {
                    self.vox_det_dly = VOX_HOLD_AFTER_TX_FAIL_TICKS;
                    self.vox_work_dly = 0;
                }
            }
        }
        if self.vox_active && self.vox_work_dly == 0 {
            self.vox_active = false;
            self.set_ptt(syst, false);
        }
    }

    // battery
    pub fn poll_battery(&mut self) {
        let raw = self.radio.read_battery_raw();
        if raw > 4095 {
            self.battery_samples.fill(u16::MAX);
            self.battery_bars = 0;
            return;
        }
        self.battery_samples[self.battery_sample_idx] = raw;
        self.battery_sample_idx = (self.battery_sample_idx + 1) & 3;
        self.battery_bars = pro_hardware_core::battery_bars(self.battery_raw12_avg()).unwrap_or(0);
    }

    pub fn init_battery_samples(&mut self) {
        for _ in 0..4 {
            self.poll_battery();
        }
    }

    pub fn battery_raw12_avg(&self) -> u16 {
        let mut sum = 0u32;
        let mut count = 0u32;
        for &raw in &self.battery_samples {
            if raw <= 4095 {
                sum += raw as u32;
                count += 1;
            }
        }
        if count == 0 { u16::MAX } else { (sum / count) as u16 }
    }

    pub fn battery_bars(&self) -> u8 {
        self.battery_bars
    }

    pub fn battery_voltage_cv(&self) -> u16 {
        pro_hardware_core::battery_voltage_cv(self.battery_raw12_avg()).unwrap_or(0)
    }

    pub fn set_rssi_raw(&mut self, val: u8) {
        self.rssi_raw = val;
    }

    pub fn rssi_dbm(&self) -> i32 {
        rssi_raw_to_dbm(self.rssi_raw as u16)
    }

    pub fn last_signal_peak(&self) -> Option<(usize, i32)> {
        self.last_signal_peak
            .map(|(side, raw)| (side as usize, rssi_raw_to_dbm(raw as u16)))
    }

    pub fn s_meter_level(&self) -> u8 {
        s_meter_level_of(self.rssi_dbm())
    }

    pub fn s_meter_s_number(&self) -> u8 {
        s_meter_s_number_of(self.rssi_dbm())
    }

    pub fn s_meter_over_s9_dbm(&self) -> i32 {
        s_meter_over_s9_of(self.rssi_dbm())
    }

    pub fn mic_level(&self) -> u8 {
        self.mic_level
    }

    pub fn set_mic_level(&mut self, level: u8) {
        self.mic_level = level;
    }

    pub fn poll_no_channels_notice(&mut self, ticks: u16) {
        self.no_channels_ticks = self.no_channels_ticks.saturating_sub(ticks);
    }

    pub fn no_channels_notice(&self) -> bool {
        self.no_channels_ticks > 0
    }

    pub fn poll_blink(&mut self) {
        self.blink_phase = self.blink_phase.wrapping_add(1);
    }

    pub fn rx_blink_on(&self) -> bool {
        (self.blink_phase / RX_BLINK_HALF_PERIOD).is_multiple_of(2)
    }

    // key dispatch
    pub fn poll_keys(&mut self, syst: &mut SYST) {
        self.keypad.poll(syst);
        while let Some(ev) = self.keypad.pop_event() {
            keys::dispatch(self, syst, ev);
        }
    }

    pub fn launcher_index(&self) -> usize {
        launcher::selected(self)
    }

    pub fn launcher_title(&self) -> &'static str { if self.mode == Mode::ToolsMenu { "APPS" } else { "MENU" } }

    pub fn poll_aprs(&mut self, syst: &mut SYST) { aprs::poll(self, syst); }

    pub fn cancel_aprs_request(&mut self) { self.aprs.pending = false; self.aprs.edit = aprs::Edit::None; }

    pub fn launcher_item_count(&self) -> usize {
        launcher::total_item_count()
    }

    pub fn launcher_label_at(&mut self, index: usize, w: &mut dyn core::fmt::Write) {
        launcher::label_at(self, index, w);
    }

    pub fn launcher_available_at(&mut self, index: usize) -> bool {
        launcher::is_available_at(self, index)
    }

    pub fn chip_id(&self) -> u16 {
        self.chip_id
    }

    // PTT
    pub fn set_ptt(&mut self, syst: &mut SYST, pressed: bool) {
        if self.manual_tx_started { return; }
        tx::set_ptt(self, syst, pressed);
    }

    pub fn normal_tx_available(&self) -> bool {
        let side = &self.sides[self.master];
        self.mode == Mode::Standby && !self.key_lock &&
            side.cfg.modulation == Modulation::Fm && !side.rx_only && !self.settings.tx_forbid &&
            pro_hardware_core::calibration::window(side.cfg.tx_freq_hz).is_some() &&
            self.radio.tx_frequency_allowed(side.cfg.tx_freq_hz)
    }

    pub fn disarm_manual_test(&mut self, syst: &mut SYST) {
        crate::hal::manual_tx::stop(3);
        self.poll_manual_tx(syst);
        self.transmitting=false;
    }

    pub fn set_physical_ptt(&mut self, syst: &mut SYST, pressed: bool) {
        physical_ptt::dispatch(self,syst,pressed);
    }

    pub fn poll_manual_tx(&mut self, syst: &mut SYST) {
        crate::hal::manual_tx::service();
        // A bus/setup failure can stop RF independently of the foreground owner.
        if self.transmitting && !crate::hal::manual_tx::active() {
            self.manual_last_duration=crate::hal::manual_tx::elapsed_ms();
            self.transmitting=false;
            self.radio.end_manual_voice(syst);
        }
    }

    pub fn manual_test_info(&self) -> [u8; 44] {
        let mut out = [0; 44];
        out[..4].copy_from_slice(b"TXG1");
        out[4..8].copy_from_slice(&self.radio.tx_freq_hz().to_le_bytes());
        out[8..12].copy_from_slice(&0u32.to_le_bytes()); // No development cutoff.
        out[12] = u8::from(self.normal_tx_available());
        out[13] = u8::from(crate::hal::manual_tx::active());
        out[14] = 0; // Voice/VOX/overlay TX available through normal settings.
        out[15] = crate::hal::manual_tx::reason() as u8;
        out[16..18].copy_from_slice(&self.manual_tx_count.to_le_bytes());
        out[18..20].copy_from_slice(&self.manual_last_word.to_le_bytes());
        let duration = if self.transmitting { crate::hal::manual_tx::elapsed_ms() }
                       else { self.manual_last_duration };
        out[20..24].copy_from_slice(&duration.to_le_bytes());
        out[24..28].copy_from_slice(&self.radio.tx_freq_hz().to_le_bytes());
        out[28] = u8::from(self.radio.ptt_asserted());
        out[29] = u8::from(self.radio.ptt_diagnostic().0);
        out[30] = crate::hal::manual_tx::stop_errors().min(255) as u8;
        out[31] = 4;
        out[32..36].copy_from_slice(&0u32.to_le_bytes()); // No PC arming window.
        out[36]=match self.sides[self.master].cfg.power { Power::Low=>0,Power::Mid=>1,Power::High=>2 };
        out[37]=self.manual_last_power; // Captured at TX start; PA readback is separate.
        out[38]=2; // Stock High is the maximum supported test level.
        out[39]=self.master as u8;
        out[40]=u8::from(self.sides[self.master].vfo_chan==ChVfoMode::Channel);
        out[42..44].copy_from_slice(&self.sides[self.master].channel_num.to_le_bytes());
        out
    }

    pub fn manual_test_visible(&self) -> bool { self.normal_tx_available() || self.manual_tx_started }

    pub fn manual_power_label(&self) -> &'static str {
        if !self.manual_test_visible() { "RX ONLY" }
        else { match self.sides[self.master].cfg.power {
            Power::Low=>"LOW TX",Power::Mid=>"MID TX",Power::High=>"HIGH TX",
        }}
    }

    pub fn manual_gain_info(&self) -> [u8; 8] {
        let mut out = [0; 8];
        out[..4].copy_from_slice(b"MIC2");
        out[4] = pro_hardware_core::manual_tx::mic_step_from_setting(self.settings.boot_text_line2[10]);
        out[5] = u8::from(self.sides[self.master].cfg.wide_band);
        out[6] = self.settings.boot_text_line2[10];
        out[7] = u8::from(self.settings.tx_forbid);
        out
    }

    pub fn tail_info(&self) -> [u8;32] {
        let mut out=crate::hal::manual_tx::diagnostics();
        out[5]=u8::from(self.settings.tail_elimination);
        out
    }

    pub fn poll_tot(&mut self, syst: &mut SYST, ticks: u16) {
        if self.manual_tx_started { return; }
        tx::poll_tot(self, syst, ticks);
    }

    // getters
    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn is_transmitting(&self) -> bool {
        self.transmitting
    }
    pub fn tx_prohibited(&self) -> bool {
        self.tx_prohibited
    }

    pub fn is_key_locked(&self) -> bool {
        self.key_lock
    }
    pub fn vox_enabled(&self) -> bool {
        self.settings.vox_switch
    }
    pub fn master_index(&self) -> usize {
        self.master
    }
    pub fn master_freq_hz(&self) -> u32 {
        self.sides[self.master].cfg.freq_hz
    }
    pub fn watching_freq_hz(&self) -> u32 {
        self.sides[self.watching].cfg.freq_hz
    }
    pub fn watching_channel_num(&self) -> u16 {
        self.sides[self.watching].channel_num
    }
    pub fn watching_is_channel_mode(&self) -> bool {
        self.sides[self.watching].vfo_chan == ChVfoMode::Channel
    }
    pub fn side_freq_hz(&self, index: usize) -> u32 {
        self.sides[index].cfg.freq_hz
    }
    pub fn side_tx_freq_hz(&self, index: usize) -> u32 {
        self.sides[index].cfg.tx_freq_hz
    }
    pub fn side_is_channel_mode(&self, index: usize) -> bool {
        self.sides[index].vfo_chan == ChVfoMode::Channel
    }
    pub fn side_channel_num(&self, index: usize) -> u16 {
        self.sides[index].channel_num
    }
    pub fn side_subaudio_rx(&self, index: usize) -> SubAudio {
        self.sides[index].cfg.subaudio_rx
    }
    pub fn side_subaudio_tx(&self, index: usize) -> SubAudio {
        self.sides[index].cfg.subaudio_tx
    }
    pub fn side_power(&self, index: usize) -> Power {
        self.sides[index].cfg.power
    }
    pub fn side_modulation(&self, index: usize) -> Modulation {
        self.sides[index].cfg.modulation
    }
    pub fn side_wide_band(&self, index: usize) -> bool {
        self.sides[index].cfg.wide_band
    }
    pub fn side_reversed(&self, index: usize) -> bool {
        self.sides[index].reversed
    }
    /// Repeater shift direction: 0 = off/simplex, 1 = `+`, 2 = `-`.
    pub fn side_freq_dir(&self, index: usize) -> u8 {
        self.sides[index].shift_dir_offset().0
    }
    pub fn side_offset_hz(&self, index: usize) -> u32 {
        self.sides[index].shift_dir_offset().1
    }
    /// Trimmed channel name, `""` in VFO mode or for an unnamed channel.
    pub fn side_name_str(&self, index: usize) -> &str {
        channel_name_str(&self.sides[index].name)
    }
    pub fn watching_index(&self) -> usize {
        self.watching
    }
    pub fn last_signal_side(&self) -> Option<usize> {
        self.last_signal_side
    }
    pub fn radio_mut(&mut self) -> &mut Radio<'a> {
        &mut self.radio
    }
    pub fn storage_mut(&mut self) -> &mut Storage<'a> {
        &mut self.storage
    }
    pub fn settings(&self) -> &flash_map::Settings {
        &self.settings
    }
    pub fn fm_radio_mut(&mut self) -> &mut FmRadio<'a> {
        &mut self.fm_radio
    }
    pub fn poll_squelch(&mut self, syst: &mut SYST, db: u8) {
        self.radio.poll_squelch(syst, db);
    }

    pub fn poll_scan(&mut self, syst: &mut SYST) {
        scan::poll(self, syst);
    }
    pub fn scan_direction_up(&self) -> bool {
        scan::direction_up(self)
    }
    pub fn rssi_open(&self) -> bool {
        self.radio.rssi_open()
    }
    pub fn audio_open(&self) -> bool {
        self.radio.audio_is_open()
    }
    pub fn is_monitor(&self) -> bool {
        self.radio.is_monitor()
    }
    pub fn dual_standby_enabled(&self) -> bool {
        self.dual_standby
    }
    pub fn power_save_active(&self) -> bool {
        self.power_save
    }
    pub fn tx_elapsed_seconds(&self) -> u32 {
        self.tot_ticks as u32 / TICKS_PER_SECOND as u32
    }
    pub fn channel_display_mode(&self) -> ChannelDisplayMode {
        self.channel_display_mode
    }
    pub fn set_channel_display_mode(&mut self, mode: ChannelDisplayMode) {
        self.channel_display_mode = mode;
    }

    pub fn freq_input_len(&self) -> usize {
        if matches!(self.sides[self.master].vfo_chan, ChVfoMode::Vfo) {
            self.input.len
        } else {
            0
        }
    }

    pub fn freq_input_digit(&self, idx: usize) -> u8 {
        self.input.digits[idx]
    }

    pub fn channel_input_len(&self) -> usize {
        if matches!(self.sides[self.master].vfo_chan, ChVfoMode::Channel) {
            self.input.len
        } else {
            0
        }
    }

    pub fn dtmf_dial_active(&self) -> bool {
        self.dtmf_dial.is_some()
    }

    pub fn dtmf_dial_len(&self) -> usize {
        self.dtmf_dial.as_ref().map_or(0, |d| d.len)
    }

    pub fn dtmf_dial_digit(&self, idx: usize) -> u8 {
        self.dtmf_dial.as_ref().map_or(0, |d| d.digits[idx])
    }

    pub fn dtmf_dial_capacity(&self) -> usize {
        DTMF_DIAL_MAX_DIGITS
    }
}

pub(crate) use modes::{band_count, band_label, label_str, menu_row, BAND_NAME};
