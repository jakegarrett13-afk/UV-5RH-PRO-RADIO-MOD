//! Continuous 1 ms SysTick, matching the clock used by the installed GPS
//! diagnostic. Legacy API ticks are 100 us units with 1 ms resolution.
use core::sync::atomic::{AtomicU32, Ordering};
static MILLIS: AtomicU32 = AtomicU32::new(0);
pub fn init() {
    super::mmio::write(0xe000e010, 0);
    super::mmio::write(0xe000e014, super::clock::core_hz() / 1000 - 1);
    super::mmio::write(0xe000e018, 0);
    super::mmio::write(0xe000e010, 7);
}
#[cortex_m_rt::exception]
fn SysTick() {
    MILLIS.fetch_add(1, Ordering::Relaxed);
}
pub fn now_ms() -> u32 {
    MILLIS.load(Ordering::Relaxed)
}
pub fn now32() -> u32 {
    now_ms().wrapping_mul(10)
}
pub fn now() -> u16 {
    now32() as u16
}
