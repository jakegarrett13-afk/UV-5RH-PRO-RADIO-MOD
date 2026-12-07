//! Emit actual production encoder output for independent sound-card TNC testing.
use pro_hardware_core::aprs::{Config, Frame, Tones, position_frame};
use pro_gps_core::{Navigation,Position};
fn main() {
    let out=std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    for index in 0..8 {
        let path=index%4;
        let callsign=if index<4 {[b' ';9]}else{*b"K7ABC-7  "};
        let prefix=if index<4 {"path"}else{"callpath"};
        let c=Config {path,callsign,..Default::default()};
        let nav=Navigation {position:Some(Position{latitude_e7:490_583_333,longitude_e7:-720_291_667}),
            altitude_cm:Some(3048),course_cdeg:Some(12345),speed_mm_s:Some(5144),..Default::default()};
        let mut f=Frame::default();position_frame(&c,nav,&mut f).unwrap();
        std::fs::write(out.join(format!("{prefix}{path}.ax25")),f.data()).unwrap();
        let tones:Vec<u8>=Tones::new(f.data(),c.preamble_flags()).map(u8::from).collect();
        std::fs::write(out.join(format!("{prefix}{path}.tones")),tones).unwrap();
        println!("{prefix}{path}: {} AX.25 bytes",f.len);
    }
}
