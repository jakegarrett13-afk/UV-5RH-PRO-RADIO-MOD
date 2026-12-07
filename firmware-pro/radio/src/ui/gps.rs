use super::TextBuf;
use crate::hal::gps;
use core::fmt::Write;
use embedded_graphics::{
    mono_font::{ascii::FONT_6X10, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
    text::Text,
};
#[derive(Default)]
pub struct Cache {
    lines: Option<[TextBuf<26>; 9]>,
}
pub fn draw<D: DrawTarget<Color = Rgb565>>(lcd: &mut D, offset_minutes: i16, cache: &mut Cache) {
    let nav = gps::navigation();
    let enabled = gps::enabled();
    let mut rows = [TextBuf::<26>::new(); 9];
    let title = if !enabled {
        "GPS OFF"
    } else if nav.position.is_some() {
        "GPS FIX"
    } else {
        "GPS SEARCHING"
    };
    let _ = write!(rows[0], "{}", title);
    if let Some(p) = nav.position {
        coordinate(&mut rows[1], "LAT", p.latitude_e7);
        coordinate(&mut rows[2], "LON", p.longitude_e7);
    } else {
        let _ = write!(rows[1], "Waiting for satellites");
    }
    if let Some(a) = nav.altitude_cm {
        let _ = write!(rows[3], "ALT {} m", a / 100);
    } else {
        let _ = write!(rows[3], "ALT --");
    }
    let _ = write!(rows[3], " SAT {}", nav.satellites_used.unwrap_or(0));
    if let Some(t) = nav.time {
        let secs = pro_hardware_core::local_time::seconds_of_day(
            t.hour as u32 * 3600 + t.minute as u32 * 60 + t.second as u32, offset_minutes);
        let _ = write!(rows[4], "TIME {:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
    } else {
        let _ = write!(rows[4], "TIME --:--:--");
    }
    if let Some(d) = nav.date {
        let _ = write!(rows[5], "UTC DATE {:04}-{:02}-{:02}", d.year, d.month, d.day);
    }
    let offset = offset_minutes;
    let _ = write!(rows[6], "UTC{}{:02}:{:02} UP/DN", if offset < 0 { '-' } else { '+' }, offset.unsigned_abs() / 60, offset.unsigned_abs() % 60);
    let _ = write!(rows[7], "MENU GPS ON/OFF");
    let _ = write!(rows[8], "EXIT RADIO   +/- 15 MIN");
    if cache.lines.is_none() {
        lcd.clear(Rgb565::BLACK).ok();
    }
    let positions = [10, 26, 40, 54, 68, 82, 96, 110, 124];
    for (i, row) in rows.iter().enumerate() {
        if cache.lines.as_ref().is_some_and(|old| old[i] == *row) {
            continue;
        }
        Rectangle::new(Point::new(0, positions[i] - 9), Size::new(160, 12))
            .into_styled(PrimitiveStyle::with_fill(Rgb565::BLACK))
            .draw(lcd)
            .ok();
        let color = if i == 0 {
            Rgb565::CYAN
        } else if i == 6 {
            Rgb565::YELLOW
        } else {
            Rgb565::WHITE
        };
        Text::new(
            row.as_str(),
            Point::new(2, positions[i]),
            MonoTextStyle::new(&FONT_6X10, color),
        )
        .draw(lcd)
        .ok();
    }
    cache.lines = Some(rows);
}
fn coordinate(out: &mut TextBuf<26>, label: &str, value: i32) {
    let v = value.unsigned_abs();
    let _ = write!(
        out,
        "{} {}{}.{:06}",
        label,
        if value < 0 { "-" } else { "" },
        v / 10_000_000,
        (v % 10_000_000) / 10
    );
}
