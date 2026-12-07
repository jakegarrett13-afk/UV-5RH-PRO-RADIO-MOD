//! Run the actual foreground lease/cutoff source against a simulated RF bus.
#![allow(dead_code)]
use std::{cell::RefCell,collections::BTreeMap,sync::{Mutex,atomic::{AtomicBool,AtomicU32,Ordering}}};
static LOCK: Mutex<()> = Mutex::new(());
static NOW: AtomicU32 = AtomicU32::new(0);
static PRESSED: AtomicBool = AtomicBool::new(true);
mod uptime { pub fn now_ms()->u32 { crate::NOW.load(std::sync::atomic::Ordering::Relaxed) } }
mod pac { pub struct Gpioa; }
#[derive(Default)]
struct Bus {
    registers:BTreeMap<u8,u16>,writes:Vec<(u8,u16)>,bytes:Vec<u8>,read_register:u8,read_index:u8,fail_once:Option<u8>,zero_reads:Vec<u8>,
}
thread_local! { static BUS: RefCell<Bus> = RefCell::new(Bus::default()); }
mod board {
    pub struct RfBus;
    pub fn read_ptt(_: &crate::pac::Gpioa)->bool { crate::PRESSED.load(std::sync::atomic::Ordering::Relaxed) }
    impl pro_hardware_core::TwoWire for RfBus {
        fn start(&mut self) { crate::BUS.with(|bus| {
            let mut b=bus.borrow_mut();
            if b.bytes.len()==2 && b.bytes[0]==0xe2 { b.read_register=b.bytes[1]; }
            b.bytes.clear(); b.read_index=0;
        }); }
        fn stop(&mut self) { crate::BUS.with(|bus| {
            let mut b=bus.borrow_mut();
            if b.bytes.len()==4 && b.bytes[0]==0xe2 {
                let register=b.bytes[1]; let value=u16::from_be_bytes([b.bytes[2],b.bytes[3]]);
                b.registers.insert(register,value); b.writes.push((register,value));
            }
            b.bytes.clear();
        }); }
        fn write(&mut self,value:u8)->bool { crate::BUS.with(|bus| {
            let mut b=bus.borrow_mut(); let index=b.bytes.len(); b.bytes.push(value);
            if index==1 && b.fail_once==Some(value) { b.fail_once=None; false } else { true }
        }) }
        fn read(&mut self,_acknowledge:bool)->u8 { crate::BUS.with(|bus| {
            let mut b=bus.borrow_mut();
            let value=if b.zero_reads.contains(&b.read_register) { 0 } else { *b.registers.get(&b.read_register).unwrap_or(&0) };
            let byte=if b.read_index==0 { (value>>8) as u8 } else { value as u8 };
            b.read_index+=1; byte
        }) }
    }
}
#[path="../../radio/src/hal/manual_tx.rs"] mod lease;
fn setup(gain:Option<u8>)->std::sync::MutexGuard<'static,()> {
    let guard=LOCK.lock().unwrap();
    lease::reset_for_test(); NOW.store(0,Ordering::Relaxed); PRESSED.store(true,Ordering::Relaxed);
    BUS.with(|bus| *bus.borrow_mut()=Bus {
        registers:[(0x36,0x77a0),(0x30,0xc1fe),(0x33,0x8040),(0x50,0),(0x51,0)].into(),..Bus::default()
    });
    lease::begin(0x8000,gain,0); guard
}
fn at(now:u32,pressed:bool) {
    NOW.store(now,Ordering::Relaxed); PRESSED.store(pressed,Ordering::Relaxed); lease::service();
}
fn assert_off() {
    assert!(!lease::active());
    BUS.with(|bus| {
        let b=bus.borrow();
        let mute=u16::from_le_bytes(lease::diagnostics()[22..24].try_into().unwrap());
        for (register,value) in [(0x36,0x22),(0x30,0),(0x33,0x8000),(0x50,mute),(0x51,0)] {
            assert_eq!(b.registers.get(&register),Some(&value));
        }
        assert!(!b.writes.iter().any(|&(r,v)| (r==0x36 && v!=0x22)||(r==0x30 && v!=0)));
    });
}
#[test]
fn release_sends_plus_tail_then_cuts_rf_without_mutating_voice_mute() {
    let _guard=setup(Some(0x45));
    at(1000,false); assert!(lease::active());
    BUS.with(|bus| assert_eq!(&bus.borrow().writes[..2],&[(0x51,0x9045),(0x07,0x0471)]));
    at(1299,false); assert!(lease::active());
    at(1300,false); assert_off();
    assert_eq!(lease::reason(),1); assert_eq!(lease::elapsed_ms(),1300);
    let data=lease::diagnostics();
    assert_eq!(u32::from_le_bytes(data[8..12].try_into().unwrap()),1);
    assert_eq!(u32::from_le_bytes(data[12..16].try_into().unwrap()),300);
    assert_eq!(u32::from_le_bytes(data[16..20].try_into().unwrap()),0x90450471);
    assert_eq!(lease::stop_errors(),0);
    BUS.with(|bus| assert!(!bus.borrow().writes.iter().any(|&(r,_)| r==0x50)));
}
#[test]
fn late_release_tail_is_truncated_at_original_three_second_deadline() {
    let _guard=setup(Some(0x45));
    at(2900,false); assert!(lease::active());
    at(2999,true); assert!(lease::active()); // Re-press cannot extend the tail.
    at(3000,true); assert_off();
    assert_eq!(lease::reason(),2); assert_eq!(lease::elapsed_ms(),3000);
    assert_eq!(u32::from_le_bytes(lease::diagnostics()[12..16].try_into().unwrap()),100);
}
#[test]
fn held_ptt_timeout_cuts_immediately_without_tail() {
    let _guard=setup(Some(0x45));
    at(3000,true); assert_off(); assert_eq!(lease::reason(),2);
    BUS.with(|bus| assert!(!bus.borrow().writes.contains(&(0x51,0x9045))));
}
#[test]
fn disabled_tail_preserves_immediate_release_cutoff() {
    let _guard=setup(None);
    at(1000,false); assert_off(); assert_eq!(lease::elapsed_ms(),1000);
    BUS.with(|bus| assert!(!bus.borrow().writes.contains(&(0x51,0x9045))));
}
#[test]
fn tail_register_nack_aborts_rf_without_changing_voice_mute() {
    let _guard=setup(Some(0x45));
    BUS.with(|bus| bus.borrow_mut().fail_once=Some(0x51));
    at(1000,false); assert_off(); assert_eq!(lease::reason(),4);
    assert_eq!(u16::from_le_bytes(lease::diagnostics()[24..26].try_into().unwrap()),1);
}
#[test]
fn real_tail_state_machine_survives_clock_wrap() {
    let _guard=setup(Some(0x45));
    NOW.store(u32::MAX-99,Ordering::Relaxed); lease::begin(0x8000,Some(0x45),0);
    at(1000,false); assert!(lease::active());
    at(1300,false); assert_off(); assert_eq!(lease::elapsed_ms(),1400);
}
#[test]
fn hardware_observed_zero_readbacks_are_recorded_without_false_fault() {
    let _guard=setup(Some(0x45));
    BUS.with(|bus| bus.borrow_mut().zero_reads=vec![0x07,0x50]);
    at(1000,false); assert!(lease::active());
    at(1300,false); assert_off(); assert_eq!(lease::reason(),1);
    let data=lease::diagnostics();
    assert_eq!(data[4],2); assert_eq!(data[7],0x0c);
    assert_eq!(u32::from_le_bytes(data[16..20].try_into().unwrap()),0x90450000);
    assert_eq!(u32::from_le_bytes(data[8..12].try_into().unwrap()),1);
}
#[test]
fn control_register_mismatch_still_aborts_rf() {
    let _guard=setup(Some(0x45));
    BUS.with(|bus| bus.borrow_mut().zero_reads=vec![0x51]);
    at(1000,false); assert_off(); assert_eq!(lease::reason(),4);
    assert_eq!(u16::from_le_bytes(lease::diagnostics()[24..26].try_into().unwrap()),1);
}
#[test]
fn unrelated_mute_register_bits_are_never_changed_by_tail_or_cutoff() {
    let _guard=setup(Some(0x45));
    BUS.with(|bus| { bus.borrow_mut().registers.insert(0x50,0x0010); });
    lease::begin(0x8000,Some(0x45),0x0010);
    at(1000,false); at(1300,false); assert_off();
    BUS.with(|bus| assert!(!bus.borrow().writes.iter().any(|&(r,_)| r==0x50)));
}

#[test]
fn all_stock_power_levels_share_release_and_held_key_cutoff() {
    let _guard=setup(Some(0x45));
    for word in [0x77a0,0xaba0,0xf8bf] {
        lease::reset_for_test(); NOW.store(0,Ordering::Relaxed);
        PRESSED.store(true,Ordering::Relaxed);
        BUS.with(|bus| { let mut b=bus.borrow_mut(); b.writes.clear(); b.registers.insert(0x36,word); });
        lease::begin(0x8000,Some(0x45),0);
        at(1000,false); at(1300,false); assert_off();
        assert_eq!(lease::reason(),1);
        NOW.store(2000,Ordering::Relaxed); lease::begin(0x8000,Some(0x45),0);
        at(5000,true); assert_off(); assert_eq!(lease::reason(),2);
        at(6000,true); assert_off(); // Service cannot re-key a held button.
    }
}

#[test]
fn general_app_tx_has_no_test_deadline_or_physical_button_requirement() {
    let _guard=setup(Some(0x45));
    lease::begin_general(0x8000,Some(0x45),0);
    at(3000,false); assert!(lease::active());
    at(30000,false); assert!(lease::active());
    assert_eq!(u32::from_le_bytes(lease::diagnostics()[28..32].try_into().unwrap()),0);
    lease::release(); at(30300,false); assert_off();
    assert_eq!(lease::reason(),1);
}
