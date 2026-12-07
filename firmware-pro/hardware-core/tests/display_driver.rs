//! Exercise the actual LCD driver against a captured command/data bus.
#![allow(dead_code)]
extern crate self as cortex_m;
pub mod peripheral { pub struct SYST; }
use std::cell::RefCell;
thread_local! {
    static BUS: RefCell<(bool, Vec<(bool, u8)>)> = const { RefCell::new((false, Vec::new())) };
}
mod hal {
    pub mod pac { pub struct Gpiob; pub struct Spi2; }
    pub mod delay { pub fn ms(_: &mut crate::peripheral::SYST, _: u32) {} }
    pub mod gps { pub fn service() {} }
    pub mod manual_tx { pub fn service() {} }
    pub mod mmio {
        pub const SPI2: usize = 0;
        pub fn wait(_: usize, _: u32, _: bool) -> bool { true }
        pub fn write16(_: usize, value: u16) {
            crate::BUS.with(|bus| {
                let mut bus = bus.borrow_mut();
                let dc = bus.0;
                bus.1.push((dc, value as u8));
            });
        }
    }
}
mod board {
    pub fn set_lcd_dc(_: &crate::hal::pac::Gpiob, high: bool) {
        crate::BUS.with(|bus| bus.borrow_mut().0 = high);
    }
    pub fn set_lcd_cs(_: &crate::hal::pac::Gpiob, _: bool) {}
    pub fn set_lcd_reset(_: &crate::hal::pac::Gpiob, _: bool) {}
}
#[path = "../../radio/src/drivers/st7735.rs"]
mod st7735;
use embedded_graphics::{pixelcolor::{Rgb565, raw::RawU16}, prelude::*, primitives::Rectangle};

fn capture(draw: impl FnOnce(&mut st7735::St7735<'_>)) -> (Vec<u16>, usize, usize) {
    BUS.with(|bus| bus.borrow_mut().1.clear());
    let mut lcd = st7735::St7735::new(&hal::pac::Gpiob, &hal::pac::Spi2);
    draw(&mut lcd);
    let writes = BUS.with(|bus| bus.borrow().1.clone());
    let (mut command, mut args, mut half) = (0, Vec::new(), None);
    let (mut x0, mut x1, mut y0, mut y1, mut x, mut y) = (0, 159, 0, 127, 0, 0);
    let mut image = vec![0u16; 160 * 128];
    let mut windows = 0;
    for &(dc, byte) in &writes {
        if !dc {
            command = byte;
            args.clear();
            half = None;
            if byte == 0x2c { x = x0; y = y0; windows += 1; }
        } else if command == 0x2a || command == 0x2b {
            args.push(byte);
            if args.len() == 4 {
                let start = u16::from_be_bytes([args[0], args[1]]) as usize;
                let end = u16::from_be_bytes([args[2], args[3]]) as usize;
                if command == 0x2a { x0 = start; x1 = end; } else { y0 = start; y1 = end; }
            }
        } else if command == 0x2c {
            if let Some(high) = half.take() {
                assert!(x <= x1 && y <= y1 && x < 160 && y < 128);
                image[y * 160 + x] = u16::from_be_bytes([high, byte]);
                x += 1;
                if x > x1 { x = x0; y += 1; }
            } else { half = Some(byte); }
        }
    }
    (image, windows, writes.len())
}

#[test]
fn adjacent_row_pixels_share_one_window_and_preserve_each_color() {
    let pixels: Vec<_> = (0..160).map(|x| Pixel(Point::new(x, 7), Rgb565::from(RawU16::new(x as u16 + 1)))).collect();
    let (image, windows, bytes) = capture(|lcd| lcd.draw_iter(pixels).unwrap());
    assert_eq!(windows, 1);
    assert_eq!(bytes, 11 + 160 * 2); // Old path:160*(11+2)=2080 bytes.
    assert_eq!(&image[7*160..8*160], &(1..=160).collect::<Vec<u16>>());
    assert!(image[..7*160].iter().all(|&v| v == 0));
}

#[test]
fn sparse_reversed_repeated_wrapped_and_clipped_pixels_match_input_order() {
    let coords = [(-1, 2), (1, 2), (2, 2), (5, 2), (4, 2), (4, 2),
        (159, 2), (160, 2), (0, 3), (1, 3), (4, 128)];
    let mut expected = vec![0; 160*128];
    let pixels: Vec<_> = coords.iter().enumerate().map(|(i, &(x,y))| {
        let raw = i as u16 + 1;
        if (0..160).contains(&x) && (0..128).contains(&y) { expected[y as usize*160+x as usize] = raw; }
        Pixel(Point::new(x,y), Rgb565::from(RawU16::new(raw)))
    }).collect();
    let (image, _, _) = capture(|lcd| lcd.draw_iter(pixels).unwrap());
    assert_eq!(image, expected);
}

#[test]
fn contiguous_clipping_keeps_the_original_color_coordinates() {
    let area = Rectangle::new(Point::new(-2, -1), Size::new(5, 4));
    let (image, windows, _) = capture(|lcd| lcd.fill_contiguous(&area,
        (1..=20).map(|raw| Rgb565::from(RawU16::new(raw)))).unwrap());
    assert_eq!(windows, 1);
    assert_eq!(&image[..3], &[8,9,10]);
    assert_eq!(&image[160..163], &[13,14,15]);
    assert_eq!(&image[320..323], &[18,19,20]);
    assert_eq!(image[3], 0);
}
