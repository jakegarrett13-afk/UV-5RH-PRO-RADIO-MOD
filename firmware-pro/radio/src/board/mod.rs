//! PRO wiring derived from the published firmware. Legacy tokens preserve the
//! PLUS application's interfaces, not its original pin assignments.
mod pro_bus;
use crate::hal::{
    mmio::{self as m, A, B, C, D, RCC},
    pac,
};
pub use pro_bus::RfBus;
/// Called from pre_init before .data/.bss initialization or stack painting.
/// These MMIO helpers have no runtime/global dependencies.
pub fn early_backlight_off() {
    pro_hardware_core::boot_fade::early_lights_off(m::read,m::write);
}
pub fn initialize() {
    m::modify(RCC + 0x18, 0, 1 | 4 | 8 | 16 | 32 | (1 << 14));
    m::modify(RCC + 0x1c, 0, (1 << 14) | (1 << 15) | (1 << 17) | (1 << 29));
    // Stock remap: SWJ disabled for PA14 RF and PB3/4 SPI3; SPI3 remap bit28.
    // SWJ_CFG readback is not reliable on F1-class GPIO. Write the complete
    // intended mapping once; no later UART read/modify/write may re-enable it.
    m::write(0x40010004, (4 << 24) | (1 << 28));
    m::pin(A, 15, true);
    m::mode(A, 15, 3);
    m::mode(B, 3, 0xb);
    m::mode(B, 4, 4);
    m::mode(B, 5, 0xb);
    m::write(m::SPI3 + 4, 0);
    m::write(
        m::SPI3,
        3 | (1 << 2) | crate::hal::clock::nor_baud_bits() | (1 << 8) | (1 << 9) | (1 << 6),
    );
    init_lcd_control_pins(&pac::Gpiob);
    init_lcd_backlight_pin(&pac::Gpioa);
    m::mode(B, 13, 0xb);
    m::mode(B, 15, 0xb);
    m::write(m::SPI2 + 4, 0);
    m::write(
        m::SPI2,
        0xc000 | 3 | (1 << 2) | crate::hal::clock::lcd_baud_bits() | (1 << 8) | (1 << 9) | (1 << 6),
    );
    init_fd6818_pins(&pac::Gpioa, &pac::Gpioc);
    init_keypad_pins(&pac::Gpiob);
    init_speaker_switch_pin(&pac::Gpiob);
    set_speaker_switch(&pac::Gpiob, false);
    init_ptt_rxd_pin(&pac::Gpioa);
    init_side_key2_pin(&pac::Gpioa);
}
pub fn init_lcd_control_pins(_: &pac::Gpiob) {
    for (port, pin) in [(B, 12), (A, 12), (A, 8)] {
        m::pin(port, pin, pin != 8);
        m::mode(port, pin, 2);
    }
}
pub fn set_lcd_cs(_: &pac::Gpiob, high: bool) {
    m::pin(B, 12, high);
}
pub fn set_lcd_dc(_: &pac::Gpiob, high: bool) {
    m::pin(A, 12, high);
}
pub fn set_lcd_reset(_: &pac::Gpiob, high: bool) {
    m::pin(A, 8, high);
}
pub fn init_lcd_backlight_pin(_: &pac::Gpioa) {
    // PD2 is the keypad lamps. This board's independent LCD DAC2 is off at0.
    m::pin(D, 2, true);
    m::mode(D, 2, 2);
    m::mode(A, 5, 0);
    m::write(0x40007414, 0);
    m::modify(0x40007400, 0, 1 << 16);
}
pub fn set_lcd_backlight(_: &pac::Gpioa, on: bool) {
    set_lcd_backlight_level(&pac::Gpioa, if on { 255 } else { 0 });
}
pub fn set_lcd_backlight_level(_: &pac::Gpioa, level: u8) {
    pro_hardware_core::boot_fade::write_brightness(level,m::write);
}
pub fn set_norflash_cs(_: &pac::Gpioa, high: bool) {
    m::pin(A, 15, high);
}
pub fn init_fd6818_pins(_: &pac::Gpioa, _: &pac::Gpioc) {
    m::pin(A, 14, true);
    m::mode(A, 14, 2);
    m::pin(C, 15, true);
    m::mode(C, 15, 3);
}
pub fn init_speaker_switch_pin(_: &pac::Gpiob) {
    m::pin(C, 13, false);
    m::mode(C, 13, 2);
}
pub fn set_speaker_switch(_: &pac::Gpiob, on: bool) {
    m::pin(C, 13, on);
}
pub fn init_keypad_pins(_: &pac::Gpiob) {
    for p in 1..=5 {
        m::pin(C, p, true);
        m::mode(C, p, 8);
    }
    for p in 6..=9 {
        m::pin(C, p, true);
        m::mode(C, p, 8);
    }
}
pub fn set_keypad_rows_idle(_: &pac::Gpiob) {
    for p in 1..=5 {
        m::pin(C, p, true);
        m::mode(C, p, 8);
    }
}
pub fn set_keypad_row(g: &pac::Gpiob, phase: u8) {
    set_keypad_rows_idle(g);
    if phase < 5 {
        m::pin(C, phase + 1, false);
        m::mode(C, phase + 1, 2);
    }
}
pub fn read_keypad_column(_: &pac::Gpiob) -> Option<u8> {
    let low = (!(m::read(C + 8) >> 6)) & 15;
    if low.count_ones() == 1 {
        Some(low.trailing_zeros() as u8)
    } else {
        None
    }
}
/// A column grounded with all matrix rows released is a direct side key.
/// Upper CALL uses PC8 (column2); lower uses PC7 (column1). This separates
/// them from the front keypad's row0 Digit5 and Digit9 switches.
pub fn read_side_key1(gpiob: &pac::Gpiob) -> bool {
    set_keypad_rows_idle(gpiob);
    cortex_m::asm::delay(crate::hal::clock::core_hz() / 100_000);
    read_keypad_column(gpiob) == Some(2)
}
pub fn init_side_key2_pin(_: &pac::Gpioa) {
    m::pin(A, 9, true);
    m::mode(A, 9, 8);
}
pub fn read_side_key2(_: &pac::Gpioa) -> bool {
    let gpiob = &pac::Gpiob;
    set_keypad_rows_idle(gpiob);
    cortex_m::asm::delay(crate::hal::clock::core_hz() / 100_000);
    read_keypad_column(gpiob) == Some(1)
}
pub fn init_ptt_rxd_pin(_: &pac::Gpioa) {
    m::pin(A, 10, true);
    m::mode(A, 10, 8);
}
pub fn read_ptt(_: &pac::Gpioa) -> bool {
    !m::input(A, 10)
}
// FM has its own data line PA11, with clock PC14; GPS PA3 is never shared.
pub fn init_rda5807_scl_pin(_: &pac::Gpioc) {
    m::pin(C, 14, true);
    m::mode(C, 14, 2);
    m::pin(A, 11, true);
    m::mode(A, 11, 2);
}
pub fn set_rda5807_scl(_: &pac::Gpioc, high: bool) {
    m::pin(C, 14, high);
}
pub fn set_shared_sda(_: &pac::Gpioa, high: bool) {
    m::pin(A, 11, high);
}
pub fn set_shared_sda_input(_: &pac::Gpioa) {
    m::pin(A, 11, true);
    m::mode(A, 11, 8);
}
pub fn set_shared_sda_output(_: &pac::Gpioa) {
    m::mode(A, 11, 2);
}
pub fn read_shared_sda(_: &pac::Gpioa) -> bool {
    m::input(A, 11)
}
// Pending output mappings stay untouched; the volume knob controls power.
// In particular PA14 must NEVER be driven as the PLUS RX indicator LED: on the
// PRO it is the RF bus clock. Both PRO indicators are BK4829 outputs (green
// GPIO1, red GPIO2), driven by `Fd6818::set_led`; see
// `pro_hardware_core::indicators`. PA1 (raised by stock during TX, purpose
// unconfirmed, not an indicator) stays untouched as in validated TX builds.
pub fn read_power_key(_: &pac::Gpiob) -> bool {
    false
}
pub fn set_power_latch(_: &pac::Gpiof, _: bool) {}
pub fn set_flashlight(_: &pac::Gpiof, _: bool) {}
pub fn init_flashlight_pin(_: &pac::Gpiof) {}

/// Physical matrix sample for the commissioning tool, independent of key labels.
pub fn raw_key_sample() -> u8 {
    if read_side_key2(&pac::Gpioa) {
        return 20;
    }
    if read_side_key1(&pac::Gpiob) {
        return 21;
    }
    for row in 0..5 {
        set_keypad_row(&pac::Gpiob, row);
        cortex_m::asm::delay(crate::hal::clock::core_hz() / 100_000);
        if let Some(col) = read_keypad_column(&pac::Gpiob) {
            set_keypad_rows_idle(&pac::Gpiob);
            return row * 4 + col;
        }
    }
    set_keypad_rows_idle(&pac::Gpiob);
    255
}
