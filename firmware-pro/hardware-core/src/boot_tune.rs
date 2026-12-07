//! Approved mixed-octave preview: ten notes once, 120 BPM eighth notes.
//! The 30 ms storage format remains unchanged; this exact score uses absolute
//! 250 ms playback slots, including the preview's 8 ms articulation gap.
pub const PHRASE: [u8; 10] = [41, 34, 34, 41, 34, 34, 41, 34, 42, 34];
pub const NOTE_DURATION_MS: u32 = 250;
pub const GAP_MS: u32 = 8;
pub const REPEATS: usize = 1;
pub const NOTE_COUNT: usize = PHRASE.len();
/// Match the exact frequencies used in the owner-approved synthetic preview.
pub fn preview_pitch_div10(index: u8) -> u16 {
    match index { 41 => 110, 34 => 74, 42 => 118, _ => 0 }
}
pub const STARTUP_TUNE: [(u8, u8); 48] = {
    let mut tune = [(0, 0); 48];
    let mut i = 0;
    while i < NOTE_COUNT {
        tune[i] = (PHRASE[i], 8); // Legacy-compatible score; exact player supplies timing.
        i += 1;
    }
    tune
};
/// A local speaker-only boundary. Implementations must never enable RF.
pub trait LocalTone {
    fn now_ms(&self) -> u32;
    fn note(&mut self, index: u8);
    fn silence(&mut self);
    /// Return true if the boot owner requests cancellation.
    fn wait_ms(&mut self, ms: u32) -> bool;
}
fn wait_until(player: &mut impl LocalTone, deadline: u32) -> bool {
    loop {
        let left = deadline.wrapping_sub(player.now_ms());
        if left == 0 || left >= 0x8000_0000 { return true; }
        if player.wait_ms(left.min(10)) { return false; }
    }
}
/// Absolute slots absorb tone-register overhead instead of slowing the tempo.
pub fn play_once(player: &mut impl LocalTone) -> bool {
    let started = player.now_ms();
    for (i, &pitch) in PHRASE.iter().enumerate() {
        let end = started.wrapping_add((i as u32 + 1) * NOTE_DURATION_MS);
        player.note(pitch);
        let complete = wait_until(player, end.wrapping_sub(GAP_MS));
        player.silence();
        if !complete || !wait_until(player, end) { return false; }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    struct Mock { now: u32, start: u32, notes: std::vec::Vec<(u8,u32)>, mutes: usize, cancel: bool }
    impl LocalTone for Mock {
        fn now_ms(&self)->u32 { self.now }
        fn note(&mut self,pitch:u8) { self.notes.push((pitch,self.now.wrapping_sub(self.start))); self.now=self.now.wrapping_add(6); }
        fn silence(&mut self) { self.mutes+=1; self.now=self.now.wrapping_add(3); }
        fn wait_ms(&mut self,ms:u32)->bool { self.now=self.now.wrapping_add(ms); self.cancel && self.notes.len()>=3 }
    }
    #[test]
    fn approved_pitches_play_once_in_exact_250ms_slots_even_across_clock_wrap() {
        let midi=[85,78,78,85,78,78,85,78,86,78]; // C#6, F#5, D6.
        for i in 0..10 { assert_eq!(STARTUP_TUNE[i],(midi[i]-44,8)); }
        assert_eq!(PHRASE.map(|n|preview_pitch_div10(n)*10),[1100,740,740,1100,740,740,1100,740,1180,740]);
        assert!(STARTUP_TUNE[10..].iter().all(|&n|n==(0,0)));
        for start in [763,u32::MAX-1000] {
            let mut p=Mock{now:start,start,notes:std::vec::Vec::new(),mutes:0,cancel:false};
            assert!(play_once(&mut p)); assert_eq!(p.mutes,10);
            assert_eq!(p.now.wrapping_sub(start),2500);
            for (i,&(pitch,at)) in p.notes.iter().enumerate() { assert_eq!(pitch,PHRASE[i]); assert_eq!(at,i as u32*250); }
        }
        const { assert!(800+2500<crate::boot_fade::TOTAL_MS-100); }
    }
    #[test]
    fn cancellation_silences_the_active_note_and_does_not_start_another() {
        let mut p=Mock{now:0,start:0,notes:std::vec::Vec::new(),mutes:0,cancel:true};
        assert!(!play_once(&mut p)); assert_eq!(p.notes.len(),3); assert_eq!(p.mutes,3);
    }
}
