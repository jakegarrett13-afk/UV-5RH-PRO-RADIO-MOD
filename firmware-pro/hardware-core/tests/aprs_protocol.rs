use pro_hardware_core::aprs::*;
use pro_gps_core::{Navigation, Position};
fn nav(lat: i32, lon: i32) -> Navigation {
    Navigation { position: Some(Position { latitude_e7: lat, longitude_e7: lon }), ..Default::default() }
}
// Independent HDLC receiver: NRZI transitions -> bits -> flag search -> unstuff.
fn receive(tones: impl Iterator<Item = bool>) -> Vec<Vec<u8>> {
    let mut old = true;
    let bits: Vec<_> = tones.map(|mark| { let bit = mark == old; old = mark; bit }).collect();
    let flag = [false, true, true, true, true, true, true, false];
    let starts: Vec<_> = bits.windows(8).enumerate().filter_map(|(i,b)| (b == flag).then_some(i)).collect();
    let mut frames = Vec::new();
    for bounds in starts.windows(2) {
        let (a,b) = (bounds[0] + 8,bounds[1]); if a >= b { continue; }
        let mut plain = Vec::new(); let mut ones = 0;
        for &bit in &bits[a..b] {
            if ones == 5 { assert!(!bit); ones = 0; continue; }
            plain.push(bit); ones = if bit { ones + 1 } else { 0 };
        }
        assert_eq!(plain.len() % 8, 0);
        frames.push(plain.chunks(8).map(|b| b.iter().enumerate().fold(0, |v,(i,&bit)| v | (u8::from(bit) << i))).collect());
    }
    frames
}
fn address(bytes: &[u8]) -> String {
    let name: String = bytes[..6].iter().map(|b| (b >> 1) as char).collect::<String>().trim_end().into();
    let ssid = (bytes[6] >> 1) & 15;
    if ssid == 0 { name } else { format!("{name}-{ssid}") }
}
#[test]
fn station_id_syntax_and_ssid_bits() {
    for good in ["UV5RH-1", "K7ABC-15", "W1AW", "ab1cd-0"] { assert!(Address::parse(good.as_bytes()).is_some()); }
    for bad in ["", "TOOLONG-1", "ABC-16", "ABC-", "ABC--1", "ABC-1X", "123456", "A B-1", "ABC-001"] { assert!(Address::parse(bad.as_bytes()).is_none(), "{bad}"); }
    assert_eq!(Address::parse(b"uv5rh-1").unwrap(), Address::parse(b"UV5RH-1").unwrap());
}
#[test]
fn known_x25_check_value_and_residue() {
    assert_eq!(fcs(b"123456789"), 0x906e);
    let mut v = b"123456789".to_vec(); v.extend_from_slice(&0x906eu16.to_le_bytes());
    assert_eq!(fcs(&v), 0x0f47); // complemented good HDLC residue 0xf0b8.
}
#[test]
fn standard_direct_position_and_independent_hdcl_decode() {
    let c = Config::default(); let mut frame = Frame::default();
    position_frame(&c, nav(490_583_333, -720_291_667), &mut frame).unwrap();
    assert_eq!(address(&frame.data()[..7]), "APZUVR");
    assert_eq!(address(&frame.data()[7..14]), "UV5RH-1");
    assert_eq!(frame.bytes[6], 0xe0); assert_eq!(frame.bytes[13], 0x63);
    assert_eq!(&frame.bytes[14..16], &[3, 0xf0]);
    assert_eq!(&frame.data()[16..frame.len-2], b"!4903.50N/07201.75W[ UV-5RH PRO");
    assert_eq!(fcs(frame.data()), 0x0f47);
    assert_eq!(receive(Tones::new(frame.data(), 45)), vec![frame.data()]);
}
#[test]
fn all_path_extensions_are_only_on_the_last_address() {
    for path in 0..4 {
        let c = Config { path, ..Default::default() }; let mut f = Frame::default();
        position_frame(&c, nav(0,0), &mut f).unwrap();
        let n = [2,3,3,4][path as usize];
        for i in 0..n { assert_eq!(f.bytes[i * 7 + 6] & 1, u8::from(i + 1 == n)); }
        if path == 1 || path == 3 { assert_eq!(address(&f.bytes[14..21]), "WIDE1-1"); }
        if path == 2 { assert_eq!(address(&f.bytes[14..21]), "WIDE2-1"); }
        assert_eq!(&f.bytes[n*7..n*7+2], &[3,0xf0]);
        assert_eq!(receive(Tones::new(f.data(), 1)), vec![f.data()]);
    }
}
#[test]
fn rounding_carries_minutes_and_handles_equator_poles_and_hemispheres() {
    for (lat,lon,expected) in [
        (0,0,"!0000.00N/00000.00E["),
        (-900_000_000,1_800_000_000,"!9000.00S/18000.00E["),
        (129_999_999,-1_799_999_999,"!1300.00N/18000.00W["),
    ] {
        let mut f=Frame::default(); position_frame(&Config::default(),nav(lat,lon),&mut f).unwrap();
        assert!(f.data()[16..].starts_with(expected.as_bytes()));
    }
    for (lat,lon) in [(900_000_001,0),(0,i32::MIN),(0,1_800_000_001)] {
        assert!(position_frame(&Config::default(),nav(lat,lon),&mut Frame::default()).is_none());
    }
}
#[test]
fn optional_course_speed_altitude_and_stale_position() {
    let mut n=nav(0,0); n.course_cdeg=Some(0);n.speed_mm_s=Some(5144);n.altitude_cm=Some(3048);
    let mut f=Frame::default();position_frame(&Config::default(),n,&mut f).unwrap();
    assert!(std::str::from_utf8(&f.data()[16..f.len-2]).unwrap().contains("360/010/A=000100"));
    assert!(position_frame(&Config::default(),Navigation::default(),&mut f).is_none());
    n.altitude_cm=Some(-100);position_frame(&Config::default(),n,&mut f).unwrap();
    assert!(!std::str::from_utf8(&f.data()[16..f.len-2]).unwrap().contains("/A="));
}
#[test]
fn stuffing_exhaustive_single_bytes_and_long_runs_including_frame_final_bit() {
    for byte in 0..=255 { assert_eq!(receive(Tones::new(&[byte],2)),vec![vec![byte]]); }
    for bytes in [vec![0xff;112],vec![0x7e;112],vec![0;112],vec![0xf8],vec![0xfc]] {
        assert_eq!(receive(Tones::new(&bytes,3)),vec![bytes]);
    }
}
#[test]
fn persisted_config_is_bounded_and_never_enables_on_erased_or_corrupt_data() {
    let c=Config::default();assert!(!c.enabled);assert_eq!(c.id_bytes(),b"UV5RH-1");
    assert_eq!(Config::from_bytes(&c.to_bytes()),Some(c));
    assert_eq!(Config::from_bytes(&[0xff;CONFIG_BYTES]),None);
    for index in [4,5,19,20,21,22,23,31] {
        let mut raw=c.to_bytes();raw[index]=255;assert!(Config::from_bytes(&raw).is_none());
    }
    let mut c=Config { enabled:true,frequency:144_390_000, ..c };
    assert_eq!(Config::from_bytes(&c.to_bytes()),Some(c));
    c.id=[b' ';9];assert!(Config::from_bytes(&c.to_bytes()).is_none());
    assert!(valid_frequency(144_390_000));assert!(!valid_frequency(0));assert!(!valid_frequency(144_390_001));
    assert_eq!(crate_layout(),Some(0x1f9000));
}
fn crate_layout()->Option<u32>{pro_hardware_core::storage::logical_to_physical(STORE_ADDR,4096)}
#[test]
fn legacy_record_migrates_without_changing_existing_aprs_behavior() {
    let c=Config{enabled:true,interval:0,frequency:144_390_000,path:3,power:2,..Default::default()};
    let mut legacy=c.to_bytes();legacy[..4].copy_from_slice(b"APR1");legacy[23..].fill(0);
    let migrated=Config::from_bytes(&legacy).unwrap();assert_eq!(migrated,c);
    assert_eq!(&migrated.to_bytes()[..4],b"APR2");
    assert!(migrated.callsign_bytes().is_empty());assert_eq!(migrated.source(),c.source());
    legacy[31]=1;assert!(Config::from_bytes(&legacy).is_none());
}
#[test]
fn callsign_is_the_packet_source_and_device_label_is_reported_separately() {
    let c=Config{callsign:*b"K7ABC-7  ",id:*b"MY RADIO ",path:3,enabled:true,..Default::default()};
    assert_eq!(Config::from_bytes(&c.to_bytes()),Some(c));
    let mut f=Frame::default();let mut n=nav(0,0);n.altitude_cm=Some(3048);n.speed_mm_s=Some(5144);n.course_cdeg=Some(12345);
    position_frame(&c,n,&mut f).unwrap();assert_eq!(address(&f.bytes[7..14]),"K7ABC-7");
    assert!(std::str::from_utf8(&f.data()[30..f.len-2]).unwrap().ends_with("UV-5RH PRO ID:MY RADIO"));
    assert_eq!(fcs(f.data()),0x0f47);assert_eq!(receive(Tones::new(f.data(),45)),vec![f.data()]);
    let c=Config{id:[b' ';9],..c};assert!(position_frame(&c,n,&mut f).is_some());
    assert!(!std::str::from_utf8(&f.data()[30..f.len-2]).unwrap().contains(" ID:"));
    let mut raw=c.to_bytes();raw[23..].copy_from_slice(b"ABC-16   ");assert!(Config::from_bytes(&raw).is_none());
}
#[test]
fn scheduler_and_fractional_baud_do_not_drift_at_clock_or_uptime_wrap() {
    for hz in [8_000_000,64_000_000] {
        let start=u32::MAX-100;let mut clock=BitClock::new(start,hz);let mut end=0;
        for _ in 0..1200 {end=clock.advance();}
        assert_eq!(end,start.wrapping_add(hz));
    }
    for period in INTERVALS {
        let now=u32::MAX-2000;let mut s=Schedule::new(now,period);
        assert!(!s.due(now));assert!(!s.due(now.wrapping_add(period-1)));assert!(s.due(now.wrapping_add(period)));
        s.defer(now);assert!(!s.due(now.wrapping_add(4999)));assert!(s.due(now.wrapping_add(5000)));
        s.sent(now,period);assert_eq!(s.next,now.wrapping_add(period));
    }
}
