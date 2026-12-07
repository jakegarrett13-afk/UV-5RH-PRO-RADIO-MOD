use super::{mmio as m, pac};
use core::sync::atomic::{AtomicU32, Ordering};
use pro_hardware_core::clock as plan;
static STATUS: AtomicU32 = AtomicU32::new(10);
struct Hardware;
impl plan::ClockIo for Hardware {
    fn read(&mut self, address: usize) -> u32 { m::read(address) }
    fn write(&mut self, address: usize, value: u32) { m::write(address, value); }
    fn wait(&mut self, address: usize, mask: u32, set: bool) -> bool { m::wait(address, mask, set) }
    fn rom_config(&mut self, revision: u8, pointer: u32) -> bool {
        unsafe {
            if revision == 0x1c {
                let entry: unsafe extern "C" fn(u32, u32, u32) = core::mem::transmute(pointer as usize);
                entry(1, 0, 1); //Stock FLASH_Div_2 setting.
            } else {
                let entry: unsafe extern "C" fn(u32, u32, u32, u32) = core::mem::transmute(pointer as usize);
                entry(plan::MUL8, 1, 0, 1);
            }
        }
        true
    }
}
pub fn configure_system_clock(_: &pac::Crm, _: &pac::Flash) {
    STATUS.store(plan::configure(&mut Hardware), Ordering::Relaxed);
}
pub fn core_hz() -> u32 { plan::core_hz(STATUS.load(Ordering::Relaxed)) }
pub fn pclk1_hz() -> u32 { plan::pclk1_hz(STATUS.load(Ordering::Relaxed)) }
pub fn pclk2_hz() -> u32 { core_hz() }
pub fn lcd_baud_bits() -> u32 { if core_hz() == plan::TARGET_HZ { 1 << 3 } else { 0 } }
pub fn nor_baud_bits() -> u32 { if core_hz() == plan::TARGET_HZ { 1 << 3 } else { 2 << 3 } }
pub fn adc_divider_bits() -> u32 { if core_hz() == plan::TARGET_HZ { 3 << 14 } else { 1 << 14 } }
pub fn diagnostics() -> [u8; 48] {
    let mut out = [0; 48];
    out[..4].copy_from_slice(b"CLK1");
    for (i, value) in [STATUS.load(Ordering::Relaxed), core_hz(), pclk1_hz(), pclk2_hz(),
        m::read(plan::CHIP_ID), m::read(plan::ROM_TABLE), m::read(m::RCC), m::read(m::RCC+4),
        m::read(m::UART1+8), m::read(m::UART2+8), m::read(0xe000e014)].iter().enumerate() {
        out[4+i*4..8+i*4].copy_from_slice(&value.to_le_bytes());
    }
    out
}
