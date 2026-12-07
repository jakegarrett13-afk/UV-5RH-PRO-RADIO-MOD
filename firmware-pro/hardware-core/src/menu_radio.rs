//! Fixed installed overlay slots that edit data without taking over the RF path.
pub fn ordinary_overlay(slot: u8) -> bool { matches!(slot,0|1) }
pub fn background_rx(slot: Option<u8>, app_holds_rx: bool) -> bool {
    slot.is_none_or(ordinary_overlay) || app_holds_rx
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_and_data_menus_receive_but_modem_and_scanning_apps_keep_ownership() {
        assert!(background_rx(None,false));
        assert!(background_rx(Some(0),false));
        assert!(background_rx(Some(1),false));
        for slot in 2..9 {
            assert!(!background_rx(Some(slot),false));
            assert!(background_rx(Some(slot),true));
        }
    }
}
