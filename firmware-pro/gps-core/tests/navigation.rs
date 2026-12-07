use pro_gps_core::{Date, Error, Event, Parser, Position, Sentence, Time};

const RMC: &str = "GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W";
const GGA: &str = "GPGGA,123519,4807.038,N,01131.000,E,1,08,0.9,545.4,M,46.9,M,,";

fn wire(body: &str) -> Vec<u8> {
    let sum = body.bytes().fold(0u8, |a, b| a ^ b);
    format!("${body}*{sum:02X}\r\n").into_bytes()
}

fn feed_bytes(parser: &mut Parser, bytes: &[u8], tick: u32) -> Event {
    let mut event = Event::Pending;
    for &byte in bytes {
        let next = parser.feed(byte, tick);
        if next != Event::Pending {
            event = next;
        }
    }
    event
}

fn feed(parser: &mut Parser, body: &str, tick: u32) -> Event {
    feed_bytes(parser, &wire(body), tick)
}

#[test]
fn standard_rmc_units_and_utc() {
    let mut p = Parser::new();
    // Known NMEA reference sentence, including its independently known checksum.
    assert_eq!(
        feed_bytes(
            &mut p,
            b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A\r\n",
            100
        ),
        Event::Accepted(Sentence::Rmc)
    );
    let fix = p.snapshot(100);
    assert_eq!(
        fix.position,
        Some(Position {
            latitude_e7: 481173000,
            longitude_e7: 115166666
        })
    );
    assert_eq!(
        fix.time,
        Some(Time {
            hour: 12,
            minute: 35,
            second: 19
        })
    );
    assert_eq!(
        fix.date,
        Some(Date {
            year: 1994,
            month: 3,
            day: 23
        })
    );
    assert_eq!(fix.speed_mm_s, Some(11523));
    assert_eq!(fix.course_cdeg, Some(8440));
}

#[test]
fn gga_altitude_satellites_and_mixed_talkers() {
    let mut p = Parser::new();
    feed(&mut p, &RMC.replace("GPRMC", "GNRMC"), 0);
    assert_eq!(
        feed(&mut p, &GGA.replace("GPGGA", "BDGGA"), 5),
        Event::Accepted(Sentence::Gga)
    );
    let fix = p.snapshot(5);
    assert_eq!(fix.altitude_cm, Some(54540));
    assert_eq!(fix.satellites_used, Some(8));
    assert!(fix.position.is_some());
}

#[test]
fn south_west_negative_altitude_and_fractional_time() {
    let mut p = Parser::new();
    feed(
        &mut p,
        "GNGGA,010203.50,3351.0000,S,15112.0000,W,1,12,1.0,-12.34,M,0,M,,",
        0,
    );
    let fix = p.snapshot(0);
    assert_eq!(
        fix.position,
        Some(Position {
            latitude_e7: -338500000,
            longitude_e7: -1512000000
        })
    );
    assert_eq!(fix.altitude_cm, Some(-1234));
    assert_eq!(
        fix.time,
        Some(Time {
            hour: 1,
            minute: 2,
            second: 3
        })
    );
}

#[test]
fn no_fix_sentences_with_empty_fields_invalidate_immediately() {
    for body in ["GNRMC,,V,,,,,,,,,", "GNGGA,,,,,,0,00,,,,,,"] {
        let mut p = Parser::new();
        feed(&mut p, RMC, 0);
        assert!(matches!(feed(&mut p, body, 1), Event::Accepted(_)));
        assert_eq!(p.snapshot(1).position, None);
        assert_eq!(p.snapshot(1).speed_mm_s, None);
    }
}

#[test]
fn checksum_failure_and_trailing_garbage_do_not_mutate_state() {
    let mut p = Parser::new();
    feed(&mut p, RMC, 0);
    let before = p.snapshot(0);
    let mut bad = wire(GGA);
    bad[10] ^= 1;
    assert_eq!(
        feed_bytes(&mut p, &bad, 1),
        Event::Rejected(Error::Checksum)
    );
    assert_eq!(p.snapshot(1), before);
    let mut extra = wire(GGA);
    extra.insert(extra.len() - 2, b'X');
    assert_eq!(
        feed_bytes(&mut p, &extra, 1),
        Event::Rejected(Error::Format)
    );
}

#[test]
fn stale_fix_and_timer_wrap() {
    let mut p = Parser::new();
    let tick = u32::MAX - 100;
    feed(&mut p, RMC, tick);
    assert!(p.snapshot(tick.wrapping_add(10000)).position.is_some());
    assert_eq!(p.snapshot(tick.wrapping_add(10001)).position, None);
    assert_eq!(p.snapshot(tick.wrapping_add(10001)).speed_mm_s, None);
}

#[test]
fn gsv_traffic_does_not_keep_position_alive() {
    let mut p = Parser::new();
    feed(&mut p, RMC, 0);
    assert_eq!(
        feed(&mut p, "GPGSV,1,1,04,01,40,083,41", 9999),
        Event::Ignored
    );
    assert_eq!(p.snapshot(10001).position, None);
}

#[test]
fn altitude_and_motion_have_independent_freshness() {
    let mut p = Parser::new();
    feed(&mut p, GGA, 0);
    feed(&mut p, RMC, 9000);
    assert!(p.snapshot(11000).position.is_some());
    assert_eq!(p.snapshot(11000).altitude_cm, None);
    let mut p = Parser::new();
    feed(&mut p, RMC, 0);
    feed(&mut p, GGA, 9000);
    assert!(p.snapshot(11000).position.is_some());
    assert_eq!(p.snapshot(11000).speed_mm_s, None);
}

#[test]
fn bad_numeric_fields_and_impossible_coordinates_are_rejected_atomically() {
    for invalid in [
        RMC.replace("4807.038", "4860.000"),
        RMC.replace("4807.038", "9000.001"),
        RMC.replace("01131.000", "18100.000"),
        RMC.replace(",N,", ",E,"),
        RMC.replace("022.4", "22junk"),
        RMC.replace("084.4", "361.0"),
        RMC.replace("123519", "246060"),
        RMC.replace("230394", "310226"),
        RMC.replace("4807.038", "4807.03x"),
        RMC.replace("022.4", "99999999999999999999999999999999"),
    ] {
        let mut p = Parser::new();
        feed(&mut p, RMC, 0);
        let before = p.snapshot(0);
        assert_eq!(
            feed(&mut p, &invalid, 1),
            Event::Rejected(Error::Value),
            "{invalid}"
        );
        assert_eq!(p.snapshot(1), before);
    }
}

#[test]
fn leap_day_and_coordinate_boundaries() {
    let mut p = Parser::new();
    let valid = RMC
        .replace("4807.038", "9000.000")
        .replace("01131.000", "18000.000")
        .replace("230394", "290224");
    assert_eq!(feed(&mut p, &valid, 0), Event::Accepted(Sentence::Rmc));
    assert_eq!(
        p.snapshot(0).position,
        Some(Position {
            latitude_e7: 900000000,
            longitude_e7: 1800000000
        })
    );
    assert_eq!(
        feed(&mut p, &valid.replace("290224", "290223"), 0),
        Event::Rejected(Error::Value)
    );
}

#[test]
fn simulation_and_dead_reckoning_are_not_live_fixes() {
    for mode in ["N", "E", "M", "S"] {
        let mut p = Parser::new();
        feed(&mut p, RMC, 0);
        let body = format!("{RMC},{mode}");
        assert_eq!(feed(&mut p, &body, 1), Event::Accepted(Sentence::Rmc));
        assert_eq!(p.snapshot(1).position, None);
    }
}

#[test]
fn interrupted_line_overflow_and_noise_resynchronize() {
    let mut p = Parser::new();
    feed_bytes(&mut p, b"noise\xff$GNRMC,half", 0);
    assert_eq!(feed(&mut p, RMC, 1), Event::Accepted(Sentence::Rmc));
    p.feed(b'$', 1);
    let result = feed_bytes(&mut p, &[b'X'; 200], 1);
    assert_eq!(result, Event::Rejected(Error::TooLong));
    assert_eq!(feed(&mut p, GGA, 2), Event::Accepted(Sentence::Gga));
}

#[test]
fn reset_drops_previous_receiver_state() {
    let mut p = Parser::new();
    feed(&mut p, RMC, 0);
    p.reset();
    assert_eq!(p.snapshot(0), Default::default());
}

#[test]
fn arbitrary_byte_stream_does_not_panic_and_valid_data_recovers() {
    let mut p = Parser::new();
    let mut seed = 12345u32;
    for tick in 0..100_000u32 {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let _ = p.feed(seed as u8, tick);
        let _ = p.snapshot(tick);
    }
    assert_eq!(feed(&mut p, RMC, 100_000), Event::Accepted(Sentence::Rmc));
}
