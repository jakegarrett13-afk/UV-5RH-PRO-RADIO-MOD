//! Execute the real physical-PTT dispatcher with instrumented UI/radio ownership.
#![allow(dead_code)]
extern crate self as cortex_m;
pub mod peripheral {pub struct SYST;}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[allow(clippy::enum_variant_names)] // Match the real firmware Mode names.
enum Mode {Standby,AppMenu,ToolsMenu,Aprs,Gps,ModeMenu,RangeInput,Scan,External(u8)}
struct Input {len:usize}
impl Input {fn clear(&mut self){self.len=0;}}
struct App {mode:Mode,key_lock:bool,input:Input,dtmf_dial:Option<u8>,frequency:u32,events:Vec<&'static str>}
impl App {
    fn cancel_aprs_request(&mut self) {}
    fn set_ptt(&mut self,_:&mut peripheral::SYST,on:bool) {
        if on {assert_eq!(self.mode,Mode::Standby);assert_eq!(self.frequency,462650000);}
        self.events.push(if on {"tx"} else {"release"});
    }
}
mod overlay {
    pub fn close_to_radio(app:&mut super::App,_:&mut super::peripheral::SYST){
        app.events.push("app leave");app.frequency=462650000;app.mode=super::Mode::Standby;
    }
}
mod scan {
    pub fn exit(app:&mut super::App,_:&mut super::peripheral::SYST){
        app.events.push("scan leave");app.frequency=462650000;app.mode=super::Mode::Standby;
    }
}
#[path="../../radio/src/app/physical_ptt.rs"] mod physical;
fn app(mode:Mode)->App {App {mode,key_lock:false,input:Input{len:3},dtmf_dial:Some(7),
    frequency:if matches!(mode,Mode::External(_)|Mode::Scan){150000000}else{462650000},events:Vec::new()}}
#[test]
fn all_menus_and_apps_cleanup_before_voice_keys_on_the_main_frequency() {
    for mode in [Mode::AppMenu,Mode::ToolsMenu,Mode::Aprs,Mode::Gps,Mode::ModeMenu,Mode::RangeInput,Mode::Scan,
        Mode::External(0),Mode::External(1),Mode::External(3),Mode::External(7),Mode::External(8)] {
        let mut a=app(mode);physical::dispatch(&mut a,&mut peripheral::SYST,true);
        assert_eq!(a.mode,Mode::Standby);assert_eq!(a.input.len,0);assert_eq!(a.dtmf_dial,None);
        assert_eq!(a.events.last(),Some(&"tx"));
        if matches!(mode,Mode::External(_)){assert_eq!(a.events,["app leave","tx"]);}
    }
}
#[test]
fn main_dtmf_input_is_preserved_and_locked_press_does_not_close_menu() {
    let mut a=app(Mode::Standby);physical::dispatch(&mut a,&mut peripheral::SYST,true);
    assert_eq!(a.dtmf_dial,Some(7));
    let mut a=app(Mode::External(7));a.key_lock=true;
    physical::dispatch(&mut a,&mut peripheral::SYST,true);assert!(a.events.is_empty());
    physical::dispatch(&mut a,&mut peripheral::SYST,false);
    assert_eq!(a.events,["release"]);assert_eq!(a.mode,Mode::External(7));
}
