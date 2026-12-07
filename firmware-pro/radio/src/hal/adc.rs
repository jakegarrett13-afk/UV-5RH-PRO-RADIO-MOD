//! PRO battery input: PC0/ADC1 channel10, from stock 0x08006814/0x080068a4.
//! Calibration and conversion waits are bounded; failure is never a zero sample.
use super::{mmio as m, pac};
const ADC: usize = 0x40012400;
pub const INVALID: u16 = u16::MAX;
pub struct Adc<'a> {
    _regs: &'a pac::Adc,
    ready: bool,
}
impl<'a> Adc<'a> {
    pub fn new(regs: &'a pac::Adc) -> Self {
        m::modify(m::RCC + 0x18, 0, (1 << 9) | (1 << 4));
        // ADC remains below14MHz on the PLL and HSI fallback paths.
        m::modify(m::RCC + 4, 0x6000c000, super::clock::adc_divider_bits());
        m::modify(m::RCC + 12, 0, 1 << 9);
        m::modify(m::RCC + 12, 1 << 9, 0);
        m::mode(m::C, 0, 0);
        m::write(ADC + 4, 0); // Single regular conversion, no ADC interrupts.
        m::write(ADC + 8, 0xe0000);
        m::write(ADC + 12, 7); // Channel10: 239.5-cycle sample, as in stock.
        m::write(ADC + 0x2c, 0);
        m::write(ADC + 0x30, 0);
        m::write(ADC + 0x34, 10);
        m::modify(ADC + 8, 0, 1);
        cortex_m::asm::delay(super::clock::core_hz() / 1000);
        m::modify(ADC + 8, 0, 8);
        let mut ready = m::wait(ADC + 8, 8, false);
        if ready {
            m::modify(ADC + 8, 0, 4);
            ready = m::wait(ADC + 8, 4, false);
        }
        Self { _regs: regs, ready }
    }
    pub fn read_channel(&mut self, channel: u8) -> u16 {
        // No probing of shared GPS/RF/audio pins or unvalidated VOX input.
        if !self.ready || channel != 10 {
            return INVALID;
        }
        let _ = m::read(ADC + 0x4c);
        m::write(ADC, 0);
        m::modify(ADC + 8, 0, 0x500000);
        if !m::wait(ADC, 2, true) {
            self.ready = false;
            return INVALID;
        }
        (m::read(ADC + 0x4c) & 0xfff) as u16
    }
}
