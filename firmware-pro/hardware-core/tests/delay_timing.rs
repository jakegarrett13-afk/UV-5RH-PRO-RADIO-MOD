//! Execute the actual HAL delay with a fake continuous SysTick and costly GPS work.
extern crate self as cortex_m;
use std::sync::{Mutex,atomic::{AtomicU32,Ordering}};
static LOCK:Mutex<()>=Mutex::new(());
static NOW:AtomicU32=AtomicU32::new(0);
static WORK:AtomicU32=AtomicU32::new(0);
static GPS:AtomicU32=AtomicU32::new(0);
static RF:AtomicU32=AtomicU32::new(0);
static CYCLE_DELAYS:AtomicU32=AtomicU32::new(0);
pub mod peripheral {pub struct SYST;}
pub mod asm {
    pub fn nop(){crate::NOW.fetch_add(1,std::sync::atomic::Ordering::Relaxed);}
    pub fn delay(cycles:u32){
        crate::CYCLE_DELAYS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
        crate::NOW.fetch_add((cycles/64_000)*2,std::sync::atomic::Ordering::Relaxed);
    }
}
mod uptime {pub fn now_ms()->u32 {crate::NOW.load(std::sync::atomic::Ordering::Relaxed)}}
mod clock {pub fn core_hz()->u32 {64_000_000}}
mod stackprobe {
    pub fn guard_intact()->bool {true}
    pub fn high_water()->(u32,u32) {(2048,4096)}
    pub fn current_sp()->u32 {0x20003800}
}
mod manual_tx {pub fn service(){crate::RF.fetch_add(1,std::sync::atomic::Ordering::Relaxed);}}
mod gps {pub fn service(){
    crate::GPS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
    crate::NOW.fetch_add(crate::WORK.load(std::sync::atomic::Ordering::Relaxed),std::sync::atomic::Ordering::Relaxed);
}}
#[path="../../radio/src/hal/delay.rs"] mod delay;

#[test]
fn measured_delay_includes_background_work_and_survives_tick_wrap() {
    let _guard=LOCK.lock().unwrap();
    CYCLE_DELAYS.store(0,Ordering::Relaxed);
    for start in [0,u32::MAX-50] {
        for work in [0,2] {
            NOW.store(start,Ordering::Relaxed);WORK.store(work,Ordering::Relaxed);
            GPS.store(0,Ordering::Relaxed);RF.store(0,Ordering::Relaxed);
            delay::ms(&mut peripheral::SYST,100);
            let elapsed=NOW.load(Ordering::Relaxed).wrapping_sub(start);
            assert!((100..=102).contains(&elapsed),"work{work}, elapsed{elapsed}");
            assert!(GPS.load(Ordering::Relaxed)>0);assert_eq!(GPS.load(Ordering::Relaxed),RF.load(Ordering::Relaxed));
            assert_eq!(CYCLE_DELAYS.load(Ordering::Relaxed),0);
        }
    }
    NOW.store(123,Ordering::Relaxed);GPS.store(0,Ordering::Relaxed);
    delay::ms(&mut peripheral::SYST,0);assert_eq!(NOW.load(Ordering::Relaxed),123);assert_eq!(GPS.load(Ordering::Relaxed),0);
    delay::us(&mut peripheral::SYST,2);assert_eq!(CYCLE_DELAYS.load(Ordering::Relaxed),1);
}

#[test]
fn diagnostic_exposes_slow_cycle_loop_without_repeating_it_in_normal_delays() {
    let _guard=LOCK.lock().unwrap();NOW.store(0,Ordering::Relaxed);WORK.store(0,Ordering::Relaxed);
    let data=delay::diagnostics(&mut peripheral::SYST);
    assert_eq!(&data[..4],b"TMG1");assert_eq!(data[5],1);
    let word=|at|u32::from_le_bytes(data[at..at+4].try_into().unwrap());
    assert_eq!(word(8),100);assert_eq!(word(12),200);assert_eq!(word(16),100);assert_eq!(word(24),4096);
}
