use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::prelude::*;

pub(crate) const SCREEN_W: i32 = 160;
pub(crate) const SCREEN_H: i32 = 128;

#[derive(Clone, Copy, PartialEq)]
pub struct TextBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> TextBuf<N> {
    pub fn new() -> Self {
        TextBuf { buf: [0; N], len: 0 }
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> core::fmt::Write for TextBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let n = bytes.len().min(N - self.len);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

#[path = "../radio/src/ui/backdrop.rs"]
pub mod backdrop;
#[path = "../radio/src/ui/list.rs"]
pub mod list;
#[path = "../radio/src/ui/gps.rs"]
pub mod gps;
#[path = "../radio/src/ui/theme.rs"]
pub mod theme;
