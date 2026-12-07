//! Stock-derived AIR32 clock sequencing, with a lower64MHz test target.
pub const HSI_HZ: u32 = 8_000_000;
pub const TARGET_HZ: u32 = 64_000_000;
pub const RCC: usize = 0x40021000;
pub const SYS: usize = 0x40016c00;
pub const QSPI_KEY: usize = 0x4002228c;
pub const CHIP_ID: usize = 0x1ffff7e8;
pub const ROM_TABLE: usize = 0x1fffd00c;
pub const MUL8: u32 = 0x180000;
const KEYS: [u32; 3] = [0xa7d93a86, 0xab12dfcd, 0xcded3526];

pub trait ClockIo {
    fn read(&mut self, address: usize) -> u32;
    fn write(&mut self, address: usize, value: u32);
    fn wait(&mut self, address: usize, mask: u32, set: bool) -> bool;
    /// Call only a validated vendor ROM entry, with the stock revision's ABI.
    fn rom_config(&mut self, revision: u8, pointer: u32) -> bool;
}
fn modify(io: &mut impl ClockIo, address: usize, clear: u32, set: u32) {
    let value = io.read(address);
    io.write(address, (value & !clear) | set);
}
fn fallback(io: &mut impl ClockIo, status: u32) -> u32 {
    modify(io, RCC + 4, 3, 0);
    let _ = io.wait(RCC + 4, 12, false);
    modify(io, RCC, 1 << 24, 0);
    modify(io, RCC + 4, 0xfff0, 0);
    status
}

///0=64MHz PLL active; nonzero=8MHz HSI fallback with a diagnostic cause.
pub fn configure(io: &mut impl ClockIo) -> u32 {
    modify(io, RCC, 0, 1);
    if !io.wait(RCC, 2, true) { return 1; }
    modify(io, RCC + 4, 3, 0);
    if !io.wait(RCC + 4, 12, false) { return 2; }
    modify(io, RCC, 1 << 24, 0);
    if !io.wait(RCC, 1 << 25, false) { return fallback(io, 3); }
    modify(io, RCC + 4, 0x103ffff0, 0);
    let revision = (io.read(CHIP_ID) >> 24) as u8;
    let pointer = io.read(ROM_TABLE);
    if !matches!(revision, 0x1a..=0x1c)
        || pointer & 1 == 0 || !(0x1fff0001..=0x1fffffff).contains(&pointer) {
        return fallback(io, 4);
    }
    modify(io, RCC, 0, 1 << 16);
    if !io.wait(RCC, 1 << 17, true) { return fallback(io, 5); }
    // Same unlock/gate/ROM/relock ordering as stock0x08001260.
    io.write(RCC + 0xf0, 1);
    for key in KEYS { io.write(SYS, key); }
    let gates = io.read(SYS + 0x18);
    io.write(SYS + 0x18, 0x200183ff);
    io.write(QSPI_KEY, 0xa5a5a5a5);
    if revision == 0x1c { modify(io, RCC + 4, 0x103c0000, MUL8); }
    let configured = io.rom_config(revision, pointer);
    modify(io, RCC + 4, 0x30000, 0x10000);
    io.write(SYS + 0x18, gates);
    for key in KEYS { io.write(SYS, !key); }
    io.write(QSPI_KEY, 0x5a5a5a5a);
    io.write(RCC + 0xf0, 0);
    if !configured { return fallback(io, 6); }
    // HCLK64, APB1=32, APB2=64, ADC=/8; divisors precede the clock increase.
    modify(io, RCC + 4, 0xfff0, 0x400 | 0xc000);
    modify(io, RCC, 0, 1 << 24);
    if !io.wait(RCC, 1 << 25, true) { return fallback(io, 7); }
    modify(io, RCC + 4, 3, 2);
    if !io.wait(RCC + 4, 8, true) { return fallback(io, 8); }
    if io.read(RCC + 4) & 0x103fffff != MUL8 | 0x10000 | 0xc400 | 0xa {
        return fallback(io, 9);
    }
    0
}
pub fn core_hz(status: u32) -> u32 { if status == 0 { TARGET_HZ } else { HSI_HZ } }
pub fn pclk1_hz(status: u32) -> u32 { if status == 0 { TARGET_HZ / 2 } else { HSI_HZ } }
pub fn uart_divisor(clock_hz: u32, baud: u32) -> u32 { (clock_hz + baud / 2) / baud }
