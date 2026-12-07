//! Temporary GPS-only diagnostic, NOT the requested full radio firmware.
//! No LCD, RF, external-flash, calibration or settings writes are implemented.
//! Emits ASCII at 115200 baud on candidate USART1 PA9; GPS is candidate PA3/PB6.
#![no_std]
#![no_main]

use core::fmt::{self, Write};
use core::sync::atomic::{AtomicU32, Ordering};
use cortex_m::peripheral::{syst::SystClkSource, SYST};
use cortex_m_rt::{entry, exception};
use panic_halt as _;
use pro_board_profile::{mmio::Mmio, Gps};

static MILLIS: AtomicU32 = AtomicU32::new(0);
const HSI_HZ: u32 = 8_000_000;
const RCC: u32 = 0x40021000;
const UART1: u32 = 0x40013800;

fn read(address: u32) -> u32 {
    // All addresses are fixed candidate Air32 peripheral/core addresses.
    unsafe { core::ptr::read_volatile(address as *const u32) }
}
fn write(address: u32, value: u32) {
    unsafe { core::ptr::write_volatile(address as *mut u32, value) }
}
fn modify(address: u32, clear: u32, set: u32) {
    write(address, (read(address) & !clear) | set);
}

fn wait_for(address: u32, mask: u32, expected: u32) {
    // A clock mismatch halts instead of continuing with an invented clock rate.
    for _ in 0..2_000_000 {
        if read(address) & mask == expected {
            return;
        }
    }
    loop {
        cortex_m::asm::wfi();
    }
}

fn clock_to_hsi() {
    modify(RCC, 0, 1); // HSION
    wait_for(RCC, 2, 2);
    modify(RCC + 4, 3, 0); // SW = HSI
    wait_for(RCC + 4, 0xc, 0);
    // Run the small diagnostic at 8 MHz; no proprietary PLL unlock is needed.
    modify(RCC + 4, 0x3ff0, 0); // AHB and both APB clocks undivided
    modify(RCC, 1 << 24, 0); // PLL off after switching away
}

fn init_uart1() {
    modify(RCC + 0x18, 0, 1 | (1 << 2) | (1 << 14)); // AFIO, GPIOA, USART1
                                                     // Route USART1 to PA9/PA10. PA9 is the only UART1 pin configured.
    modify(0x40010004, 1 << 2, 0);
    modify(0x40010804, 0xf << 4, 0xa << 4); // PA9 alternate output, 2 MHz
    write(UART1 + 12, 0);
    write(UART1 + 16, 0);
    write(UART1 + 20, 0);
    write(UART1 + 8, (HSI_HZ + 115200 / 2) / 115200);
    write(UART1 + 12, (1 << 13) | (1 << 3)); // UE + TE, receive/IRQ off
}

struct Telemetry<'a> {
    gps: &'a mut Gps<Mmio>,
    received: &'a mut u32,
}

impl Write for Telemetry<'_> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            // Continue draining GPS while sending output, so a long ASCII
            // report does not block the polled receive-only UART.
            let start = MILLIS.load(Ordering::Relaxed);
            loop {
                let count = self.gps.poll(MILLIS.load(Ordering::Relaxed), 4);
                *self.received = self.received.wrapping_add(count as u32);
                if read(UART1) & (1 << 7) != 0 {
                    break;
                }
                if MILLIS.load(Ordering::Relaxed).wrapping_sub(start) > 100 {
                    return Err(fmt::Error);
                }
            }
            write(UART1 + 4, byte as u32);
        }
        Ok(())
    }
}

#[exception]
fn SysTick() {
    MILLIS.fetch_add(1, Ordering::Relaxed);
}

fn start_tick(syst: &mut SYST) {
    syst.set_clock_source(SystClkSource::Core);
    syst.set_reload(HSI_HZ / 1000 - 1);
    syst.clear_current();
    syst.enable_counter();
    syst.enable_interrupt();
}

#[entry]
fn main() -> ! {
    // Experimental assumption: connected V2 loader hardware shares the
    // published Air32 map. Installing this image requires separate approval;
    // it is explicitly intended to test that assumption, not certify it.
    cortex_m::interrupt::disable();
    let mut core = cortex_m::Peripherals::take().unwrap();
    core.SYST.disable_interrupt();
    core.SYST.disable_counter();
    let nvic = unsafe { &*cortex_m::peripheral::NVIC::PTR };
    for register in &nvic.icer {
        unsafe { register.write(u32::MAX) };
    }
    for register in &nvic.icpr {
        unsafe { register.write(u32::MAX) };
    }
    unsafe { core.SCB.vtor.write(0x08001000) };
    clock_to_hsi();
    init_uart1();
    start_tick(&mut core.SYST);
    // MMIO access remains the experimental part of this diagnostic; ownership
    // is exclusive and all accessed peripheral addresses are fixed/allowlisted.
    let io = unsafe { Mmio::claim_candidate_register_map() };
    let mut gps = Gps::configure(io, HSI_HZ).unwrap();
    gps.set_enabled(true);
    unsafe { cortex_m::interrupt::enable() };
    let mut received = 0u32;
    let cpuid = read(0xe000ed00);
    let mut telemetry = Telemetry {
        gps: &mut gps,
        received: &mut received,
    };
    let _ = writeln!(
        telemetry,
        "PRO-DIAG 0.1 CPU={cpuid:08X} HSI=8000000 UART=115200 GPS=9600\r"
    );
    let _ = writeln!(
        telemetry,
        "GPS-only diagnostic. Radio functions unavailable; no persistent data access.\r"
    );
    let mut report_at = MILLIS.load(Ordering::Relaxed);
    loop {
        let now = MILLIS.load(Ordering::Relaxed);
        received = received.wrapping_add(gps.poll(now, 16) as u32);
        if now.wrapping_sub(report_at) >= 1000 {
            report_at = now;
            let navigation = gps.navigation(now);
            let errors = gps.uart_errors;
            let bytes = received;
            let mut telemetry = Telemetry {
                gps: &mut gps,
                received: &mut received,
            };
            if let Some(position) = navigation.position {
                let _ = writeln!(telemetry, "GPS FIX ms={now} bytes={bytes} errors={errors} lat_e7={} lon_e7={} altitude_cm={:?} sats={:?} utc={:?} date={:?}\r",
                    position.latitude_e7, position.longitude_e7, navigation.altitude_cm,
                    navigation.satellites_used, navigation.time, navigation.date);
            } else {
                let _ = writeln!(
                    telemetry,
                    "GPS SEARCH ms={now} bytes={bytes} errors={errors} utc={:?} sats={:?}\r",
                    navigation.time, navigation.satellites_used
                );
            }
        }
    }
}
