//! Execute the real LCD initializer and verify no uninitialized frame is exposed.
#![allow(dead_code)]
extern crate self as cortex_m;
pub mod peripheral {pub struct SYST;}
use std::sync::{Mutex,atomic::{AtomicBool,AtomicU32,Ordering}};
static COMMANDS:Mutex<Vec<u8>>=Mutex::new(Vec::new());
static DC:AtomicBool=AtomicBool::new(false);
static DATA:AtomicU32=AtomicU32::new(0);
mod hal {
    pub mod pac {pub struct Gpiob;pub struct Spi2;}
    pub mod delay {pub fn ms(_:&mut crate::peripheral::SYST,_:u32){}}
    pub mod gps {pub fn service(){}}
    pub mod manual_tx {pub fn service(){}}
    pub mod mmio {
        pub const SPI2:usize=0;
        pub fn wait(_:usize,_:u32,_:bool)->bool{true}
        pub fn write16(_:usize,v:u16){
            if crate::DC.load(crate::Ordering::Relaxed){crate::DATA.fetch_add(1,crate::Ordering::Relaxed);}
            else {crate::COMMANDS.lock().unwrap().push(v as u8);}
        }
    }
}
mod board {
    pub fn set_lcd_dc(_:&crate::hal::pac::Gpiob,v:bool){crate::DC.store(v,crate::Ordering::Relaxed);}
    pub fn set_lcd_cs(_:&crate::hal::pac::Gpiob,_:bool){}
    pub fn set_lcd_reset(_:&crate::hal::pac::Gpiob,_:bool){}
}
#[path="../../radio/src/drivers/st7735.rs"] mod lcd;
#[test]
fn panel_stays_off_through_initialization_and_full_gram_population() {
    use embedded_graphics::{prelude::*,pixelcolor::Rgb565};
    let mut d=lcd::St7735::new(&hal::pac::Gpiob,&hal::pac::Spi2);
    d.init(&mut peripheral::SYST);
    assert!(COMMANDS.lock().unwrap().contains(&0x28));
    assert!(!COMMANDS.lock().unwrap().contains(&0x29));
    let before=DATA.load(Ordering::Relaxed);
    d.clear(Rgb565::BLACK).unwrap();
    assert!(DATA.load(Ordering::Relaxed)-before>=160*128*2);
    assert!(!COMMANDS.lock().unwrap().contains(&0x29));
    d.set_visible(true);assert_eq!(COMMANDS.lock().unwrap().last(),Some(&0x29));
    d.set_visible(false);assert_eq!(COMMANDS.lock().unwrap().last(),Some(&0x28));
}
