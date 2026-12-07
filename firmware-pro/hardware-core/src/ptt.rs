//! Time-based PTT qualification for the shared PTT/programming input.
pub struct PttFilter {
    stable: bool,
    candidate: bool,
    since: u32,
    armed: bool,
    presses: u16,
    pressed_at: u32,
    duration: u32,
}

impl Default for PttFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl PttFilter {
    pub const fn new() -> Self {
        Self {
            stable: false,
            candidate: false,
            since: 0,
            armed: false,
            presses: 0,
            pressed_at: 0,
            duration: 0,
        }
    }

    pub fn sample(&mut self, raw: bool, now: u32) -> Option<bool> {
        if raw != self.candidate {
            self.candidate = raw;
            self.since = now;
        }
        if !raw {
            // Release is immediate; only activation is delayed.
            if self.stable {
                self.stable = false;
                self.duration = now.wrapping_sub(self.pressed_at);
                return Some(false);
            }
            if now.wrapping_sub(self.since) >= 50 {
                self.armed = true;
            }
        } else if self.armed && !self.stable && now.wrapping_sub(self.since) >= 50 {
            self.stable = true;
            self.pressed_at = now;
            self.presses = self.presses.wrapping_add(1);
            return Some(true);
        }
        None
    }

    pub fn diagnostic(&self) -> (bool, bool, u16, u32) {
        (self.stable, self.armed, self.presses, self.duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn held_at_boot_needs_release_and_serial_pulses_do_not_key() {
        let mut ptt = PttFilter::new();
        assert_eq!(ptt.sample(true, 100), None);
        assert_eq!(ptt.sample(true, 1000), None);
        ptt.sample(false, 1100);
        ptt.sample(false, 1150);
        for time in (1200..1300).step_by(4) {
            assert_eq!(ptt.sample(true, time), None);
            assert_eq!(ptt.sample(false, time + 2), None);
        }
        assert_eq!(ptt.diagnostic().2, 0);
    }
    #[test]
    fn real_press_release_duration_and_clock_wrap() {
        let mut ptt = PttFilter::new();
        ptt.sample(false, 50);
        ptt.sample(true, u32::MAX - 20);
        assert_eq!(ptt.sample(true, 30), Some(true));
        assert_eq!(ptt.sample(false, 530), Some(false));
        assert_eq!(ptt.diagnostic(), (false, true, 1, 500));
    }
}
