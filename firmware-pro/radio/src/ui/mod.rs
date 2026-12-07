mod backdrop;
pub(crate) mod boot;
pub(crate) mod cps;
mod gps;
mod aprs;
mod icons;
mod launcher;
mod list;
mod modes;
mod scan;
mod standby;
mod theme;

pub(crate) use list::{draw_list, Cache, ListSource};

use crate::app;
use crate::device::display::Display;
use cortex_m::peripheral::SYST;
use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{PrimitiveStyle, Rectangle};
use core::sync::atomic::{AtomicU32, Ordering};

static MENU_LAST_MS: AtomicU32 = AtomicU32::new(0);
static MENU_MAX_MS: AtomicU32 = AtomicU32::new(0);
static MENU_OPENS: AtomicU32 = AtomicU32::new(0);

pub(crate) fn draw_timings() -> [u8; 16] {
    let mut out = [0; 16];
    out[..4].copy_from_slice(b"DSP1");
    for (i, value) in [MENU_LAST_MS.load(Ordering::Relaxed),
        MENU_MAX_MS.load(Ordering::Relaxed), MENU_OPENS.load(Ordering::Relaxed)]
        .iter().enumerate() {
        out[4+i*4..8+i*4].copy_from_slice(&value.to_le_bytes());
    }
    out
}

pub(crate) const SCREEN_W: i32 = crate::drivers::st7735::WIDTH as i32;
pub(crate) const SCREEN_H: i32 = crate::drivers::st7735::HEIGHT as i32;

pub(crate) fn clear_strip<D>(lcd: &mut D, y: i32, h: i32)
where
    D: DrawTarget<Color = Rgb565>,
{
    Rectangle::new(Point::new(0, y), Size::new(SCREEN_W as u32, h as u32))
        .into_styled(PrimitiveStyle::with_fill(Rgb565::BLACK))
        .draw(lcd)
        .ok();
}

/// Text for the screen, or nothing if it isn't ASCII, which is all the fonts draw.
/// Saves the 600 bytes of flash a full UTF-8 check costs.
pub fn ascii_str(bytes: &[u8]) -> &str {
    if bytes.is_ascii() {
        // SAFETY: ASCII is always valid UTF-8.
        unsafe { core::str::from_utf8_unchecked(bytes) }
    } else {
        ""
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct TextBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> TextBuf<N> {
    pub fn new() -> Self {
        TextBuf {
            buf: [0; N],
            len: 0,
        }
    }

    pub fn as_str(&self) -> &str {
        ascii_str(&self.buf[..self.len])
    }
}

impl<const N: usize> core::fmt::Write for TextBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let space = N - self.len;
        let n = bytes.len().min(space);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

pub struct UiState {
    last_mode: Option<app::Mode>,
    gps_refresh: Option<u32>,
    gps_cache: gps::Cache,
    standby: standby::Cache,
    list: list::Cache,
    scan: scan::Cache,
    range: modes::RangeCache,
    aprs_revision: u32,
}

impl UiState {
    pub fn new() -> Self {
        UiState {
            last_mode: None,
            gps_refresh: None,
            gps_cache: gps::Cache::default(),
            standby: standby::Cache::new(),
            list: list::Cache::new(),
            scan: scan::Cache::new(),
            range: modes::RangeCache::new(),
            aprs_revision: u32::MAX,
        }
    }
}

#[allow(dead_code)]
fn draw_stack_probe<D>(lcd: &mut D)
where
    D: DrawTarget<Color = Rgb565>,
{
    use core::fmt::Write;
    use embedded_graphics::mono_font::{ascii::FONT_6X10, MonoTextStyle};
    use embedded_graphics::text::Text;

    let (used, free) = crate::hal::stackprobe::high_water();
    let mut t: TextBuf<16> = TextBuf::new();
    let _ = write!(t, "U{used} F{free}");

    let y = SCREEN_H - 10;
    clear_strip(lcd, y, 10);
    Text::new(
        t.as_str(),
        Point::new(1, y + 8),
        MonoTextStyle::new(&FONT_6X10, Rgb565::new(31, 63, 0)),
    )
    .draw(lcd)
    .ok();
}

#[inline(never)]
pub fn draw(
    display: &mut Display<'_>,
    app: &mut app::App<'_>,
    state: &mut UiState,
    syst: &mut SYST,
) {
    let lcd = display.as_draw_target();
    let mode = app.mode();
    let time_menu = mode == app::Mode::AppMenu && state.last_mode != Some(mode);
    let started = crate::hal::uptime::now_ms();
    if state.last_mode != Some(mode) {
        state.gps_refresh = None;
        state.gps_cache = gps::Cache::default();
        state.standby = standby::Cache::new();
        state.list = list::Cache::new();
        state.scan = scan::Cache::new();
        state.range = modes::RangeCache::new();
    }
    state.last_mode = Some(mode);
    match mode {
        app::Mode::Gps => {
            let now = crate::hal::uptime::now_ms();
            if state.gps_refresh.is_none_or(|t| now.wrapping_sub(t) >= 500) {
                gps::draw(lcd, app.utc_offset_minutes(), &mut state.gps_cache);
                state.gps_refresh = Some(now);
            }
        }
        app::Mode::AppMenu | app::Mode::ToolsMenu => launcher::draw_app_menu(lcd, app, &mut state.list),
        app::Mode::Aprs => {
            if state.aprs_revision != app.aprs.revision {
                state.aprs_revision = app.aprs.revision;
                state.list = list::Cache::new();
            }
            aprs::draw(lcd, app, &mut state.list);
        },
        app::Mode::Scan => scan::draw_scan(lcd, app, &mut state.scan),
        app::Mode::ModeMenu => modes::draw_menu(lcd, app, &mut state.list),
        app::Mode::RangeInput => modes::draw_range(lcd, app, &mut state.range),
        app::Mode::External(_) => app::overlay::draw(lcd, app, syst),
        _ => standby::draw_standby(lcd, app, &mut state.standby),
    };
    if time_menu {
        let elapsed = crate::hal::uptime::now_ms().wrapping_sub(started);
        MENU_LAST_MS.store(elapsed, Ordering::Relaxed);
        MENU_MAX_MS.fetch_max(elapsed, Ordering::Relaxed);
        MENU_OPENS.fetch_add(1, Ordering::Relaxed);
    }
}
