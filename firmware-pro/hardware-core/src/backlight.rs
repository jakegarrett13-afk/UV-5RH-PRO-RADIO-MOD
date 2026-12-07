//! Inactivity timing in milliseconds, independent of UI/render loop speed.
pub fn deadline(now: u32, setting: u8) -> u32 {
    now.wrapping_add(setting.min(4) as u32 * 5000)
}
pub fn remaining(now: u32, deadline: u32) -> u32 {
    let left = deadline.wrapping_sub(now);
    if left < 0x8000_0000 { left } else { 0 }
}
pub fn on(now: u32, deadline: u32, setting: u8, transmitting: bool) -> bool {
    transmitting || setting == 0 || remaining(now,deadline) != 0
}
/// Idle TEXT is a listener, not a continuously changing measurement display.
pub fn app_hold(slot: Option<u8>, requested: bool) -> bool {
    requested && slot != Some(7)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ten_second_timeout_uses_elapsed_time_even_across_wrap_and_slow_rendering() {
        for start in [0,u32::MAX-4000] {
            let end=deadline(start,2);
            for elapsed in [0,100,9999] {assert!(on(start.wrapping_add(elapsed),end,2,false));}
            for elapsed in [10000,10001,60000] {assert!(!on(start.wrapping_add(elapsed),end,2,false));}
            assert!(on(start.wrapping_add(60000),end,2,true));
        }
        assert!(on(60000,0,0,false)); // User-selected continuous illumination.
        assert!(!app_hold(Some(7),true));
        for slot in [3,4,5] {assert!(app_hold(Some(slot),true));}
    }
}
