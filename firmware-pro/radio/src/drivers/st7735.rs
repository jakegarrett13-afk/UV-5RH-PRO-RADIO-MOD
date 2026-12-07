use crate::board;
use crate::hal::delay;
use crate::hal::pac;
use core::cell::Cell;
use cortex_m::peripheral::SYST;
use embedded_graphics::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Size},
    pixelcolor::{raw::RawU16, Rgb565},
    prelude::*,
    primitives::Rectangle,
    Pixel,
};

pub const WIDTH: u16 = 160;
pub const HEIGHT: u16 = 128;

pub struct St7735<'a> {
    gpiob: &'a pac::Gpiob,
    spi2: &'a pac::Spi2,
    gps_pixels: Cell<u8>,
}

impl<'a> St7735<'a> {
    pub fn new(gpiob: &'a pac::Gpiob, spi2: &'a pac::Spi2) -> Self {
        St7735 { gpiob, spi2, gps_pixels: Cell::new(0) }
    }

    fn spi_write_byte(&self, b: u8) {
        let base = crate::hal::mmio::SPI2;
        if crate::hal::mmio::wait(base + 8, 2, true) {
            crate::hal::mmio::write16(base + 12, b as u16);
        }
    }

    fn spi_wait_idle(&self) {
        let _ = crate::hal::mmio::wait(crate::hal::mmio::SPI2 + 8, 1 << 7, false);
    }

    fn write_command(&self, cmd: u8) {
        board::set_lcd_dc(self.gpiob, false);
        board::set_lcd_cs(self.gpiob, false);
        self.spi_write_byte(cmd);
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
    }

    fn write_data(&self, bytes: &[u8]) {
        board::set_lcd_dc(self.gpiob, true);
        board::set_lcd_cs(self.gpiob, false);
        for &b in bytes {
            self.spi_write_byte(b);
        }
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
    }

    fn command(&self, cmd: u8, args: &[u8]) {
        self.write_command(cmd);
        if !args.is_empty() {
            self.write_data(args);
        }
    }

    fn set_window(&self, x0: u16, y0: u16, x1: u16, y1: u16) {
        self.command(
            0x2A,
            &[(x0 >> 8) as u8, x0 as u8, (x1 >> 8) as u8, x1 as u8],
        ); // CASET
        self.command(
            0x2B,
            &[(y0 >> 8) as u8, y0 as u8, (y1 >> 8) as u8, y1 as u8],
        ); // RASET
    }

    fn stream_pixel(&self, color: Rgb565) {
        // Menu/app rendering can outlast the GPS queue at8MHz. Drain it while
        // drawing, including draw_iter's many single-pixel LCD transactions.
        let pixels = self.gps_pixels.get().wrapping_add(1);
        self.gps_pixels.set(pixels);
        if pixels & 31 == 0 { crate::hal::manual_tx::service(); }
        if pixels == 0 { crate::hal::gps::service(); }
        let raw: u16 = RawU16::from(color).into_inner();
        self.spi_write_byte((raw >> 8) as u8);
        self.spi_write_byte(raw as u8);
    }

    pub fn init(&self, syst: &mut SYST) {
        board::set_lcd_reset(self.gpiob, false);
        delay::ms(syst, 200);
        board::set_lcd_reset(self.gpiob, true);
        delay::ms(syst, 120);

        self.command(0x28, &[]); // Keep the panel blank until GRAM is populated.

        self.command(0x11, &[]); // SLPOUT
        delay::ms(syst, 120);

        self.command(0xB1, &[0x05, 0x08, 0x05]); // FRMCTR1
        self.command(0xB2, &[0x05, 0x08, 0x05]); // FRMCTR2
        self.command(0xB3, &[0x05, 0x08, 0x05, 0x05, 0x08, 0x05]); // FRMCTR3
        self.command(0xB4, &[0x00]); // INVCTR
        self.command(0xB6, &[0xB4, 0xF0]);
        self.command(0xC0, &[0xA2, 0x02, 0x84]); // PWCTR1
        self.command(0xC1, &[0x05]); // PWCTR2
        self.command(0xC2, &[0x0A, 0x00]); // PWCTR3
        self.command(0xC3, &[0x8A, 0x2A]); // PWCTR4
        self.command(0xC4, &[0x8A, 0xEE]); // PWCTR5
        self.command(0xC5, &[0x0E]); // VMCTR1
        self.command(
            0xE0,
            &[
                0x05, 0x16, 0x0F, 0x18, 0x2F, 0x28, 0x20, 0x22, 0x1F, 0x1B, 0x23, 0x37, 0x00, 0x07,
                0x02, 0x10,
            ],
        ); // GMCTRP1
        self.command(
            0xE1,
            &[
                0x07, 0x1B, 0x0F, 0x17, 0x33, 0x2C, 0x29, 0x2E, 0x30, 0x30, 0x39, 0x3F, 0x00, 0x07,
                0x03, 0x10,
            ],
        ); // GMCTRN1
           // No unverified PLUS panel vendor extension. // vendor extension, purpose unknown
        self.command(0x36, &[0x60]); // MADCTL
        self.command(0x3A, &[0x05]); // COLMOD = RGB565
        delay::ms(syst, 10);
    }

    pub fn set_visible(&self, on: bool) {
        self.command(if on { 0x29 } else { 0x28 }, &[]);
    }
}

impl<'a> OriginDimensions for St7735<'a> {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl<'a> DrawTarget for St7735<'a> {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn fill_contiguous<I>(&mut self, area: &Rectangle, colors: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Self::Color>,
    {
        let clipped = area.intersection(&self.bounding_box());
        if clipped.size.width == 0 || clipped.size.height == 0 {
            return Ok(());
        }
        let x0 = clipped.top_left.x as u16;
        let y0 = clipped.top_left.y as u16;
        let x1 = x0 + clipped.size.width as u16 - 1;
        let y1 = y0 + clipped.size.height as u16 - 1;
        self.set_window(x0, y0, x1, y1);
        self.write_command(0x2C); // RAMWR
        board::set_lcd_dc(self.gpiob, true);
        board::set_lcd_cs(self.gpiob, false);
        if *area == clipped {
            let n = clipped.size.width as usize * clipped.size.height as usize;
            for color in colors.into_iter().take(n) {
                self.stream_pixel(color);
            }
        } else {
            // Colors belong to the original rectangle, including clipped pixels.
            for (point, color) in area.points().zip(colors) {
                if clipped.contains(point) { self.stream_pixel(color); }
            }
        }
        self.spi_wait_idle();
        board::set_lcd_cs(self.gpiob, true);
        Ok(())
    }

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let bb = self.bounding_box();
        let mut next = None;
        for Pixel(coord, color) in pixels {
            if !bb.contains(coord) {
                continue;
            }
            let x = coord.x as u16;
            let y = coord.y as u16;
            if next != Some(coord) {
                if next.is_some() {
                    self.spi_wait_idle();
                    board::set_lcd_cs(self.gpiob, true);
                }
                // Keep adjacent pixels on this row in one RAMWR transaction.
                // Sparse/descending/repeated coordinates start a new window.
                self.set_window(x, y, WIDTH - 1, y);
                self.write_command(0x2C);
                board::set_lcd_dc(self.gpiob, true);
                board::set_lcd_cs(self.gpiob, false);
            }
            self.stream_pixel(color);
            next = Some(Point::new(coord.x + 1, coord.y));
        }
        if next.is_some() {
            self.spi_wait_idle();
            board::set_lcd_cs(self.gpiob, true);
        }
        Ok(())
    }
}
