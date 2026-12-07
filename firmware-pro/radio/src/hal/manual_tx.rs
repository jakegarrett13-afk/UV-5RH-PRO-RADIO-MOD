//! Foreground-only PA cutoff, also serviced during display drawing/delays.
//! No path here can enable RF; only the private manual driver sequence can.
use core::sync::atomic::{AtomicU32, Ordering};
use pro_hardware_core::{manual_tx::{LIMIT_MS,TAIL_FREQUENCY_WORD,tail_budget_ms,tail_control_word}, rf_write,rf_read};
static STATE: AtomicU32 = AtomicU32::new(0);
static DEADLINE: AtomicU32 = AtomicU32::new(0);
static STOP_GPIO: AtomicU32 = AtomicU32::new(0);
static STOP_AT: AtomicU32 = AtomicU32::new(0);
static STOP_ERRORS: AtomicU32 = AtomicU32::new(0);
static TAIL_CFG: AtomicU32 = AtomicU32::new(255 << 16);
static TAIL_END: AtomicU32 = AtomicU32::new(0);
static TAIL_START: AtomicU32 = AtomicU32::new(0);
static TAIL_LAST_MS: AtomicU32 = AtomicU32::new(0);
static TAIL_COUNT: AtomicU32 = AtomicU32::new(0);
static TAIL_ERRORS: AtomicU32 = AtomicU32::new(0);
static TAIL_READBACK: AtomicU32 = AtomicU32::new(0);
static TAIL_MUTE: AtomicU32 = AtomicU32::new(0);
static TAIL_FLAGS: AtomicU32 = AtomicU32::new(0);
static GENERAL: AtomicU32 = AtomicU32::new(1);

pub fn begin(stop_gpio: u16, tail_gain: Option<u8>, saved_mute: u16) {
    GENERAL.store(0,Ordering::Relaxed);
    let now = super::uptime::now_ms();
    STOP_GPIO.store(stop_gpio as u32, Ordering::Relaxed);
    DEADLINE.store(now.wrapping_add(LIMIT_MS), Ordering::Relaxed);
    STOP_AT.store(now, Ordering::Relaxed);
    STOP_ERRORS.store(0, Ordering::Relaxed);
    TAIL_CFG.store(saved_mute as u32 | ((tail_gain.unwrap_or(255) as u32) << 16),Ordering::Relaxed);
    TAIL_LAST_MS.store(0,Ordering::Relaxed);
    TAIL_ERRORS.store(0,Ordering::Relaxed);
    TAIL_READBACK.store(0,Ordering::Relaxed);
    TAIL_MUTE.store(0,Ordering::Relaxed);
    TAIL_FLAGS.store(0,Ordering::Relaxed);
    STATE.store(1, Ordering::Relaxed);
}

/// Normal voice/VOX/app TX is ended by its owner or the configured user TOT.
/// There is no development-only three-second limit or physical-PTT requirement.
pub fn begin_general(stop_gpio:u16,tail_gain:Option<u8>,saved_mute:u16) {
    begin(stop_gpio,tail_gain,saved_mute);
    GENERAL.store(1,Ordering::Relaxed);
}
pub fn active() -> bool {
    matches!(STATE.load(Ordering::Relaxed),1|2)
}
pub fn reason() -> u32 {
    STATE.load(Ordering::Relaxed) >> 8
}
pub fn stop_errors() -> u32 {
    STOP_ERRORS.load(Ordering::Relaxed)
}
pub fn elapsed_ms() -> u32 {
    if STATE.load(Ordering::Relaxed) == 0 {
        return 0;
    }
    let now = if active() {
        super::uptime::now_ms()
    } else {
        STOP_AT.load(Ordering::Relaxed)
    };
    now.wrapping_sub(DEADLINE.load(Ordering::Relaxed).wrapping_sub(LIMIT_MS))
}
pub fn stop(reason: u32) {
    let phase=STATE.load(Ordering::Relaxed);
    if !matches!(phase,1|2) { return; }
    if STATE
        .compare_exchange(phase, reason << 8, Ordering::Relaxed, Ordering::Relaxed)
        .is_err()
    {
        return;
    }
    let now=super::uptime::now_ms();
    STOP_AT.store(now, Ordering::Relaxed);
    if phase==2 { TAIL_LAST_MS.store(now.wrapping_sub(TAIL_START.load(Ordering::Relaxed)),Ordering::Relaxed); }
    let mut errors = 0;
    for (register, word) in [
        (0x36, 0x0022),
        (0x30, 0),
        (0x33, STOP_GPIO.load(Ordering::Relaxed) as u16),
        (0x51, 0),
    ] {
        if rf_write(&mut crate::board::RfBus, register, word).is_err() {
            errors += 1;
        }
    }
    STOP_ERRORS.store(errors, Ordering::Relaxed);
}

pub fn release() {
    if STATE.load(Ordering::Relaxed)!=1 { return; }
    let now=super::uptime::now_ms();
    let budget=if GENERAL.load(Ordering::Relaxed)!=0 {pro_hardware_core::manual_tx::TAIL_MS}
               else {tail_budget_ms(now,DEADLINE.load(Ordering::Relaxed))};
    if budget==0 { stop(2); return; }
    let cfg=TAIL_CFG.load(Ordering::Relaxed);
    let Some(control)=tail_control_word((cfg>>16) as u8) else { stop(1); return; };
    TAIL_START.store(now,Ordering::Relaxed);
    TAIL_END.store(now.wrapping_add(budget),Ordering::Relaxed);
    if STATE.compare_exchange(1,2,Ordering::Relaxed,Ordering::Relaxed).is_err() { return; }
    // Match PLUS send_tail: no extra voice-mute register mutation.
    for (register,word) in [(0x51,control),(0x07,TAIL_FREQUENCY_WORD)] {
        if rf_write(&mut crate::board::RfBus,register,word).is_err() {
            TAIL_ERRORS.fetch_add(1,Ordering::Relaxed);
            stop(4);
            return;
        }
    }
    let mute=rf_read(&mut crate::board::RfBus,0x50).ok();
    let tone=rf_read(&mut crate::board::RfBus,0x07).ok();
    let read_control=rf_read(&mut crate::board::RfBus,0x51).ok();
    TAIL_MUTE.store(mute.unwrap_or(0xffff) as u32,Ordering::Relaxed);
    TAIL_READBACK.store(tone.unwrap_or(0xffff) as u32 | ((read_control.unwrap_or(0xffff) as u32)<<16),Ordering::Relaxed);
    // This BK4829 returned zero from07 and50 in the hardware trial. Preserve
    // those raw observations; only07's exact written value or observed zero
    // is accepted.51 must still read back the exact control/gain word.
    let flags=u32::from(tone==Some(TAIL_FREQUENCY_WORD))
        | (u32::from(tone==Some(0))<<1) | (u32::from(read_control==Some(control))<<2);
    TAIL_FLAGS.store(flags,Ordering::Relaxed);
    if mute.is_none() || !matches!(tone,Some(0)|Some(TAIL_FREQUENCY_WORD)) || read_control!=Some(control) {
        TAIL_ERRORS.fetch_add(1,Ordering::Relaxed);
        stop(4);
        return;
    }
    TAIL_COUNT.fetch_add(1,Ordering::Relaxed);
}

pub fn diagnostics() -> [u8;32] {
    let mut out=[0;32];
    out[..4].copy_from_slice(b"TAL1");
    out[4]=2;
    out[6]=(TAIL_CFG.load(Ordering::Relaxed)>>16) as u8;
    out[7]=u8::from(STATE.load(Ordering::Relaxed)==2) | ((TAIL_FLAGS.load(Ordering::Relaxed) as u8)<<1);
    out[8..12].copy_from_slice(&TAIL_COUNT.load(Ordering::Relaxed).to_le_bytes());
    out[12..16].copy_from_slice(&TAIL_LAST_MS.load(Ordering::Relaxed).to_le_bytes());
    out[16..20].copy_from_slice(&TAIL_READBACK.load(Ordering::Relaxed).to_le_bytes());
    out[20..22].copy_from_slice(&(TAIL_MUTE.load(Ordering::Relaxed) as u16).to_le_bytes());
    out[22..24].copy_from_slice(&(TAIL_CFG.load(Ordering::Relaxed) as u16).to_le_bytes());
    out[24..26].copy_from_slice(&(TAIL_ERRORS.load(Ordering::Relaxed) as u16).to_le_bytes());
    out[26..28].copy_from_slice(&(stop_errors() as u16).to_le_bytes());
    let limit=if GENERAL.load(Ordering::Relaxed)!=0 {0} else {LIMIT_MS};
    out[28..32].copy_from_slice(&limit.to_le_bytes());
    out
}
pub fn service() {
    if !active() {
        return;
    }
    let now=super::uptime::now_ms();
    if GENERAL.load(Ordering::Relaxed)==0 && tail_budget_ms(now,DEADLINE.load(Ordering::Relaxed))==0 { stop(2); return; }
    if STATE.load(Ordering::Relaxed)==2 {
        if tail_budget_ms(now,TAIL_END.load(Ordering::Relaxed))==0 { stop(1); }
    } else if GENERAL.load(Ordering::Relaxed)==0 && !crate::board::read_ptt(&super::pac::Gpioa) { release(); }
}

#[cfg(test)]
pub fn reset_for_test() {
    for value in [&STATE,&DEADLINE,&STOP_GPIO,&STOP_AT,&STOP_ERRORS,&TAIL_END,&TAIL_START,
        &TAIL_LAST_MS,&TAIL_COUNT,&TAIL_ERRORS,&TAIL_READBACK,&TAIL_MUTE,&TAIL_FLAGS,&GENERAL] { value.store(0,Ordering::Relaxed); }
    TAIL_CFG.store(255<<16,Ordering::Relaxed);
}
