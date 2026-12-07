mod frame;

use cortex_m::peripheral::{SCB, SYST};

use crate::app::App;
use crate::device::display::Display;
use crate::drivers::norflash::SECTOR_SIZE;
use crate::flash_map::{self, addr};
use crate::hal;
use crate::ui;

const HANDSHAKE: &[u8] = b"PROGRAMBF-5RH";
const ACK: u8 = 0x06;
const IDLE_TIMEOUT_MS: u32 = 2000;
/// Channels are slots 0-999; the 16 band records after them (see
/// `app::modes`) are read and written the same way.
const MAX_CHANNEL_NUM: u16 = 1015;

const SAT_TABLE_BASE: u32 = addr::OVERLAY_DATA_ADDR;
/// 20 records * 256 bytes, spanning two 4KB sectors.
const SAT_TABLE_SIZE: u32 = 5120;

pub struct HandshakeDetector {
    matched: usize,
}

impl HandshakeDetector {
    pub const fn new() -> Self {
        HandshakeDetector { matched: 0 }
    }

    pub fn poll(&mut self) -> bool {
        while let Some(byte) = hal::uart::take_byte() {
            if byte == HANDSHAKE[self.matched] {
                self.matched += 1;
                if self.matched == HANDSHAKE.len() {
                    self.matched = 0;
                    return true;
                }
            } else {
                self.matched = usize::from(byte == HANDSHAKE[0]);
            }
        }
        false
    }
}

#[inline(never)]
pub fn run_session(app: &mut App<'_>, syst: &mut SYST, display: &mut Display<'_>) {
    app.disarm_manual_test(syst);
    app.radio_mut().rf_off(syst);
    app.storage_mut().reset_channel_write_session();

    ui::cps::draw_programming(display.as_draw_target());

    hal::uart::write_byte(ACK);

    let mut reader = frame::FrameReader::new();
    let mut last_activity = hal::uptime::now_ms();
    let mut app_slot: Option<u8> = None;

    loop {
        hal::gps::service();
        if hal::uptime::now_ms().wrapping_sub(last_activity) >= IDLE_TIMEOUT_MS {
            SCB::sys_reset();
        }

        let Some(byte) = hal::uart::take_byte() else {
            continue;
        };
        last_activity = hal::uptime::now_ms();

        let frame = match reader.feed(byte) {
            frame::FeedResult::Pending => continue,
            frame::FeedResult::CrcError { addr } => {
                send_error(addr, frame::ERR_BAD_CRC);
                continue;
            }
            frame::FeedResult::Frame(frame) => frame,
        };

        match frame.cmd {
            0x48 if frame.addr == 0 && frame.len == 0 => {
                send_response(0x48, 0, &hal::clock::diagnostics());
            }
            0x49 => handle_hardware_status(app, frame.addr),
            0x54 if frame.addr == 0 && frame.len == 0 => {
                send_response(0x54, 0, &app.manual_test_info());
            }
            0x54 if frame.addr == 1 && frame.len == 0 => {
                send_response(0x54, 1, &app.manual_gain_info());
            }
            0x54 if frame.addr == 2 && frame.len == 0 => {
                send_response(0x54,2,&app.tail_info());
            }
            0x55 if frame.addr == 0 && frame.len == 0 => {
                send_response(0x55, 0, &app.radio_mut().manual_debug());
            }
            0x56 if frame.addr == 0 && frame.len == 0 => {
                send_response(0x56, 0, &ui::draw_timings());
            }
            0x4d => send_error(frame.addr, 0x05), // PC arming removed; physical PTT only.
            0x58 => {
                if app.storage_mut().begin_migration(&frame.data[..frame.len]) {
                    send_response(0x58, frame.addr, &[]);
                } else {
                    send_error(frame.addr, 0x05);
                }
            }
            0x59 => {
                if app.storage_mut().commit_migration(&frame.data[..frame.len]) {
                    send_response(0x59, frame.addr, &[]);
                } else {
                    send_error(frame.addr, 0x05);
                }
            }
            0x4b => {
                match frame.addr {
                    0 => send_response(0x4b, 0, &[crate::board::raw_key_sample()]),
                    1 => {
                        let (stable, armed, presses, duration) = app.radio_mut().ptt_diagnostic();
                        let mut out = [0; 10];
                        out[0] = 1;
                        out[1] = u8::from(app.radio_mut().ptt_asserted());
                        out[2] = u8::from(stable);
                        out[3] = u8::from(armed);
                        out[4..6].copy_from_slice(&presses.to_le_bytes());
                        out[6..10].copy_from_slice(&duration.to_le_bytes());
                        send_response(0x4b, 1, &out);
                    }
                    2 => {
                        let (uart, queue) = hal::gps::error_detail();
                        let mut out = [0; 4];
                        out[..2].copy_from_slice(&uart.to_le_bytes());
                        out[2..].copy_from_slice(&queue.to_le_bytes());
                        send_response(0x4b, 2, &out);
                    }
                    3 => {
                        let mut out = [0; 10];
                        out[0] = 1;
                        for (i, count) in hal::gps::error_types().iter().enumerate() {
                            out[2+i*2..4+i*2].copy_from_slice(&count.to_le_bytes());
                        }
                        send_response(0x4b, 3, &out);
                    }
                    4 => send_response(0x4b,4,&hal::delay::diagnostics(syst)),
                    5 => send_response(0x4b,5,&hal::boot::diagnostics()),
                    6 => send_response(0x4b,6,&hal::boot::screen_diagnostics()),
                    7 => send_response(0x4b,7,&crate::app::aprs::diagnostics(app)),
                    _ => send_error(frame.addr, frame::ERR_BAD_ADDR),
                }
            }
            0x51 => handle_calibration_preview(app, frame.addr),
            0x50 => {
                if frame.addr <= 3 && app.storage_mut().select_read_mode(frame.addr as u8) {
                    send_response(0x50, frame.addr, &[frame.addr as u8]);
                } else {
                    send_error(frame.addr, frame::ERR_BAD_ADDR);
                }
            }

            0x64 => handle_flash_bulk(app, frame.addr),
            cmd if matches!(
                cmd,
                frame::CMD_WRITE
                    | frame::CMD_WRITE_LOGO
                    | frame::CMD_APP_ERASE
                    | frame::CMD_APP_WRITE
                    | frame::CMD_SAT_WRITE
            ) && !app.storage_mut().writes_enabled() =>
            {
                send_error(frame.addr, 0x04); // READ ONLY: never acknowledge a no-op write.
            }
            frame::CMD_READ => handle_read(app, frame.addr),
            frame::CMD_WRITE => handle_write(app, frame.addr, &frame.data[..frame.len]),
            frame::CMD_READ_LOGO => handle_read_logo(app, frame.addr),
            frame::CMD_WRITE_LOGO => handle_write_logo(app, frame.addr, &frame.data[..frame.len]),
            frame::CMD_APP_ERASE => {
                app_slot = handle_app_erase(app, frame.addr);
            }
            frame::CMD_APP_WRITE => {
                handle_app_write(app, app_slot, frame.addr, &frame.data[..frame.len])
            }
            frame::CMD_SAT_WRITE => handle_sat_write(app, frame.addr, &frame.data[..frame.len]),
            frame::CMD_READ_FLASH_RAW => handle_read_flash_raw(app, frame.addr),
            frame::CMD_END => {
                send_response(frame::CMD_END, frame.addr, &[]);
                hal::uart::flush(); // let the ACK bytes drain out before reset
                SCB::sys_reset();
            }
            _ => send_error(frame.addr, frame::ERR_BAD_LEN),
        }
        last_activity = hal::uptime::now_ms();
    }
}

fn handle_read(app: &mut App<'_>, wire_addr: u16) {
    let logical = wire_addr as u32;
    let mut buf = [0u8; frame::MAX_DATA];

    let len = if logical < addr::VFO_INFO_ADDR {
        read_channel(app, logical, &mut buf)
    } else if logical == addr::VFO_INFO_ADDR {
        let raw = app.storage_mut().load_vfo_raw().unwrap_or([0xFF; 64]);
        buf[..64].copy_from_slice(&raw);
        Some(64)
    } else if logical == addr::RADIO_IMFOS_ADDR {
        let settings = app
            .storage_mut()
            .load_settings()
            .unwrap_or(flash_map::Settings::DEFAULT);
        buf[..flash_map::SETTINGS_BYTES].copy_from_slice(&settings.to_bytes());
        Some(flash_map::SETTINGS_BYTES)
    } else if is_contact_addr(logical) {
        let idx = contact_index(logical);
        let contact = app.storage_mut().read_contact(idx);
        buf[..addr::CONTACT_SIZE as usize].copy_from_slice(&contact.to_bytes());
        Some(addr::CONTACT_SIZE as usize)
    } else if logical == addr::FM_ADDR {
        let channels = app
            .storage_mut()
            .load_fm_channels()
            .unwrap_or([flash_map::FM_CHANNEL_EMPTY; flash_map::FM_CHANNEL_COUNT]);
        let n = flash_map::FM_CHANNEL_COUNT * 2;
        for (chunk, v) in buf[..n].chunks_exact_mut(2).zip(channels.iter()) {
            chunk.copy_from_slice(&v.to_le_bytes());
        }
        Some(n)
    } else {
        None
    };

    match len {
        Some(len) => send_response(frame::CMD_READ, wire_addr, &buf[..len]),
        None => send_error(wire_addr, frame::ERR_BAD_ADDR),
    }
}

fn read_channel(app: &mut App<'_>, logical: u32, buf: &mut [u8; frame::MAX_DATA]) -> Option<usize> {
    if !logical.is_multiple_of(addr::CHAN_SIZE) {
        return None;
    }
    let num = (logical / addr::CHAN_SIZE) as u16;
    if num > MAX_CHANNEL_NUM {
        return None;
    }
    let len = addr::CHAN_SIZE as usize;
    buf[..len].copy_from_slice(&app.storage_mut().read_channel(num).to_bytes());
    Some(len)
}

fn handle_write(app: &mut App<'_>, wire_addr: u16, data: &[u8]) {
    let logical = wire_addr as u32;

    let ok = if logical < addr::VFO_INFO_ADDR {
        write_channel(app, logical, data)
    } else if logical == addr::VFO_INFO_ADDR && data.len() == 64 {
        let raw: [u8; 64] = data.try_into().unwrap();
        app.storage_mut().save_vfo_raw(&raw);
        true
    } else if logical == addr::RADIO_IMFOS_ADDR && data.len() == flash_map::SETTINGS_BYTES {
        let raw: [u8; flash_map::SETTINGS_BYTES] = data.try_into().unwrap();
        app.storage_mut()
            .save_settings(&flash_map::Settings::from_bytes(&raw));
        true
    } else if is_contact_addr(logical) && data.len() == addr::CONTACT_SIZE as usize {
        let idx = contact_index(logical);
        let raw: [u8; addr::CONTACT_SIZE as usize] = data.try_into().unwrap();
        app.storage_mut()
            .write_contact(idx, &flash_map::Contact::from_bytes(&raw));
        true
    } else if logical == addr::FM_ADDR && data.len() == flash_map::FM_CHANNEL_COUNT * 2 {
        let mut channels = [flash_map::FM_CHANNEL_EMPTY; flash_map::FM_CHANNEL_COUNT];
        for (v, pair) in channels.iter_mut().zip(data.chunks_exact(2)) {
            *v = u16::from_le_bytes([pair[0], pair[1]]);
        }
        app.storage_mut().save_fm_channels(&channels);
        true
    } else {
        false
    };

    if ok {
        send_write_result(app, frame::CMD_WRITE, wire_addr);
    } else {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
    }
}

fn write_channel(app: &mut App<'_>, logical: u32, data: &[u8]) -> bool {
    if !logical.is_multiple_of(addr::CHAN_SIZE) || data.len() != addr::CHAN_SIZE as usize {
        return false;
    }
    let num = (logical / addr::CHAN_SIZE) as u16;
    if num > MAX_CHANNEL_NUM {
        return false;
    }
    let raw: [u8; addr::CHAN_SIZE as usize] = data.try_into().unwrap();
    app.storage_mut()
        .write_channel(num, &flash_map::Channel::from_bytes(&raw));
    true
}

fn is_contact_addr(logical: u32) -> bool {
    let base = addr::DTMF_CODE_ADDR;
    let end = base + addr::CONTACT_COUNT as u32 * addr::CONTACT_SIZE;
    logical >= base && logical < end && (logical - base).is_multiple_of(addr::CONTACT_SIZE)
}

fn contact_index(logical: u32) -> u8 {
    ((logical - addr::DTMF_CODE_ADDR) / addr::CONTACT_SIZE) as u8
}

fn handle_read_logo(app: &mut App<'_>, wire_addr: u16) {
    let offset = wire_addr as u32;
    if !offset.is_multiple_of(frame::BOOT_LOGO_CHUNK)
        || offset + frame::BOOT_LOGO_CHUNK > flash_map::BOOT_LOGO_SIZE as u32
    {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    let mut buf = [0u8; frame::BOOT_LOGO_CHUNK as usize];
    app.storage_mut()
        .read_raw(addr::BOOT_LOGO_ADDR + offset, &mut buf);
    send_response(frame::CMD_READ_LOGO, wire_addr, &buf);
}

fn handle_write_logo(app: &mut App<'_>, wire_addr: u16, data: &[u8]) {
    let offset = wire_addr as u32;
    let ok = offset.is_multiple_of(frame::BOOT_LOGO_CHUNK)
        && data.len() == frame::BOOT_LOGO_CHUNK as usize
        && offset + frame::BOOT_LOGO_CHUNK <= flash_map::BOOT_LOGO_SIZE as u32;
    if !ok {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    if offset == 0 {
        let storage = app.storage_mut();
        let mut sector = addr::BOOT_LOGO_ADDR;
        let end = addr::BOOT_LOGO_ADDR + flash_map::BOOT_LOGO_SIZE as u32;
        while sector < end {
            storage.norflash.erase_sector(sector);
            sector += SECTOR_SIZE;
        }
    }
    app.storage_mut()
        .write_raw(addr::BOOT_LOGO_ADDR + offset, data);
    send_write_result(app, frame::CMD_WRITE_LOGO, wire_addr);
}

fn handle_app_erase(app: &mut App<'_>, wire_addr: u16) -> Option<u8> {
    if wire_addr >= addr::OVERLAY_SLOT_COUNT as u16 {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return None;
    }
    let slot = wire_addr as u8;
    if slot >= addr::OVERLAY_SLOT_COUNT {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return None;
    }
    let storage = app.storage_mut();
    let base = addr::overlay_slot_addr(slot);
    let mut sector = base;
    let end = base + addr::OVERLAY_SLOT_SIZE;
    while sector < end {
        storage.norflash.erase_sector(sector);
        sector += SECTOR_SIZE;
    }
    if !storage.write_ok() {
        send_error(wire_addr, 0x05);
        return None;
    }
    send_response(frame::CMD_APP_ERASE, wire_addr, &[]);
    Some(slot)
}

fn handle_app_write(app: &mut App<'_>, slot: Option<u8>, wire_addr: u16, data: &[u8]) {
    let Some(slot) = slot else {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    };
    let offset = wire_addr as u32;
    let ok = offset.is_multiple_of(frame::APP_CHUNK)
        && data.len() == frame::APP_CHUNK as usize
        && offset + frame::APP_CHUNK <= addr::OVERLAY_SLOT_SIZE;
    if !ok {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    app.storage_mut()
        .write_raw(addr::overlay_slot_addr(slot) + offset, data);
    send_write_result(app, frame::CMD_APP_WRITE, wire_addr);
}

fn handle_sat_write(app: &mut App<'_>, wire_addr: u16, data: &[u8]) {
    let offset = wire_addr as u32;
    let ok = offset.is_multiple_of(frame::SAT_CHUNK)
        && data.len() == frame::SAT_CHUNK as usize
        && offset + frame::SAT_CHUNK <= SAT_TABLE_SIZE;
    if !ok {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    if offset == 0 {
        let storage = app.storage_mut();
        let mut sector = SAT_TABLE_BASE;
        let end = SAT_TABLE_BASE + SAT_TABLE_SIZE;
        while sector < end {
            storage.norflash.erase_sector(sector);
            sector += SECTOR_SIZE;
        }
    }
    app.storage_mut().write_raw(SAT_TABLE_BASE + offset, data);
    send_write_result(app, frame::CMD_SAT_WRITE, wire_addr);
}

const FLASH_CHIP_SIZE: u32 = 0x20_0000;
const FLASH_RAW_CHUNK: u32 = 64;

fn handle_read_flash_raw(app: &mut App<'_>, wire_addr: u16) {
    let addr = wire_addr as u32 * FLASH_RAW_CHUNK;
    if addr + FLASH_RAW_CHUNK > FLASH_CHIP_SIZE {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    let mut buf = [0u8; FLASH_RAW_CHUNK as usize];
    app.storage_mut().read_raw(addr, &mut buf);
    send_response(frame::CMD_READ_FLASH_RAW, wire_addr, &buf);
}

fn send_response(cmd: u8, addr: u16, data: &[u8]) {
    let mut out = [0u8; 8 + frame::MAX_DATA];
    let n = frame::encode(&mut out, cmd, addr, data);
    hal::uart::write_bytes(&out[..n]);
    hal::uart::flush();
}

fn send_error(addr: u16, code: u8) {
    send_response(frame::CMD_ERROR, addr, &[code]);
}

fn handle_hardware_status(app: &mut App<'_>, addr: u16) {
    let (id, healthy) = app.storage_mut().hardware_status();
    let mut out = [0u8; 32];
    out[..4].copy_from_slice(b"PRO2");
    out[4..7].copy_from_slice(&id);
    out[7] = u8::from(healthy);
    out[8..12].copy_from_slice(&hal::mmio::read(0xe000ed00).to_le_bytes());
    let (bytes, errors) = hal::gps::counters();
    out[12..16].copy_from_slice(&bytes.to_le_bytes());
    out[16..20].copy_from_slice(&errors.to_le_bytes());
    out[20..22].copy_from_slice(&app.chip_id().to_le_bytes());
    out[22] = u8::from(hal::gps::enabled());
    out[23] = u8::from(hal::gps::navigation().position.is_some());
    // bit0: TX inhibited, bit1: NOR read-only, bit2: ADC not validated.
    out[24] = u8::from(crate::HARDWARE_TEST || app.settings().tx_forbid)
        | 4
        | if app.storage_mut().writes_enabled() {
            0
        } else {
            2
        };
    out[25] = app.storage_mut().read_mode();
    out[26] = 3; // Protected storage / side-key commissioning protocol.
    app.poll_battery();
    out[27] = 1; // Optional battery telemetry extension, original32-byte status.
    let battery = app.battery_raw12_avg();
    out[28..30].copy_from_slice(&battery.to_le_bytes());
    out[30] = if battery <= 4095 { app.battery_bars() } else { 0xff };
    out[31] = u8::from(battery <= 4095);
    send_response(0x49, addr, &out);
}

fn handle_calibration_preview(app: &mut App<'_>, selection: u16) {
    let frequency = match selection {
        0 => app.radio_mut().tx_freq_hz(),
        1 => 150_000_000,
        2 => 462_725_000,
        _ => { send_error(selection, frame::ERR_BAD_ADDR); return; }
    };
    let mut out = [0xff; 32];
    out[..4].copy_from_slice(b"CAL1");
    out[4..8].copy_from_slice(&frequency.to_le_bytes());
    out[11] = 0;
    out[19] = 1; // This command is a read-only preview and never arms TX.
    out[31] = 1;
    if let Some(profile) = app.storage_mut().pa_preview(frequency) {
        out[8..11].copy_from_slice(&profile.targets);
        out[11] = 1;
        for (i, word) in profile.words.iter().enumerate() {
            out[12 + i * 2..14 + i * 2].copy_from_slice(&word.to_le_bytes());
        }
        out[18] = profile.gain;
        out[20..24].copy_from_slice(&profile.window.lower_address.to_le_bytes());
        out[24..28].copy_from_slice(&profile.window.upper_address.to_le_bytes());
        out[28] = profile.window.offset_mhz;
        out[29] = profile.window.width_mhz;
    }
    send_response(0x51, selection, &out);
}

/// Optional faster raw-read extension. Original PLUS D/64-byte reads retain
/// their exact units. This command's address is in 512-byte blocks.
fn handle_flash_bulk(app: &mut App<'_>, wire_addr: u16) {
    let offset = wire_addr as u32 * 512;
    if offset + 512 > pro_hardware_core::storage::CAPACITY {
        send_error(wire_addr, frame::ERR_BAD_ADDR);
        return;
    }
    let mut data = [0xff; 512];
    app.storage_mut().read_physical(offset, &mut data);
    send_response(0x64, wire_addr, &data);
}

fn send_write_result(app: &mut App<'_>, command: u8, address: u16) {
    if app.storage_mut().write_ok() {
        send_response(command, address, &[]);
    } else {
        send_error(address, 0x05);
    }
}
