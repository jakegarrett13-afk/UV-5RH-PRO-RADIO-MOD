//! Execute the real symbol clock and two-wire writer against a GPIO/cycle model.
//! This verifies code timing/abort behavior, not the physical oscillator or PA.
#![allow(dead_code)]
extern crate self as cortex_m;
use std::sync::{Mutex,atomic::{AtomicU32,AtomicBool,Ordering}};
pub mod asm {pub fn delay(_:u32){}pub fn nop(){}}
pub mod interrupt {pub fn free<R>(f:impl FnOnce(&())->R)->R{f(&())}}
mod clock {pub fn core_hz()->u32{64_000_000}}
mod pac {pub struct Gpioa;}
static TIME:AtomicU32=AtomicU32::new(0);
static PTT:AtomicBool=AtomicBool::new(false);
static ACTIVE:AtomicBool=AtomicBool::new(true);
static ACK:AtomicBool=AtomicBool::new(true);
static TIMER:AtomicBool=AtomicBool::new(true);
static GPS_COUNT:AtomicU32=AtomicU32::new(0);
static GPS_COST:AtomicU32=AtomicU32::new(800);
mod board {pub fn read_ptt(_:&super::pac::Gpioa)->bool{super::PTT.load(super::Ordering::Relaxed)}}
mod manual_tx {pub fn active()->bool{super::ACTIVE.load(super::Ordering::Relaxed)}}
mod gps {pub fn service_budget(n:usize){assert_eq!(n,8);super::GPS_COUNT.fetch_add(1,super::Ordering::Relaxed);super::TIME.fetch_add(super::GPS_COST.load(super::Ordering::Relaxed),super::Ordering::Relaxed);}}
#[derive(Default)]
struct Bus {scl:bool,sda:bool,output:bool,started:bool,bits:Vec<bool>,writes:Vec<(u8,u16,u32)>}
static BUS:Mutex<Bus>=Mutex::new(Bus{scl:false,sda:false,output:false,started:false,bits:Vec::new(),writes:Vec::new()});
mod mmio {
    use super::*;pub const A:usize=0x40010800;pub const C:usize=0x40011000;
    pub fn read(addr:usize)->u32 {
        if addr==0xe0001004 {if TIMER.load(Ordering::Relaxed){TIME.fetch_add(64,Ordering::Relaxed)}else{0}}
        else if addr==0xe0001000 && !TIMER.load(Ordering::Relaxed) {1<<25} else {0}
    }
    pub fn modify(_:usize,_:u32,_:u32){}
    pub fn mode(port:usize,pin:u8,value:u32){assert_eq!((port,pin),(C,15));BUS.lock().unwrap().output=value==3;}
    pub fn input(port:usize,pin:u8)->bool{assert_eq!((port,pin),(C,15));!ACK.load(Ordering::Relaxed)}
    pub fn pin(port:usize,pin:u8,high:bool){
        let mut bus=BUS.lock().unwrap();
        if (port,pin)==(A,14) {
            if high&&!bus.scl&&bus.started&&bus.output {let b=bus.sda;bus.bits.push(b);}
            bus.scl=high;
        } else {
            assert_eq!((port,pin),(C,15));
            if bus.scl&&bus.output&&high!=bus.sda {
                if !high {bus.started=true;bus.bits.clear();}
                else if bus.started {
                    // STOP includes one harmless extra SCL edge after 32 data bits.
                    if ACK.load(Ordering::Relaxed) {
                        assert_eq!(bus.bits.len(),33);
                        let bytes:Vec<u8>=bus.bits[..32].chunks(8).map(|bits|bits.iter().fold(0,|v,b|(v<<1)|u8::from(*b))).collect();
                        assert_eq!(bytes[0],0xe2);let when=TIME.load(Ordering::Relaxed);
                        bus.writes.push((bytes[1],u16::from_be_bytes([bytes[2],bytes[3]]),when));
                    }
                    bus.started=false;
                }
            }
            bus.sda=high;
        }
    }
}
#[path="../../radio/src/hal/afsk.rs"] mod actual;
fn reset(){TIME.store(u32::MAX-1_000_000,Ordering::Relaxed);PTT.store(false,Ordering::Relaxed);ACTIVE.store(true,Ordering::Relaxed);ACK.store(true,Ordering::Relaxed);TIMER.store(true,Ordering::Relaxed);GPS_COUNT.store(0,Ordering::Relaxed);GPS_COST.store(800,Ordering::Relaxed);*BUS.lock().unwrap()=Bus::default();}
#[test]
fn real_afsk_writer_clocks_symbols_without_drift_and_aborts_on_faults() {
    use pro_hardware_core::aprs::{Frame,Config,Tones,position_frame};
    reset();assert!(actual::prepare());
    let mut f=Frame::default();position_frame(&Config::default(),pro_gps_core::Navigation{position:Some(pro_gps_core::Position{latitude_e7:0,longitude_e7:0}),..Default::default()},&mut f).unwrap();
    let tones:Vec<_>=Tones::new(f.data(),45).collect();
    let start=TIME.load(Ordering::Relaxed);let report=actual::transmit(f.data(),45);let elapsed=TIME.load(Ordering::Relaxed).wrapping_sub(start);
    assert!(report.ok);assert_eq!(report.bits as usize,tones.len());assert!(report.max_late<64_000_000/12_000);
    let expected=(tones.len() as u64*64_000_000/1200) as u32;assert!(elapsed.abs_diff(expected)<1000);
    let writes=&BUS.lock().unwrap().writes.clone();let mut old=None;let mut wanted=Vec::new();
    for mark in tones {if old!=Some(mark){wanted.push((0x71,if mark{12389}else{22713}));old=Some(mark);}}
    assert_eq!(writes.iter().map(|&(r,v,_)|(r,v)).collect::<Vec<_>>(),wanted);
    assert_eq!(GPS_COUNT.load(Ordering::Relaxed),report.bits as u32/8);
    // No write in the symbol writer may touch PA, frequency, GPIO routes or TX state.
    assert!(writes.iter().all(|&(r,_,_)|r==0x71));
    reset();ACK.store(false,Ordering::Relaxed);assert!(!actual::transmit(f.data(),45).ok);
    reset();PTT.store(true,Ordering::Relaxed);assert_eq!(actual::transmit(f.data(),45).bits,0);
    reset();ACTIVE.store(false,Ordering::Relaxed);assert_eq!(actual::transmit(f.data(),45).bits,0);
    reset();GPS_COST.store(640_000,Ordering::Relaxed);let r=actual::transmit(f.data(),45);assert!(!r.ok);assert_eq!(r.bits,8);
    reset();TIMER.store(false,Ordering::Relaxed);assert!(!actual::prepare());
}
