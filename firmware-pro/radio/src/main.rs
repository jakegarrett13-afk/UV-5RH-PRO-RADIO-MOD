#![no_std]
#![no_main]

mod app;
mod board;
mod cps;
mod device;
mod drivers;
mod flash_map;
mod hal;
mod ui;

use crate::hal::pac;
use core::fmt::Write;
use cortex_m_rt::entry;
use panic_halt as _;

use device::radio::{AniConfig, ChannelConfig, Modulation, Power, Radio, SubAudio};
use drivers::fd6818b::Fd6818;
use drivers::norflash::NorFlash;
use hal::clock;

#[cfg_attr(not(debug_assertions), allow(dead_code))]
const BAUD: u32 = 115_200;

pub const HARDWARE_TEST: bool = false;

const TEST_FREQ_HZ: u32 = 439_500_000;
const WIDE_BAND: bool = true;

fn delay_ms(ms: u32) {
    hal::delay::wait_ms(ms);
}

/// Serial diagnostics only ever run in a debug (`cargo build`, no
/// `--release`) image -- this board's 60K flash budget (`memory.x`) has no
/// room to spare for `core::fmt` formatting machinery in the shipped
/// release binary. Every call site uses this instead of `writeln!` directly
/// so the argument expressions (and any `{..}` formatting they pull in)
/// vanish entirely under `--release` rather than merely going silent.
macro_rules! dbg_println {
    ($serial:expr, $($arg:tt)*) => {{
        #[cfg(debug_assertions)]
        {
            writeln!($serial, $($arg)*).ok();
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = &$serial;
        }
    }};
}

struct Serial {
    _usart1: pac::Usart1,
}

impl Serial {
    fn write_byte(&mut self, b: u8) {
        hal::uart::write_byte(b);
    }
}

impl Write for Serial {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for &b in s.as_bytes() {
            if b == b'\n' {
                self.write_byte(b'\r');
            }
            self.write_byte(b);
        }
        Ok(())
    }
}

impl Serial {
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    fn flush(&mut self) {
        hal::uart::flush();
    }
}

fn check_power_off(
    gpiob: &pac::Gpiob,
    gpiof: &pac::Gpiof,
    serial: &mut Serial,
    app: &mut app::App<'_>,
    syst: &mut cortex_m::peripheral::SYST,
) {
    if !board::read_power_key(gpiob) {
        return;
    }
    delay_ms(50);
    if !board::read_power_key(gpiob) {
        return;
    }
    dbg_println!(serial, "power key: shutdown detected, dropping PF6 latch");
    #[cfg(debug_assertions)]
    serial.flush();
    app.radio_mut().rf_off(syst);
    app.save_channel_state();
    board::set_power_latch(gpiof, false);
    loop {
        cortex_m::asm::wfi();
    }
}

#[inline(never)]
/// Draws logo bands `from..to`, each `LOGO_CHUNK_ROWS` tall.
fn draw_boot_logo(
    display: &mut device::display::Display<'_>,
    app: &mut app::App<'_>,
    from: u16,
    to: u16,
) {
    let width = flash_map::BOOT_LOGO_WIDTH as u32;
    for band in from..to {
        let y0 = band * ui::boot::LOGO_CHUNK_ROWS;
        let mut chunk = [0u8; ui::boot::LOGO_CHUNK_BYTES];
        app.storage_mut().read_raw(
            flash_map::addr::BOOT_LOGO_ADDR + y0 as u32 * width * 2,
            &mut chunk,
        );
        ui::boot::draw_logo_chunk(display.as_draw_target(), y0, &chunk);
    }
}

#[inline(never)]
fn show_boot(
    display: &mut device::display::Display<'_>, app: &mut app::App<'_>,
    backlight: &device::display::Backlight<'_>, syst: &mut cortex_m::peripheral::SYST,
) {
    use pro_hardware_core::boot_fade::{level,TOTAL_MS};
    if app.settings().boot_display_mode == 0 { display.set_visible(true); backlight.on(); return; }
    // The panel is already black with its backlight off. Load one complete
    // frame before revealing it, so no snow, scan bands or partial logo shows.
    draw_boot_logo(display,app,0,flash_map::BOOT_LOGO_HEIGHT / ui::boot::LOGO_CHUNK_ROWS);
    display.set_visible(true);
    let ready = hal::uptime::now_ms();
    hal::boot::image_ready(ready);
    if app.settings().boot_sound_enabled {
        let tune = app.settings().boot_tune;
        app.radio_mut().play_boot_tune(syst,&tune,|_| {
            let now = hal::uptime::now_ms();
            backlight.set_level(level(now,ready));
            now >= TOTAL_MS.saturating_sub(100)
        });
    }
    while hal::uptime::now_ms() < TOTAL_MS {
        backlight.set_level(level(hal::uptime::now_ms(),ready));
        hal::delay::wait_ms(10);
    }
    backlight.on();
}

#[entry]
fn main() -> ! {
    let dp = unsafe { pac::Peripherals::steal() };
    let mut cp = cortex_m::Peripherals::take().unwrap();

    cp.SYST.disable_interrupt();
    cp.SYST.disable_counter();
    let nvic = unsafe { &*cortex_m::peripheral::NVIC::PTR };
    for reg in nvic.icer.iter() {
        unsafe { reg.write(0xFFFF_FFFF) };
    }
    for reg in nvic.icpr.iter() {
        unsafe { reg.write(0xFFFF_FFFF) };
    }

    unsafe { cp.SCB.vtor.write(0x0800_1000) };

    clock::configure_system_clock(&dp.crm, &dp.flash);
    hal::uptime::init();
    board::initialize();
    hal::uart::init();
    hal::gps::init();
    unsafe { cortex_m::interrupt::enable() };
    let _sclk = clock::core_hz();
    let _div = (clock::pclk2_hz() + BAUD / 2) / BAUD;

    let mut serial = Serial { _usart1: dp.usart1 };
    dbg_println!(
        serial,
        "sclk={_sclk}Hz baud={BAUD} div={_div}"
    );

    let mut display = device::display::Display::new(&dp.gpiob, &dp.spi2);
    display.init(&mut cp.SYST);
    ui::boot::clear(display.as_draw_target());
    let backlight = device::display::Backlight::new(&dp.gpioa);
    dbg_println!(serial, "lcd: init done");

    let mut rfic = Fd6818::new(&dp.gpioa, &dp.gpioc);
    let chip_id = rfic.chip_id(&mut cp.SYST);
    dbg_println!(serial, "fd6818 chip id = {chip_id:#06x} (expect 0x4829)");

    rfic.init(&mut cp.SYST);
    dbg_println!(serial, "fd6818 init done");

    let norflash = NorFlash::new(&dp.gpioa, &dp.spi1);
    let storage = device::storage::Storage::new(norflash);
    // Stock calibration is not PLUS-compatible. Custom writes use the
    // explicitly commissioned namespace; PLUS PA tables are never applied.
    rfic.apply_af_calibration(&mut cp.SYST, 0, 0, 0, 0);

    let cfg = ChannelConfig {
        freq_hz: TEST_FREQ_HZ,
        tx_freq_hz: TEST_FREQ_HZ,
        wide_band: WIDE_BAND,
        power: Power::Low,
        subaudio_tx: SubAudio::None,
        subaudio_rx: SubAudio::None,
        modulation: Modulation::Fm,
    };

    // FIXME: placeholder
    let ani = AniConfig::from_raw([0, 0, 0], 0);
    let radio = Radio::new(rfic, &dp.gpioa, &dp.gpiob, &dp.adc, cfg, ani);

    board::init_rda5807_scl_pin(&dp.gpioc);
    let fm_radio = device::fm_radio::FmRadio::new(&dp.gpioa, &dp.gpioc);

    let flashlight = device::flashlight::Flashlight::new(&dp.gpiof);
    let keypad = device::keypad::Keypad::new(&dp.gpioa, &dp.gpiob);
    dbg_println!(serial, "app: starting");

    let mut app = app::App::new(
        radio,
        chip_id,
        keypad,
        storage,
        flashlight,
        fm_radio,
        cfg,
        &mut cp.SYST,
    );
    app.init_battery_samples();

    show_boot(&mut display,&mut app,&backlight,&mut cp.SYST);
    app.reset_backlight_timeout();

    // App::new loads the selected channel into the cached radio configuration.
    // Activate it after any boot tune, before displaying the main radio screen.
    app.radio_mut().enter_rx(&mut cp.SYST);

    let mut ui_state = ui::UiState::new();

    let mut cps_handshake = cps::HandshakeDetector::new();

    let mut fast_tick: u32 = 0;
    let mut real_tick10_last = hal::uptime::now();
    let mut overlay_tick_last = real_tick10_last;
    let mut battery_tick_last = hal::uptime::now_ms();
    loop {
        app.poll_manual_tx(&mut cp.SYST);
        check_power_off(&dp.gpiob, &dp.gpiof, &mut serial, &mut app, &mut cp.SYST);
        app.poll_keys(&mut cp.SYST);
        if let Some(utc) = hal::gps::take_clock() {
            app.set_utc_secs(utc);
        }

        if cps_handshake.poll() {
            cps::run_session(&mut app, &mut cp.SYST, &mut display);
            ui_state = ui::UiState::new();
        }

        if let Some(level) = app.radio_mut().poll_ptt() {
            app.set_physical_ptt(&mut cp.SYST, level);
        }
        app.poll_aprs(&mut cp.SYST);

        let _ = hal::uptime::now32();

        let elapsed10 = hal::uptime::now().wrapping_sub(real_tick10_last);
        if elapsed10 >= 100 {
            let n10 = elapsed10 / 100;
            real_tick10_last = real_tick10_last.wrapping_add(n10.wrapping_mul(100));
            app.poll_tot(&mut cp.SYST, n10);
            app.poll_clock(n10);
            app.poll_no_channels_notice(n10);
        }

        let running_app = matches!(app.mode(), app::Mode::External(_));

        if fast_tick % 5 == 0 {
            let rx_active = app.rssi_open() || app.audio_open();
            let overlay_slot = match app.mode() { app::Mode::External(slot) => Some(slot), _ => None };
            if !app.is_transmitting() && pro_hardware_core::menu_radio::background_rx(overlay_slot,app::overlay::app_holds_rx()) {
                app.poll_squelch(&mut cp.SYST, 2);
            }
            app.poll_dual_standby(&mut cp.SYST, rx_active);
            app.poll_power_save(&mut cp.SYST);
            app.poll_auto_lock(&mut cp.SYST, rx_active);
            app.poll_backlight();
            app.poll_blink();
            app.poll_scan(&mut cp.SYST);

            if !app.power_save_active() {
                let mic = 0; // PRO VOX input not yet mapped.
                app.set_mic_level(mic);
                app.poll_vox(&mut cp.SYST, mic, rx_active);
            }
            let battery_now = hal::uptime::now_ms();
            if battery_now.wrapping_sub(battery_tick_last) >= 250 {
                battery_tick_last = battery_now;
                app.poll_battery();
            }
            app.poll_channel_state();

            let now10 = hal::uptime::now();
            let dt10 = now10.wrapping_sub(overlay_tick_last);
            overlay_tick_last = now10;
            if matches!(app.mode(), app::Mode::External(_)) {
                app::overlay::tick(&mut app, &mut cp.SYST, dt10 as u32);
            }

            // RX/TX indicators follow the radio's actual squelch and RF state in
            // `device::radio` (including blocking APRS packets).
            let illuminated = app.backlight_should_be_on() || app::overlay::backlight_hold();
            if illuminated {
                display.set_visible(true);
                backlight_set(&dp.gpioa,true);
            } else {
                backlight_set(&dp.gpioa,false);
                display.set_visible(false);
            }
            hal::boot::record_screen(app.backlight_remaining_ms(),
                u32::from(illuminated) | (u32::from(app.audio_open())<<1)
                | (u32::from(app.is_transmitting())<<2) | (u32::from(app::overlay::backlight_hold())<<3)
                | ((app.settings().backlight_time as u32)<<8));
        }

        if fast_tick % 15 == 0 {
            if !app.is_transmitting() && !app.power_save_is_asleep() && !running_app {
                let rssi = app.radio_mut().rssi(&mut cp.SYST);
                app.set_rssi_raw(rssi as u8);
            }
            ui::draw(&mut display, &mut app, &mut ui_state, &mut cp.SYST);
            hal::boot::main_ready(hal::uptime::now_ms());
        }

        fast_tick = fast_tick.wrapping_add(1);
        delay_ms(2);
    }
}

fn backlight_set(gpioa: &pac::Gpioa, on: bool) {
    board::set_lcd_backlight(gpioa, on);
}
