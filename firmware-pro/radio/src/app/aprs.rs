//! Native APRS configuration and a single, serialized beacon owner.
use super::{digit_value, App, Mode};
use crate::device::{keypad::{KeyEvent, KeyEventKind, KeyId}, radio::{Modulation, Power, SubAudio}};
use crate::hal::{delay, gps, uptime};
use cortex_m::peripheral::SYST;
use pro_hardware_core::aprs::{self as protocol, Config, Frame, Schedule};
use core::fmt::Write;

pub const ROWS: usize = 12;
pub const LABELS: [&str; ROWS] = ["Beacons", "Interval", "Report ch", "Device ID", "Callsign", "Path", "Power", "Symbol", "TX delay", "Send now", "GPS", "Status"];
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edit { None, Id, Callsign, Frequency }
pub struct State {
    pub config: Config, pub index: usize, pub edit: Edit,
    pub buffer: [u8; 9], pub cursor: usize, pub digits: u8,
    pub pending: bool, pub status: &'static str, pub revision: u32,
    pub count: u32, pub last_sent: Option<u32>, pub last_frequency: u32,
    pub schedule: Schedule, pub has_fix: bool, pub last_bits: u16, pub max_late_cycles: u32,
}
impl State {
    pub fn new(config: Config) -> Self {
        Self { config, index: 0, edit: Edit::None, buffer: [b' '; 9], cursor: 0, digits: 0,
            pending: false, status: "Ready", revision: 0, count: 0, last_sent: None,
            last_frequency: 0, schedule: Schedule::new(uptime::now_ms(), config.period()),
            has_fix: false, last_bits: 0, max_late_cycles: 0 }
    }
    fn status(&mut self, value: &'static str) {
        if self.status != value { self.status = value; self.revision = self.revision.wrapping_add(1); }
    }
    pub fn value(&self, index: usize, w: &mut dyn Write) {
        let c = &self.config;
        match index {
            0 => { let _ = w.write_str(if c.enabled { "ON" } else { "OFF" }); },
            1 => { let _ = w.write_str(protocol::INTERVAL_LABELS[c.interval as usize]); },
            2 => { if c.frequency == 0 { let _ = w.write_str("Current"); }
                else { let _ = write!(w, "{}.{:04}", c.frequency / 1_000_000, c.frequency % 1_000_000 / 100); } },
            3 => { let _ = w.write_str(crate::ui::ascii_str(c.id_bytes())); },
            4 => { let _ = w.write_str(if c.callsign_bytes().is_empty() { "Use ID" } else { crate::ui::ascii_str(c.callsign_bytes()) }); },
            5 => { let _ = w.write_str(protocol::PATH_LABELS[c.path as usize]); },
            6 => { let _ = w.write_str(["Low", "Medium", "High"][c.power as usize]); },
            7 => { let _ = w.write_str(protocol::SYMBOL_LABELS[c.symbol as usize]); },
            8 => { let _ = write!(w, "{}ms", protocol::TX_DELAYS[c.tx_delay as usize]); },
            9 => { let _ = write!(w, "Sent {}", self.count); },
            10 => { let _ = w.write_str(if self.has_fix { "FIX" } else { "Waiting" }); },
            11 => { let _ = w.write_str(self.status); },
            _ => {},
        }
    }
}
fn persist(app: &mut App) {
    if !app.storage.save_aprs(app.aprs.config) {
        // A failed save must never leave an unrecorded automatic transmitter on.
        app.aprs.config.enabled = false;
        app.aprs.status("Save failed");
    } else { app.aprs.status("Saved"); }
    app.aprs.schedule = Schedule::new(uptime::now_ms(), app.aprs.config.period());
    app.aprs.revision = app.aprs.revision.wrapping_add(1);
}
pub fn dispatch(app: &mut App, _syst: &mut SYST, ev: KeyEvent) {
    if app.aprs.edit != Edit::None { edit(app, ev); return; }
    if !matches!(ev.kind, KeyEventKind::Single | KeyEventKind::Repeat) { return; }
    match ev.key {
        KeyId::Up => app.aprs.index = (app.aprs.index + ROWS - 1) % ROWS,
        KeyId::Down => app.aprs.index = (app.aprs.index + 1) % ROWS,
        KeyId::Exit if ev.kind == KeyEventKind::Single => { app.aprs.pending = false; app.mode = Mode::AppMenu; },
        KeyId::Menu if ev.kind == KeyEventKind::Single => {
            let c = &mut app.aprs.config;
            match app.aprs.index {
                0 => {
                    if c.source().is_none() { app.aprs.status("Set callsign"); return; }
                    c.enabled = !c.enabled;
                    if !c.enabled { app.aprs.pending = false; }
                },
                1 => c.interval = (c.interval + 1) % protocol::INTERVALS.len() as u8,
                2 => {
                    app.aprs.edit = Edit::Frequency; app.aprs.digits = 0; app.aprs.buffer = [b' '; 9];
                    if c.frequency != 0 {
                        let mut v = c.frequency / 100;
                        for i in (0..7).rev() { app.aprs.buffer[i] = b'0' + (v % 10) as u8; v /= 10; }
                        app.aprs.digits = 7;
                    }
                    return;
                },
                3 => { app.aprs.edit = Edit::Id; app.aprs.buffer = c.id; app.aprs.cursor = 0; return; },
                4 => { app.aprs.edit = Edit::Callsign; app.aprs.buffer = c.callsign; app.aprs.cursor = 0; return; },
                5 => c.path = (c.path + 1) % 4,
                6 => c.power = (c.power + 1) % 3,
                7 => c.symbol = (c.symbol + 1) % 3,
                8 => c.tx_delay = (c.tx_delay + 1) % 4,
                9 => { app.aprs.pending = true; app.aprs.schedule.next = uptime::now_ms(); app.aprs.status("Queued"); return; },
                _ => return,
            }
            persist(app);
        },
        _ => {},
    }
}
fn edit(app: &mut App, ev: KeyEvent) {
    if ev.kind == KeyEventKind::Long && ev.key == KeyId::Exit {
        app.aprs.buffer = [b' '; 9]; app.aprs.cursor = 0; app.aprs.digits = 0; return;
    }
    if !matches!(ev.kind, KeyEventKind::Single | KeyEventKind::Repeat) { return; }
    if ev.key == KeyId::Exit && ev.kind == KeyEventKind::Single { app.aprs.edit = Edit::None; return; }
    if ev.key == KeyId::Menu && ev.kind == KeyEventKind::Single {
        if matches!(app.aprs.edit, Edit::Id | Edit::Callsign) {
            let mut candidate = app.aprs.config;
            if app.aprs.edit == Edit::Callsign {
                candidate.callsign = app.aprs.buffer;
                if !candidate.callsign_bytes().is_empty() && protocol::Address::parse(candidate.callsign_bytes()).is_none() {
                    app.aprs.status("Invalid callsign"); return;
                }
            } else { candidate.id = app.aprs.buffer; }
            if candidate.source().is_none() { candidate.enabled = false; }
            app.aprs.config = candidate;
        } else {
            let digits = app.aprs.digits as usize;
            let number = app.aprs.buffer[..digits].iter().fold(0u32, |n, b| n * 10 + (b - b'0') as u32);
            if digits != 0 && (digits != 7 || !protocol::valid_frequency(number * 100)) {
                app.aprs.status("Bad frequency"); return;
            }
            app.aprs.config.frequency = number * 100; // empty selects Current.
        }
        app.aprs.edit = Edit::None; persist(app); return;
    }
    if app.aprs.edit == Edit::Frequency {
        if let Some(d) = digit_value(ev.key) {
            if ev.kind == KeyEventKind::Single && app.aprs.digits < 7 {
                app.aprs.buffer[app.aprs.digits as usize] = b'0' + d; app.aprs.digits += 1;
            }
        } else if ev.key == KeyId::Asterisk { app.aprs.digits = app.aprs.digits.saturating_sub(1); }
    } else {
        let pos = app.aprs.cursor;
        match ev.key {
            KeyId::Up | KeyId::Down => {
                const CHARS: &[u8] = b" ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";
                let at = CHARS.iter().position(|&b| b == app.aprs.buffer[pos]).unwrap_or(0);
                app.aprs.buffer[pos] = CHARS[(at + if ev.key == KeyId::Up { 1 } else { CHARS.len() - 1 }) % CHARS.len()];
            },
            KeyId::Pound => app.aprs.cursor = (pos + 1).min(8),
            KeyId::Asterisk => app.aprs.cursor = pos.saturating_sub(1),
            _ => if let Some(d) = digit_value(ev.key) {
                if ev.kind == KeyEventKind::Single { app.aprs.buffer[pos] = b'0' + d; app.aprs.cursor = (pos + 1).min(8); }
            },
        }
    }
}

/// Ordinary menus may beacon; RF apps, scanning, editors, PTT and reception defer.
#[inline(never)]
pub fn poll(app: &mut App, syst: &mut SYST) {
    let nav = gps::navigation();
    let fix = nav.position.is_some();
    if app.aprs.has_fix != fix { app.aprs.has_fix = fix; app.aprs.revision = app.aprs.revision.wrapping_add(1); }
    let now = uptime::now_ms();
    if !(app.aprs.config.enabled || app.aprs.pending) || !app.aprs.schedule.due(now) { return; }
    let menu_ready = matches!(app.mode, Mode::Standby | Mode::Gps | Mode::AppMenu | Mode::ToolsMenu | Mode::Aprs)
        || matches!(app.mode, Mode::External(slot) if pro_hardware_core::menu_radio::ordinary_overlay(slot));
    if app.transmitting || app.manual_tx_started || app.radio.ptt_asserted()
        || !menu_ready
        || app.aprs.edit != Edit::None { return; }
    if !fix { app.aprs.status("No GPS fix"); app.aprs.schedule.defer(now); return; }
    let c = app.aprs.config;
    let frequency = if c.frequency == 0 { app.sides[app.master].cfg.freq_hz } else { c.frequency };
    if app.settings.tx_forbid || (c.frequency == 0 && app.sides[app.master].rx_only)
        || !app.radio.tx_frequency_allowed(frequency) || !protocol::valid_frequency(frequency) {
        app.aprs.pending = false; app.aprs.status("TX blocked"); app.aprs.schedule.defer(now); return;
    }
    let mut frame = Frame::default();
    if protocol::position_frame(&c, nav, &mut frame).is_none() {
        app.aprs.pending = false; app.aprs.status("Invalid ID/fix"); app.aprs.schedule.defer(now); return;
    }
    if app.radio.rssi_open() || app.radio.audio_is_open() { app.aprs.status("Channel busy"); app.aprs.schedule.defer(now); return; }
    if !crate::hal::afsk::prepare() { app.aprs.pending = false; app.aprs.status("Timer error"); app.aprs.schedule.defer(now); return; }
    app.note_power_save_activity(syst);
    let watching = app.watching; let monitor = app.radio.is_monitor();
    app.radio.set_monitor(false);
    app.radio.set_frequency(frequency); app.radio.set_tx_frequency(frequency);
    app.radio.set_wide_bandwidth(true); app.radio.set_modulation(Modulation::Fm);
    app.radio.set_subaudio_tx(SubAudio::None); app.radio.set_subaudio_rx(SubAudio::None);
    app.radio.set_scramble_value(0); app.radio.set_sql_level(syst, app.settings.sql_level.max(1));
    let power = [Power::Low, Power::Mid, Power::High][c.power as usize];
    app.radio.set_power(power); app.radio.enter_rx(syst);
    delay::ms(syst, 150);
    // Check carrier without tone squelch, including a different report frequency.
    let busy = app.radio.chip_squelch_open(syst);
    let mut result = "Channel busy";
    if !busy && !app.radio.ptt_asserted() {
        if app.radio.apply_pa_calibration(&mut app.storage, frequency, power) && app.radio.enter_packet_tx(syst) {
            let report = crate::hal::afsk::transmit(frame.data(), c.preamble_flags());
            app.aprs.last_bits = report.bits; app.aprs.max_late_cycles = report.max_late;
            // Every outcome cuts PA first; no voice, roger, CTCSS or tail is appended.
            app.radio.end_packet_tx(syst);
            if report.ok {
                app.aprs.count = app.aprs.count.wrapping_add(1); app.aprs.last_sent = Some(uptime::now_ms());
                app.aprs.last_frequency = frequency; app.aprs.pending = false; result = "Sent";
                app.aprs.schedule.sent(uptime::now_ms(), c.period());
            } else { app.aprs.pending = false; result = "Modem error"; }
        } else { app.aprs.pending = false; result = "TX failed"; }
    }
    app.watching = watching; app.push_watching_config();
    app.radio.set_wide_bandwidth(app.sides[watching].cfg.wide_band);
    app.radio.set_sql_level(syst, app.settings.sql_level);
    app.radio.set_monitor(monitor); app.radio.enter_rx(syst);
    if result != "Sent" { app.aprs.schedule.defer(uptime::now_ms()); }
    app.aprs.status(result); app.aprs.revision = app.aprs.revision.wrapping_add(1);
}

pub fn diagnostics(app: &App) -> [u8; 64] {
    let mut out = [0; 64]; out[..4].copy_from_slice(b"APR1");
    out[4..36].copy_from_slice(&app.aprs.config.to_bytes());
    for (i, n) in [app.aprs.count, app.aprs.last_sent.unwrap_or(u32::MAX), app.aprs.last_frequency,
        app.aprs.last_bits as u32, app.aprs.max_late_cycles, crate::hal::clock::core_hz()].iter().enumerate() {
        out[36 + i*4..40 + i*4].copy_from_slice(&n.to_le_bytes());
    }
    out[60] = u8::from(app.aprs.pending); out[61] = u8::from(app.aprs.has_fix); out
}
