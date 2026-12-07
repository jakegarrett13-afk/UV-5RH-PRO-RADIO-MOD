//! Physical PTT leaves UI/app ownership before using the main channel's TX path.
use super::{App,Mode,overlay,scan};
use cortex_m::peripheral::SYST;
pub(super) fn dispatch(app: &mut App, syst: &mut SYST, pressed: bool) {
    if pressed && app.key_lock { return; }
    if pressed { app.cancel_aprs_request(); }
    if pressed && app.mode != Mode::Standby {
        match app.mode {
            Mode::External(_) => overlay::close_to_radio(app,syst),
            Mode::Scan => scan::exit(app,syst),
            _ => app.mode = Mode::Standby,
        }
        app.input.clear();
        app.dtmf_dial = None;
    }
    app.set_ptt(syst,pressed);
}
