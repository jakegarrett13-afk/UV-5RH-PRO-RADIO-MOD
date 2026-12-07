use crate::hal::mmio::{self as m, A, C};
use pro_hardware_core::TwoWire;

pub struct RfBus;
fn delay() {
    cortex_m::asm::delay(crate::hal::clock::core_hz() / 500_000);
}
fn scl(high: bool) {
    m::pin(A, 14, high);
    delay();
}
fn sda(high: bool) {
    m::pin(C, 15, high);
    delay();
}
fn output() {
    m::mode(C, 15, 3);
}
fn input() {
    m::mode(C, 15, 8);
    m::pin(C, 15, true);
}
impl TwoWire for RfBus {
    fn start(&mut self) {
        output();
        sda(true);
        scl(true);
        sda(false);
        scl(false);
    }
    fn stop(&mut self) {
        output();
        scl(false);
        sda(false);
        scl(true);
        sda(true);
    }
    fn write(&mut self, byte: u8) -> bool {
        output();
        for bit in (0..8).rev() {
            scl(false);
            sda(byte & (1 << bit) != 0);
            scl(true);
            scl(false);
        }
        input();
        scl(true);
        let ack = !m::input(C, 15);
        scl(false);
        output();
        ack
    }
    fn read(&mut self, acknowledge: bool) -> u8 {
        input();
        let mut value = 0;
        for _ in 0..8 {
            scl(false);
            scl(true);
            value = (value << 1) | u8::from(m::input(C, 15));
            scl(false);
        }
        output();
        sda(!acknowledge);
        scl(true);
        scl(false);
        sda(true);
        value
    }
}
