//! Clock the existing tone oscillator at Bell 202 symbol boundaries.
//! DWT gives cycle deadlines independent of display, SysTick and loop delays.
use super::{clock, mmio as m};
use pro_hardware_core::{aprs::{BitClock, Tones, reached}, rf_write, TwoWire};
const COUNTER: usize = 0xe0001004;
pub fn cycles() -> u32 { m::read(COUNTER) }
pub fn prepare() -> bool {
    m::modify(0xe000edfc, 0, 1 << 24); // DEMCR.TRCENA
    if m::read(0xe0001000) & (1 << 25) != 0 { return false; } // NOCYCCNT
    m::modify(0xe0001000, 0, 1);
    let before = cycles(); cortex_m::asm::delay(64);
    cycles().wrapping_sub(before) > 0
}
fn edge_delay() {
    // True 2 us hold, not the legacy three-cycle CPU delay loop.
    let end = cycles().wrapping_add(clock::core_hz() / 500_000);
    while !reached(cycles(), end) { cortex_m::asm::nop(); }
}
struct PacketBus;
fn clock_pin(high: bool) { m::pin(m::A, 14, high); edge_delay(); }
fn data(high: bool) { m::pin(m::C, 15, high); edge_delay(); }
impl TwoWire for PacketBus {
    fn start(&mut self) {
        m::mode(m::C, 15, 3); data(true); clock_pin(true); data(false); clock_pin(false);
    }
    fn stop(&mut self) {
        m::mode(m::C, 15, 3); clock_pin(false); data(false); clock_pin(true); data(true);
    }
    fn write(&mut self, byte: u8) -> bool {
        m::mode(m::C, 15, 3);
        for bit in (0..8).rev() {
            clock_pin(false); data(byte & (1 << bit) != 0); clock_pin(true); clock_pin(false);
        }
        m::mode(m::C, 15, 8); m::pin(m::C, 15, true);
        clock_pin(true); let ack = !m::input(m::C, 15); clock_pin(false);
        m::mode(m::C, 15, 3); ack
    }
    fn read(&mut self, _: bool) -> u8 { 0xff } // This path only writes the tone oscillator.
}
fn tone(mark: bool) -> bool {
    // Same oscillator scaling as the working roger and voice-access tones.
    let hz: u32 = if mark { 1200 } else { 2200 };
    let word = (hz * 1_032_444 / 100_000) as u16;
    // Only this short bus transaction masks IRQs; GPS can run between symbols.
    cortex_m::interrupt::free(|_| rf_write(&mut PacketBus, 0x71, word).is_ok())
}
pub struct Report { pub ok: bool, pub bits: u16, pub max_late: u32 }
#[inline(never)]
pub fn transmit(frame: &[u8], preamble: u16) -> Report {
    let hz = clock::core_hz();
    let mut report = Report { ok: false, bits: 0, max_late: 0 };
    let mut clock = BitClock::new(cycles(), hz);
    let mut boundary = cycles(); let mut previous = None;
    for mark in Tones::new(frame, preamble) {
        // Bound the entire packet even if a damaged stream iterator never ends.
        if report.bits >= 2400 || !super::manual_tx::active() || crate::board::read_ptt(&super::pac::Gpioa) { return report; }
        let late = cycles().wrapping_sub(boundary);
        report.max_late = report.max_late.max(late);
        if late > hz / 12_000 { return report; } // More than 10% of a symbol late: abort.
        if previous != Some(mark) {
            if !tone(mark) { return report; }
            previous = Some(mark);
        }
        report.bits += 1;
        boundary = clock.advance();
        // Bounded foreground parsing prevents the 9600 baud GPS queue filling.
        if report.bits.is_multiple_of(8) { super::gps::service_budget(8); }
        while !reached(cycles(), boundary) { cortex_m::asm::nop(); }
    }
    report.ok = true; report
}
