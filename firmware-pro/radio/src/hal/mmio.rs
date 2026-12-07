//! AIR32/STM32F1-style register map evidenced in published PRO firmware.
pub const A: usize = 0x40010800;
pub const B: usize = 0x40010c00;
pub const C: usize = 0x40011000;
pub const D: usize = 0x40011400;
pub const RCC: usize = 0x40021000;
pub const UART1: usize = 0x40013800;
pub const UART2: usize = 0x40004400;
pub const SPI2: usize = 0x40003800;
pub const SPI3: usize = 0x40003c00;
#[inline]
pub fn read(addr: usize) -> u32 {
    unsafe { (addr as *const u32).read_volatile() }
}
#[inline]
pub fn write(addr: usize, value: u32) {
    unsafe { (addr as *mut u32).write_volatile(value) }
}
pub fn write8(addr: usize, value: u8) {
    unsafe { (addr as *mut u8).write_volatile(value) }
}
#[inline]
pub fn write16(addr: usize, value: u16) {
    unsafe { (addr as *mut u16).write_volatile(value) }
}
#[inline]
pub fn modify(addr: usize, clear: u32, set: u32) {
    cortex_m::interrupt::free(|_| write(addr, (read(addr) & !clear) | set));
}
pub fn mode(port: usize, pin: u8, nibble: u32) {
    let reg = port + if pin < 8 { 0 } else { 4 };
    let shift = (pin % 8) * 4;
    modify(reg, 15 << shift, nibble << shift);
}
#[inline]
pub fn pin(port: usize, pin: u8, high: bool) {
    write(port + if high { 0x10 } else { 0x14 }, 1 << pin);
}
#[inline]
pub fn input(port: usize, pin: u8) -> bool {
    read(port + 8) & (1 << pin) != 0
}

/// Bounded peripheral waits: a disconnected/mismapped controller must not
/// leave boot or the serial backup interface stuck forever.
pub fn wait(addr: usize, mask: u32, set: bool) -> bool {
    for _ in 0..100_000 {
        if (read(addr) & mask != 0) == set {
            return true;
        }
    }
    false
}
pub fn spi_transfer(base: usize, value: u8) -> Option<u8> {
    if !wait(base + 8, 1 << 7, false) {
        return None;
    }
    // Clear a prior transaction's receive byte/OVR before clocking a new one.
    for _ in 0..8 {
        if read(base + 8) & 1 == 0 {
            break;
        }
        let _ = unsafe { ((base + 12) as *const u16).read_volatile() };
    }
    let _ = read(base + 8);
    if !wait(base + 8, 2, true) {
        return None;
    }
    unsafe {
        ((base + 12) as *mut u16).write_volatile(value as u16);
    }
    if !wait(base + 8, 1, true) || !wait(base + 8, 1 << 7, false) {
        return None;
    }
    Some(unsafe { ((base + 12) as *const u16).read_volatile() } as u8)
}

/// Read an already selected NOR data stream. Every dummy byte is paired with
/// its received byte, so RX cannot overrun. BSY/drain are transaction boundaries,
/// rather than six separate peripheral waits for every data byte.
pub fn spi_read(base: usize, out: &mut [u8]) -> bool {
    for byte in out {
        if !wait(base + 8, 2, true) { return false; }
        write16(base + 12, 0xff);
        if !wait(base + 8, 1, true) { return false; }
        *byte = unsafe { ((base + 12) as *const u16).read_volatile() } as u8;
    }
    wait(base + 8, 1 << 7, false)
}
