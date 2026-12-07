//! Boot animation scheduling and the board's existing DAC brightness range.
pub const TOTAL_MS: u32 = 3500;
pub const HOLD_MS: u32 = 200;

pub fn level(elapsed_ms: u32, image_ready_ms: u32) -> u8 {
    let end = TOTAL_MS - HOLD_MS;
    if elapsed_ms >= end { return 255; }
    if elapsed_ms <= image_ready_ms { return 0; }
    let duration = end.saturating_sub(image_ready_ms).max(1);
    let x = (elapsed_ms - image_ready_ms).min(duration) * 255 / duration;
    // Smoothstep: gentle beginning/end, with no on/off flicker or image redraws.
    (x * x * (765 - 2 * x) / (255 * 255)) as u8
}

pub fn backlight_dac(level: u8) -> u16 {
    (2400 * level as u32 / 255) as u16
}

/// This unit matches the V2 stock family: DAC2 LCD brightness increases from
/// zero(off), while PD2 independently switches the keypad lamps(active low).
/// The V1 family's opposite DAC polarity does not apply to this board.
pub fn write_brightness(level: u8, mut write: impl FnMut(usize,u32)) {
    if level == 0 {
        write(0x40011410,4); // Keypad lamps off.
        write(0x40007414,0); // LCD lamp off, independently of the keypad.
    } else {
        write(0x40007414,backlight_dac(level) as u32);
        write(0x40011414,4); // Keypad lamps on.
    }
}

/// Safe before RAM initialization: only peripheral reads/writes, no globals.
pub fn early_lights_off(mut read: impl FnMut(usize)->u32, mut write: impl FnMut(usize,u32)) {
    write(0x40021018,read(0x40021018)|(1<<5)|(1<<2)); // GPIOD and GPIOA.
    write(0x40011410,4); // Preset high before changing PD2 into an output.
    write(0x40011400,(read(0x40011400)&!0xf00)|0x200);
    write(0x4002101c,read(0x4002101c)|(1<<29)); // DAC peripheral clock.
    write(0x40007414,0); // Prepare dark LCD value before enabling analog output.
    write(0x40007400,read(0x40007400)|(1<<16));
    write(0x40010800,read(0x40010800)&!(15<<20)); // PA5 DAC2 output, other pins preserved.
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    #[test]
    fn independent_keypad_and_lcd_off_use_the_v2_family_zero_lcd_value() {
        let mut writes=std::vec::Vec::new();
        write_brightness(0,|a,v|writes.push((a,v)));
        assert_eq!(writes,[(0x40011410,4),(0x40007414,0)]);
        writes.clear();
        write_brightness(255,|a,v|writes.push((a,v)));
        assert_eq!(writes,[(0x40007414,2400),(0x40011414,4)]);
        for level in 1..=255 {
            writes.clear();write_brightness(level,|a,v|writes.push((a,v)));
            assert_eq!(writes[0].0,0x40007414);
            assert_eq!(writes[1],(0x40011414,4));
        }
    }
    #[test]
    fn earliest_gate_setup_enables_clock_and_presets_high_before_output_mode() {
        let mut writes=std::vec::Vec::new();
        early_lights_off(|a|match a {0x40021018=>0x4105,0x40011400|0x40010800=>0x44444444,
            0x4002101c=>0,0x40007400=>1,_=>panic!()},
            |a,v|writes.push((a,v)));
        assert_eq!(writes,[(0x40021018,0x4125),(0x40011410,4),(0x40011400,0x44444244),
            (0x4002101c,1<<29),(0x40007414,0),(0x40007400,0x10001),(0x40010800,0x44044444)]);
    }
    #[test]
    fn fade_is_monotonic_and_finishes_within_the_total_startup_budget() {
        for ready in [500,800,1500,2700,3000] {
            let mut previous = 0;
            for elapsed in ready..=TOTAL_MS {
                let current = level(elapsed,ready);
                assert!(current >= previous);
                assert!((0..=2400).contains(&backlight_dac(current)));
                assert!(backlight_dac(current)>=backlight_dac(previous));
                previous = current;
            }
            assert_eq!(level(TOTAL_MS,ready),255);
        }
        assert_eq!(level(800,800),0);
        assert_eq!(level(TOTAL_MS-HOLD_MS,800),255);
        assert_eq!(backlight_dac(0),0);
        assert_eq!(backlight_dac(255),2400);
    }
}
