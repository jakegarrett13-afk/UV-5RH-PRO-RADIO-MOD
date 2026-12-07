//! Read-only startup timing capture, measured from the initial uptime clock.
use core::sync::atomic::{AtomicU32,Ordering};
static IMAGE_READY: AtomicU32 = AtomicU32::new(0);
static MAIN_READY: AtomicU32 = AtomicU32::new(0);
static SCREEN_FLAGS: AtomicU32 = AtomicU32::new(0);
static SCREEN_REMAINING: AtomicU32 = AtomicU32::new(0);
static SCREEN_AT: AtomicU32 = AtomicU32::new(0);
pub fn image_ready(elapsed: u32) { IMAGE_READY.store(elapsed,Ordering::Relaxed); }
pub fn main_ready(elapsed: u32) {
    let _ = MAIN_READY.compare_exchange(0,elapsed,Ordering::Relaxed,Ordering::Relaxed);
}
pub fn diagnostics() -> [u8;16] {
    let mut out = [0;16];
    out[..4].copy_from_slice(b"BTF1");
    out[4..8].copy_from_slice(&pro_hardware_core::boot_fade::TOTAL_MS.to_le_bytes());
    out[8..12].copy_from_slice(&IMAGE_READY.load(Ordering::Relaxed).to_le_bytes());
    out[12..16].copy_from_slice(&MAIN_READY.load(Ordering::Relaxed).to_le_bytes());
    out
}
pub fn record_screen(remaining: u32, flags: u32) {
    SCREEN_FLAGS.store(flags,Ordering::Relaxed);
    SCREEN_REMAINING.store(remaining,Ordering::Relaxed);
    SCREEN_AT.store(super::uptime::now_ms(),Ordering::Relaxed);
}
pub fn screen_diagnostics() -> [u8;32] {
    let mut out=[0;32];out[..4].copy_from_slice(b"BKL2");
    out[4..8].copy_from_slice(&SCREEN_REMAINING.load(Ordering::Relaxed).to_le_bytes());
    let flags=SCREEN_FLAGS.load(Ordering::Relaxed)
        | (u32::from(super::mmio::read(super::mmio::D+12)&4!=0)<<16);
    out[8..12].copy_from_slice(&flags.to_le_bytes());
    out[12..16].copy_from_slice(&SCREEN_AT.load(Ordering::Relaxed).to_le_bytes());
    out[16..20].copy_from_slice(&super::mmio::read(0x40007414).to_le_bytes());
    out[20..24].copy_from_slice(&super::mmio::read(0x40007430).to_le_bytes());
    out[24..28].copy_from_slice(&super::mmio::read(0x40007400).to_le_bytes());
    out[28..32].copy_from_slice(&super::mmio::read(super::mmio::A).to_le_bytes());
    out
}
