//! PRO RX/TX indicator mapping, from the published stock firmware (v2_0_9,
//! confirmed with the same structure in v1_0_92). Both indicators are BK4829
//! outputs in REG 0x33, set through the stock helper 0x0800b630
//! (`mask = 0x40 >> index`):
//!
//! * RX (green): GPIO1, index 5. Squelch open 0x08014506 sets it; squelch
//!   close 0x08014b10 clears it. Owner confirmed on 0.14.3.
//! * TX (red): GPIO2, index 4. The TX indicator callback 0x08018418 (passed as
//!   a function pointer, state block 0x2000023d shared with the TX state
//!   machine) clears GPIO1 and sets GPIO2 for "on", and clears GPIO2 for "off".
//!   The alarm routine 0x08018f40 alternates GPIO1/GPIO2 on a 100 ms timer.
//!
//! MCU PA1, which stock also raises during TX, is NOT the TX LED: driving it on
//! 0.14.3 lit nothing. Its purpose is unconfirmed, so it is left untouched as in
//! every owner-validated TX build.
//!
//! GPIO3..GPIO6 (`0x78`) are the RF band switches and must never change here.

/// REG 0x33 output bit carrying the RX (green) indicator.
pub const RX_LED_BIT: u16 = 0x02;
/// REG 0x33 output bit carrying the TX (red) indicator.
pub const TX_LED_BIT: u16 = 0x04;

/// REG 0x33 word with only one indicator bit changed. Its output driver is
/// enabled (enable-bar cleared) and every other bit is preserved. `None` for an
/// unreadable register (all ones), which must not be written back.
pub fn led_word(previous: u16, bit: u16, on: bool) -> Option<u16> {
    if previous == 0xffff || bit & !(RX_LED_BIT | TX_LED_BIT) != 0 {
        return None;
    }
    let cleared = previous & !(bit << 8) & !bit;
    Some(if on { cleared | bit } else { cleared })
}

/// Cached indicator state, so the shared RF bus is written only on change.
/// `None` means unknown: the next request always writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Led(Option<bool>);

impl Led {
    pub const fn unknown() -> Self {
        Led(None)
    }
    /// The state to write for a request, or `None` when nothing must change.
    pub fn request(&self, on: bool) -> Option<bool> {
        (self.0 != Some(on)).then_some(on)
    }
    /// Record the result of a write attempt; a failed write stays unknown.
    pub fn written(&mut self, on: bool, ok: bool) {
        self.0 = if ok { Some(on) } else { None };
    }
    /// Forget the state after something else rewrote REG 0x33 wholesale.
    pub fn invalidate(&mut self) {
        self.0 = None;
    }
}
