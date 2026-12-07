use cortex_m::peripheral::SYST;
// Keep the shared SysTick running for GPS freshness and key timing. The
// caller's SYST token is retained for PLUS ABI/source compatibility only.
pub fn ms(_syst: &mut SYST, ms: u32) {
    wait_ms(ms);
}
pub fn wait_ms(ms:u32) {
    let start=super::uptime::now_ms();
    let mut serviced=start.wrapping_sub(1);
    loop {
        let now=super::uptime::now_ms();
        if now.wrapping_sub(start)>=ms {break;}
        // Background work consumes the requested interval; never add a fresh
        // CPU-loop millisecond after it. Leave the shared SysTick untouched.
        if now!=serviced {
            serviced=now;
            super::manual_tx::service();
            super::gps::service();
        }
        cortex_m::asm::nop();
    }
}
pub fn us(_syst: &mut SYST, us: u32) {
    cortex_m::asm::delay((super::clock::core_hz() / 1_000_000).saturating_mul(us));
}

/// Read-only CPS self-check, with RF already stopped by the programming session.
/// Compare the old100-loop delay with100ms on the continuous tick clock.
pub fn diagnostics(syst:&mut SYST)->[u8;32] {
    let start=super::uptime::now_ms();
    for _ in 0..100 {
        super::gps::service();
        cortex_m::asm::delay(super::clock::core_hz()/1000);
    }
    let old=super::uptime::now_ms().wrapping_sub(start);
    let start=super::uptime::now_ms();
    ms(syst,100);
    let actual=super::uptime::now_ms().wrapping_sub(start);
    let (used,free)=super::stackprobe::high_water();
    let mut out=[0;32];out[..4].copy_from_slice(b"TMG1");out[4]=1;
    out[5]=u8::from(super::stackprobe::guard_intact());
    for (i,v) in [100,old,actual,used,free,super::stackprobe::current_sp()].iter().enumerate() {
        out[8+i*4..12+i*4].copy_from_slice(&v.to_le_bytes());
    }
    out
}
