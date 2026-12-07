//! Stable installed slot numbers, independent of the visible menu hierarchy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Overlay(u8), Apps, Gps, Aprs }
pub const MAIN: [(&str, Item); 6] = [
    ("Settings", Item::Overlay(0)), ("Channel Manager", Item::Overlay(1)),
    ("Apps", Item::Apps), ("Text", Item::Overlay(7)),
    ("GPS", Item::Gps), ("APRS", Item::Aprs),
];
pub const APPS: [(&str, Item); 6] = [
    ("Search/QT", Item::Overlay(2)), ("Spectrum", Item::Overlay(3)),
    ("Band Sweep", Item::Overlay(4)), ("Fox Hunt", Item::Overlay(5)),
    ("Rpt Finder", Item::Overlay(6)), ("FM", Item::Overlay(8)),
];
pub fn items(apps: bool) -> &'static [(&'static str, Item)] { if apps { &APPS } else { &MAIN } }
pub fn is_tool(slot: u8) -> bool { APPS.iter().any(|(_, item)| *item == Item::Overlay(slot)) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requested_order_preserves_all_nine_flash_slots() {
        assert_eq!(MAIN.map(|x| x.0), ["Settings", "Channel Manager", "Apps", "Text", "GPS", "APRS"]);
        let mut slots = 0u16;
        for (_, item) in MAIN.iter().chain(APPS.iter()) {
            if let Item::Overlay(n) = item { assert_eq!(slots & (1 << n), 0); slots |= 1 << n; }
        }
        assert_eq!(slots, 0x1ff);
        assert!(is_tool(8)); assert!(!is_tool(7));
    }
}
