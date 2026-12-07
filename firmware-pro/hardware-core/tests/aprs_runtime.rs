//! Run the actual native APRS controller with a recorded RF/storage boundary.
#![allow(dead_code)]
extern crate self as cortex_m;
pub mod peripheral { pub struct SYST; }
use pro_gps_core::{Navigation,Position};
use pro_hardware_core::aprs::Config;
use std::sync::{Mutex,atomic::{AtomicU32,Ordering}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Mode {Standby,Gps,AppMenu,ToolsMenu,Aprs,Scan,External(u8)}
mod device {
    pub mod keypad {
        #[derive(Clone,Copy,PartialEq,Eq)]
        pub enum KeyId {Digit0,Digit1,Digit2,Digit3,Digit4,Digit5,Digit6,Digit7,Digit8,Digit9,Menu,Exit,Up,Down,Asterisk,Pound}
        #[derive(Clone,Copy,PartialEq,Eq)] pub enum KeyEventKind {Single,Long,Repeat,Press,Release}
        pub struct KeyEvent {pub key:KeyId,pub kind:KeyEventKind}
    }
    pub mod radio {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Power {Low,Mid,High}
        #[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum Modulation {Fm,Am}
        #[derive(Clone,Copy,Debug,PartialEq,Eq)] pub enum SubAudio {None,Tone}
    }
}
use device::radio::{Power,Modulation,SubAudio};
use device::keypad::{KeyId,KeyEvent,KeyEventKind};
mod hal {
    use super::*;
    pub mod uptime {use super::*;pub static NOW:AtomicU32=AtomicU32::new(0);pub fn now_ms()->u32{NOW.load(Ordering::Relaxed)}}
    pub mod gps {use super::*;pub static NAV:Mutex<Navigation>=Mutex::new(Navigation{position:None,altitude_cm:None,speed_mm_s:None,course_cdeg:None,satellites_used:None,time:None,date:None});pub fn navigation()->Navigation{*NAV.lock().unwrap()}}
    pub mod delay {pub fn ms(_: &mut peripheral::SYST, n:u32){super::uptime::NOW.fetch_add(n,Ordering::Relaxed); }use super::*;}
    pub mod clock {pub fn core_hz()->u32{64_000_000}}
    pub mod afsk {
        use super::*;
        pub static READY:AtomicU32=AtomicU32::new(1);
        pub static OK:AtomicU32=AtomicU32::new(1);
        pub struct Report {pub ok:bool,pub bits:u16,pub max_late:u32}
        pub fn prepare()->bool{READY.load(Ordering::Relaxed)!=0}
        pub fn transmit(frame:&[u8],flags:u16)->Report {
            assert_eq!(pro_hardware_core::aprs::fcs(frame),0x0f47);assert!(flags>=15);
            Report{ok:OK.load(Ordering::Relaxed)!=0,bits:800,max_late:12}
        }
    }
}
#[path="support/aprs_test_ui.rs"] mod ui;
mod app {pub(crate) use super::{App,actual as aprs};}
mod flash_map {pub mod addr {pub const BOOT_LOGO_ADDR:u32=0xc0000;}}
mod drivers {pub mod st7735 {pub const WIDTH:u16=160;pub const HEIGHT:u16=128;}}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Cfg {freq_hz:u32,tx_freq_hz:u32,wide_band:bool,power:Power,modulation:Modulation,subaudio_tx:SubAudio,subaudio_rx:SubAudio,scramble:u8}
struct Side {cfg:Cfg,rx_only:bool}
struct Settings {tx_forbid:bool,sql_level:u8}
struct Storage {saved:Option<Config>,fail:bool}
impl Storage {
    fn save_aprs(&mut self,c:Config)->bool{self.saved=Some(c);!self.fail}
    fn read_raw(&mut self,addr:u32,out:&mut[u8]) {
        let logo=std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"),"/../../artifacts/radio-0.11/reaper.rgb565")).unwrap();
        let off=(addr-flash_map::addr::BOOT_LOGO_ADDR) as usize;
        out.copy_from_slice(&logo[off..off+out.len()]);
    }
}
struct Radio {cfg:Cfg,busy:bool,ptt:bool,allowed:bool,cal:bool,start:bool,monitor:bool,events:Vec<&'static str>}
impl Radio {
    fn ptt_asserted(&self)->bool{self.ptt}
    fn tx_frequency_allowed(&self,_:u32)->bool{self.allowed}
    fn rssi_open(&self)->bool{false}
    fn audio_is_open(&self)->bool{false}
    fn is_monitor(&self)->bool{self.monitor}
    fn set_monitor(&mut self,v:bool){self.monitor=v;}
    fn set_frequency(&mut self,v:u32){self.cfg.freq_hz=v;}
    fn set_tx_frequency(&mut self,v:u32){self.cfg.tx_freq_hz=v;}
    fn set_wide_bandwidth(&mut self,v:bool){self.cfg.wide_band=v;}
    fn set_modulation(&mut self,v:Modulation){self.cfg.modulation=v;}
    fn set_subaudio_tx(&mut self,v:SubAudio){self.cfg.subaudio_tx=v;}
    fn set_subaudio_rx(&mut self,v:SubAudio){self.cfg.subaudio_rx=v;}
    fn set_scramble_value(&mut self,v:u8){self.cfg.scramble=v;}
    fn set_sql_level(&mut self,_:&mut peripheral::SYST,_:u8){}
    fn set_power(&mut self,v:Power){self.cfg.power=v;}
    fn enter_rx(&mut self,_:&mut peripheral::SYST){self.events.push("rx");}
    fn chip_squelch_open(&mut self,_:&mut peripheral::SYST)->bool{self.busy}
    fn apply_pa_calibration(&mut self,_:&mut Storage,_:u32,_:Power)->bool{self.events.push("cal");self.cal}
    fn enter_packet_tx(&mut self,_:&mut peripheral::SYST)->bool {
        assert_eq!(self.cfg.modulation,Modulation::Fm);assert_eq!(self.cfg.subaudio_rx,SubAudio::None);
        assert_eq!(self.cfg.subaudio_tx,SubAudio::None);assert_eq!(self.cfg.scramble,0);
        assert!(self.cfg.wide_band);self.events.push("packet start");self.start
    }
    fn end_packet_tx(&mut self,_:&mut peripheral::SYST){self.events.push("PA off");}
}
struct App<'a> {aprs:actual::State,mode:Mode,transmitting:bool,manual_tx_started:bool,radio:Radio,settings:Settings,sides:[Side;2],master:usize,watching:usize,storage:Storage,_lifetime:core::marker::PhantomData<&'a ()>}
impl App<'_> {
    fn note_power_save_activity(&mut self,_:&mut peripheral::SYST){}
    fn push_watching_config(&mut self){self.radio.cfg=self.sides[self.watching].cfg;}
    fn storage_mut(&mut self)->&mut Storage{&mut self.storage}
}
fn digit_value(key:KeyId)->Option<u8>{match key {KeyId::Digit0=>Some(0),KeyId::Digit1=>Some(1),KeyId::Digit2=>Some(2),KeyId::Digit3=>Some(3),KeyId::Digit4=>Some(4),KeyId::Digit5=>Some(5),KeyId::Digit6=>Some(6),KeyId::Digit7=>Some(7),KeyId::Digit8=>Some(8),KeyId::Digit9=>Some(9),_=>None}}
#[path="../../radio/src/app/aprs.rs"] mod actual;
fn new()->App<'static> {
    hal::uptime::NOW.store(0,Ordering::Relaxed);*hal::gps::NAV.lock().unwrap()=Navigation::default();
    hal::afsk::READY.store(1,Ordering::Relaxed);hal::afsk::OK.store(1,Ordering::Relaxed);
    let cfg=Cfg{freq_hz:462_650_000,tx_freq_hz:467_650_000,wide_band:false,power:Power::High,modulation:Modulation::Fm,subaudio_tx:SubAudio::Tone,subaudio_rx:SubAudio::Tone,scramble:2};
    App{aprs:actual::State::new(Config::default()),mode:Mode::Aprs,transmitting:false,manual_tx_started:false,
        radio:Radio{cfg,busy:false,ptt:false,allowed:true,cal:true,start:true,monitor:true,events:vec![]},
        settings:Settings{tx_forbid:false,sql_level:3},sides:[Side{cfg,rx_only:false},Side{cfg,rx_only:false}],master:0,watching:1,storage:Storage{saved:None,fail:false},_lifetime:core::marker::PhantomData}
}
fn press(a:&mut App,key:KeyId){actual::dispatch(a,&mut peripheral::SYST,KeyEvent{key,kind:KeyEventKind::Single});}
fn hold(a:&mut App,key:KeyId){actual::dispatch(a,&mut peripheral::SYST,KeyEvent{key,kind:KeyEventKind::Long});}
fn fixed(){*hal::gps::NAV.lock().unwrap()=Navigation{position:Some(Position{latitude_e7:370_000_000,longitude_e7:-1_220_000_000}),..Default::default()};}
fn send(a:&mut App){a.aprs.pending=true;a.aprs.schedule.next=hal::uptime::now_ms();actual::poll(a,&mut peripheral::SYST);}
#[test]
fn actual_native_controller_editor_scheduler_and_radio_ownership() {
    let mut a=new();assert!(!a.aprs.config.enabled);assert_eq!(a.aprs.config.id_bytes(),b"UV5RH-1");
    actual::poll(&mut a,&mut peripheral::SYST);assert!(a.radio.events.is_empty());
    press(&mut a,KeyId::Menu);assert!(a.aprs.config.enabled);assert_eq!(a.storage.saved,Some(a.aprs.config));
    a.aprs.index=1;
    for _ in 0..5 {press(&mut a,KeyId::Menu);}
    assert_eq!(a.aprs.config.interval,3);
    a.aprs.index=2;press(&mut a,KeyId::Menu);assert!(a.aprs.edit==actual::Edit::Frequency);
    for key in [KeyId::Digit1,KeyId::Digit4,KeyId::Digit4,KeyId::Digit3,KeyId::Digit9,KeyId::Digit0,KeyId::Digit0]{press(&mut a,key);}
    press(&mut a,KeyId::Menu);assert_eq!(a.aprs.config.frequency,144_390_000);
    press(&mut a,KeyId::Menu);press(&mut a,KeyId::Menu);assert_eq!(a.aprs.config.frequency,144_390_000); // unchanged re-save.
    press(&mut a,KeyId::Menu);hold(&mut a,KeyId::Exit);press(&mut a,KeyId::Menu);assert_eq!(a.aprs.config.frequency,0);
    press(&mut a,KeyId::Menu);press(&mut a,KeyId::Digit9);press(&mut a,KeyId::Menu);
    assert_eq!(a.aprs.config.frequency,0);assert!(a.aprs.edit==actual::Edit::Frequency);assert_eq!(a.aprs.status,"Bad frequency");press(&mut a,KeyId::Exit);
    a.aprs.index=3;press(&mut a,KeyId::Menu);hold(&mut a,KeyId::Exit);press(&mut a,KeyId::Menu);
    assert!(!a.aprs.config.enabled);assert!(a.aprs.config.id_bytes().is_empty());
    a.aprs.index=0;press(&mut a,KeyId::Menu);assert_eq!(a.aprs.status,"Set callsign");assert!(!a.aprs.config.enabled);
    let mut a=new();a.aprs.index=3;press(&mut a,KeyId::Menu);press(&mut a,KeyId::Up);press(&mut a,KeyId::Pound);press(&mut a,KeyId::Asterisk);press(&mut a,KeyId::Exit);
    assert_eq!(a.aprs.config.id_bytes(),b"UV5RH-1"); // EXIT cancels edits.
    a.aprs.index=4;press(&mut a,KeyId::Menu);assert!(a.aprs.edit==actual::Edit::Callsign);
    a.aprs.buffer= *b"K7ABC-7  ";press(&mut a,KeyId::Menu);
    assert_eq!(a.aprs.config.callsign_bytes(),b"K7ABC-7");assert_eq!(a.aprs.config.id_bytes(),b"UV5RH-1");
    assert_eq!(a.storage.saved,Some(a.aprs.config));
    press(&mut a,KeyId::Menu);a.aprs.buffer= *b"BAD-16   ";press(&mut a,KeyId::Menu);
    assert!(a.aprs.edit==actual::Edit::Callsign);assert_eq!(a.aprs.status,"Invalid callsign");
    press(&mut a,KeyId::Exit);assert_eq!(a.aprs.config.callsign_bytes(),b"K7ABC-7");
    a.aprs.config.enabled=true;a.aprs.index=3;press(&mut a,KeyId::Menu);hold(&mut a,KeyId::Exit);press(&mut a,KeyId::Menu);
    assert!(a.aprs.config.id_bytes().is_empty());assert!(a.aprs.config.enabled); // Callsign still identifies the station.
    a.aprs.index=4;press(&mut a,KeyId::Menu);hold(&mut a,KeyId::Exit);press(&mut a,KeyId::Menu);
    assert!(a.aprs.config.callsign_bytes().is_empty());assert!(!a.aprs.config.enabled);
    a.aprs.config.id= *b"UV5RH-1  ";a.storage.fail=true;a.aprs.index=0;press(&mut a,KeyId::Menu);assert_eq!(a.aprs.status,"Save failed");assert!(!a.aprs.config.enabled);
    let mut a=new();send(&mut a);assert_eq!(a.aprs.status,"No GPS fix");assert!(a.radio.events.is_empty());fixed();
    a.settings.tx_forbid=true;send(&mut a);assert_eq!(a.aprs.status,"TX blocked");assert!(a.radio.events.is_empty());
    a.settings.tx_forbid=false;a.radio.allowed=false;send(&mut a);assert_eq!(a.aprs.status,"TX blocked");
    a.radio.allowed=true;a.sides[0].rx_only=true;send(&mut a);assert_eq!(a.aprs.status,"TX blocked");
    a.sides[0].rx_only=false;
    for mode in [Mode::Scan,Mode::External(2),Mode::External(7),Mode::External(8)] {
        a.mode=mode;send(&mut a);assert!(a.radio.events.is_empty());
    }
    a.mode=Mode::Aprs;a.radio.ptt=true;send(&mut a);assert!(a.radio.events.is_empty());a.radio.ptt=false;
    a.aprs.edit=actual::Edit::Id;send(&mut a);assert!(a.radio.events.is_empty());a.aprs.edit=actual::Edit::None;
    hal::afsk::READY.store(0,Ordering::Relaxed);send(&mut a);assert_eq!(a.aprs.status,"Timer error");assert!(a.radio.events.is_empty());hal::afsk::READY.store(1,Ordering::Relaxed);
    a.aprs.config.frequency=144_390_000;a.radio.busy=true;let before=a.radio.cfg;
    send(&mut a);assert_eq!(a.aprs.status,"Channel busy");assert_eq!(a.radio.cfg,before);assert!(a.radio.monitor);assert!(a.aprs.pending);
    assert!(!a.radio.events.contains(&"packet start"));a.radio.events.clear();a.radio.busy=false;
    send(&mut a);assert_eq!(a.aprs.status,"Sent");assert_eq!(a.aprs.count,1);assert_eq!(a.aprs.last_frequency,144_390_000);
    assert_eq!(a.radio.cfg,before);assert_eq!(a.watching,1);assert!(a.radio.monitor);assert!(!a.aprs.pending);
    assert_eq!(a.radio.events,vec!["rx","cal","packet start","PA off","rx"]);
    a.radio.events.clear();hal::afsk::OK.store(0,Ordering::Relaxed);send(&mut a);
    assert_eq!(a.aprs.status,"Modem error");assert_eq!(a.aprs.count,1);assert_eq!(a.radio.cfg,before);assert!(a.radio.events.contains(&"PA off"));
    a.radio.events.clear();a.radio.start=false;send(&mut a);assert_eq!(a.aprs.status,"TX failed");assert_eq!(a.radio.cfg,before);
    let report=actual::diagnostics(&a);assert_eq!(&report[..4],b"APR1");assert_eq!(u32::from_le_bytes(report[36..40].try_into().unwrap()),1);
    a.radio.events.clear();a.radio.start=true;hal::afsk::OK.store(1,Ordering::Relaxed);
    a.aprs.config.enabled=true;a.aprs.pending=false;a.aprs.config.interval=0;
    a.aprs.schedule=pro_hardware_core::aprs::Schedule::new(hal::uptime::now_ms(),30_000);
    actual::poll(&mut a,&mut peripheral::SYST);assert!(a.radio.events.is_empty());
    hal::uptime::NOW.fetch_add(30_000,Ordering::Relaxed);actual::poll(&mut a,&mut peripheral::SYST);assert_eq!(a.aprs.count,2);
    a.aprs.config.enabled=false;a.aprs.pending=false;hal::uptime::NOW.fetch_add(600_000,Ordering::Relaxed);a.radio.events.clear();
    actual::poll(&mut a,&mut peripheral::SYST);assert!(a.radio.events.is_empty());
    for slot in 0..2 {
        a.mode=Mode::External(slot);send(&mut a);assert_eq!(a.aprs.status,"Sent");
        assert_eq!(a.mode,Mode::External(slot));assert_eq!(a.radio.cfg,before);
    }
    ui::exercise(&mut a);
}
