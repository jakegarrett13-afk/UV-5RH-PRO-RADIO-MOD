use super::{draw_list, Cache, ListSource};
use crate::app::{self, aprs::{Edit, LABELS, ROWS}};
use core::fmt::Write;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
struct Source<'a, 'b>(&'a mut app::App<'b>);
impl ListSource for Source<'_, '_> {
    fn row_count(&mut self) -> usize { if self.0.aprs.edit == Edit::None { ROWS } else { 7 } }
    fn read_flash(&mut self, address: u32, bytes: &mut [u8]) { self.0.storage_mut().read_raw(address, bytes); }
    fn label(&mut self, index: usize, w: &mut dyn Write) {
        let state = &self.0.aprs;
        if state.edit == Edit::None { let _ = w.write_str(LABELS[index]); return; }
        let label = match index {
            0 => match state.edit { Edit::Id => "Device label", Edit::Callsign => "Callsign + SSID", _ => "MHz (7 digits)" },
            1 => "",
            2 => if state.edit != Edit::Frequency { "UP/DN change letter" } else { "1443900 = 144.3900" },
            3 => if state.edit != Edit::Frequency { "* LEFT  # RIGHT" } else { "* BACKSPACE" },
            4 => "MENU SAVE EXIT QUIT",
            5 => if state.edit != Edit::Frequency { "HOLD EXIT CLEAR" } else { "EMPTY = CURRENT" },
            _ => state.status,
        };
        let _ = w.write_str(label);
    }
    fn value(&mut self, index: usize, w: &mut dyn Write) -> bool {
        let state = &self.0.aprs;
        if state.edit == Edit::None { state.value(index, w); return true; }
        if index != 1 { return false; }
        if state.edit != Edit::Frequency { let _ = w.write_str(crate::ui::ascii_str(&state.buffer)); }
        else {
            for i in 0..7 {
                if i == 3 { let _ = w.write_char('.'); }
                let _ = w.write_char(if i < state.digits as usize { state.buffer[i] as char } else { '_' });
            }
        }
        true
    }
    fn cursor(&mut self, index: usize) -> Option<usize> {
        let s = &self.0.aprs;
        (matches!(s.edit, Edit::Id | Edit::Callsign) && index == 1).then_some(s.cursor)
    }
}
pub fn draw<D: DrawTarget<Color = Rgb565>>(lcd: &mut D, app: &mut app::App, cache: &mut Cache) {
    let title = match app.aprs.edit { Edit::None => "APRS", Edit::Id => "APRS DEVICE ID", Edit::Callsign => "APRS CALLSIGN", Edit::Frequency => "REPORT CHANNEL" };
    let selected = if app.aprs.edit == Edit::None { app.aprs.index } else { 1 };
    draw_list(lcd, title, &mut Source(app), selected, false, cache);
}
