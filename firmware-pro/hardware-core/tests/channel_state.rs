use pro_hardware_core::channel_state::{decode, encode, Saver, SideState, SAVE_DELAY_MS};

const A: SideState = SideState { channel_mode: true, number: 0x0123, modulation: 0 };
const B: SideState = SideState { channel_mode: false, number: 7, modulation: 2 };

#[test]
fn layout_matches_previous_record_and_round_trips() {
    // Side A selected: byte-identical to the record previous builds wrote.
    assert_eq!(encode([A, B], 0), [1, 0x23, 0x01, 0, 7, 0, 0, 2]);
    assert_eq!(decode(&encode([A, B], 0)), ([A, B], 0));
    // Side B selected uses only the formerly-zero top bit of byte 6.
    assert_eq!(encode([A, B], 1), [1, 0x23, 0x01, 0, 7, 0, 0x80, 2]);
    assert_eq!(decode(&encode([A, B], 1)), ([A, B], 1));
    let am = SideState { modulation: 1, ..A };
    assert_eq!(decode(&encode([am, B], 1)), ([am, B], 1));
}

#[test]
fn old_records_load_as_side_a() {
    let old = [1, 5, 0, 1, 9, 0, 1, 2];
    let (sides, master) = decode(&old);
    assert_eq!(master, 0);
    assert_eq!(sides[0], SideState { channel_mode: true, number: 5, modulation: 1 });
    assert_eq!(sides[1], SideState { channel_mode: true, number: 9, modulation: 2 });
}

#[test]
fn saves_only_after_state_is_stable() {
    let stored = encode([A, B], 0);
    let mut saver = Saver::new(Some(stored));
    assert_eq!(saver.poll(stored, 0, false), None);
    let one = encode([SideState { number: 1, ..A }, B], 0);
    let two = encode([SideState { number: 2, ..A }, B], 0);
    // Scrolling: each change restarts the delay, so nothing is written.
    assert_eq!(saver.poll(one, 100, false), None);
    assert_eq!(saver.poll(two, 600, false), None);
    assert_eq!(saver.poll(two, 600 + SAVE_DELAY_MS - 1, false), None);
    assert_eq!(saver.poll(two, 600 + SAVE_DELAY_MS, false), Some(two));
    saver.stored(two);
    assert_eq!(saver.poll(two, 10_000, false), None);
    // Returning to the stored state cancels a pending write.
    assert_eq!(saver.poll(one, 11_000, false), None);
    assert_eq!(saver.poll(two, 11_500, false), None);
    assert_eq!(saver.poll(two, 20_000, false), None);
}

#[test]
fn busy_defers_and_unknown_storage_saves() {
    let mut saver = Saver::new(None);
    let state = encode([A, B], 1);
    assert_eq!(saver.poll(state, u32::MAX - 100, true), None);
    // Delay measured across the clock wrap; busy (TX/scan) holds the write.
    assert_eq!(saver.poll(state, SAVE_DELAY_MS, true), None);
    assert_eq!(saver.poll(state, SAVE_DELAY_MS + 1, false), Some(state));
}
