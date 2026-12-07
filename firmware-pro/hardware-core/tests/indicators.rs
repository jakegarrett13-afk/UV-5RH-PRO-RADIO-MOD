use pro_hardware_core::indicators::{led_word, Led, RX_LED_BIT, TX_LED_BIT};
use pro_hardware_core::manual_tx::switch_word;

#[test]
fn stock_mapping() {
    // Stock REG 0x33 helper: mask = 0x40 >> index; RX uses index 5, TX index 4.
    assert_eq!(RX_LED_BIT, 0x40 >> 5);
    assert_eq!(TX_LED_BIT, 0x40 >> 4);
    // Neither indicator overlaps the band switches.
    assert_eq!((RX_LED_BIT | TX_LED_BIT) & 0x78, 0);
}

#[test]
fn word_changes_only_one_indicator_and_enables_its_driver() {
    // Port init value: GPIO7/GPIO4 drivers disabled, all outputs low.
    assert_eq!(led_word(0x9000, RX_LED_BIT, true), Some(0x9002));
    assert_eq!(led_word(0x9002, RX_LED_BIT, false), Some(0x9000));
    assert_eq!(led_word(0x9000, TX_LED_BIT, true), Some(0x9004));
    assert_eq!(led_word(0x9006, TX_LED_BIT, false), Some(0x9002));
    for bit in [RX_LED_BIT, TX_LED_BIT] {
        // A disabled driver is enabled; band switch bits survive both ways.
        for band in [0x08, 0x10, 0x20, 0x40] {
            let word = 0x9000 | (bit << 8) | band;
            assert_eq!(led_word(word, bit, true), Some(0x9000 | band | bit));
            assert_eq!(led_word(word, bit, false), Some(0x9000 | band));
        }
        assert_eq!(led_word(0xffff, bit, true), None);
    }
    // Only indicator bits may be changed through this path.
    assert_eq!(led_word(0x9000, 0x08, true), None);
}

#[test]
fn band_switching_preserves_indicators() {
    for tx in [false, true] {
        for uhf in [false, true] {
            let lit = switch_word(0x9006, tx, uhf);
            assert_eq!(lit & (RX_LED_BIT | TX_LED_BIT), RX_LED_BIT | TX_LED_BIT);
            assert_eq!(switch_word(0x9000, tx, uhf) & (RX_LED_BIT | TX_LED_BIT), 0);
        }
    }
}

#[test]
fn cache_writes_only_on_change_and_retries_failures() {
    let mut led = Led::unknown();
    assert_eq!(led.request(false), Some(false));
    led.written(false, true);
    assert_eq!(led.request(false), None);
    assert_eq!(led.request(true), Some(true));
    led.written(true, false);
    assert_eq!(led.request(true), Some(true));
    led.written(true, true);
    assert_eq!(led.request(true), None);
    led.invalidate();
    assert_eq!(led.request(true), Some(true));
}
