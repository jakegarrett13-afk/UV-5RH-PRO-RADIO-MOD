mod fixtures;

use pro_programming_core::frame::{FeedResult, FrameReader, MAX_DATA};
use pro_programming_core::{
    crc16_xmodem, encode_checked, EncodeError, HandshakeDetector, HANDSHAKE,
};

#[test]
fn encoding_matches_actual_plus_html_for_every_golden_frame() {
    for case in fixtures::CASES {
        let mut output = [0; MAX_DATA + 8];
        let len = encode_checked(&mut output, case.command, case.address, case.data).unwrap();
        assert_eq!(&output[..len], case.wire, "{}", case.name);
    }
}

#[test]
fn decoding_frames_from_actual_plus_programmer() {
    let mut reader = FrameReader::new();
    for case in fixtures::CASES {
        let mut received = 0;
        for &byte in case.wire {
            match reader.feed(byte) {
                FeedResult::Frame(frame) => {
                    received += 1;
                    assert_eq!(frame.cmd, case.command, "{}", case.name);
                    assert_eq!(frame.addr, case.address);
                    assert_eq!(&frame.data[..frame.len], case.data);
                }
                FeedResult::CrcError { .. } => panic!("golden frame rejected: {}", case.name),
                FeedResult::Pending => {}
            }
        }
        assert_eq!(received, 1);
    }
}

#[test]
fn corrupted_frame_is_rejected_before_dispatch() {
    let case = &fixtures::CASES[2];
    let mut bytes = case.wire.to_vec();
    bytes[6] ^= 1;
    let mut reader = FrameReader::new();
    let mut errors = 0;
    for byte in bytes {
        match reader.feed(byte) {
            FeedResult::Frame(_) => panic!("corrupted write accepted"),
            FeedResult::CrcError { addr } => {
                assert_eq!(addr, case.address);
                errors += 1;
            }
            FeedResult::Pending => {}
        }
    }
    assert_eq!(errors, 1);
}

#[test]
fn oversized_header_is_dropped_then_reader_recovers() {
    let mut reader = FrameReader::new();
    for byte in [0xa6, 0x57, 0, 0, 2, 1] {
        assert!(matches!(reader.feed(byte), FeedResult::Pending));
    }
    let mut frames = 0;
    for &byte in fixtures::CASES[0].wire {
        if matches!(reader.feed(byte), FeedResult::Frame(_)) {
            frames += 1;
        }
    }
    assert_eq!(frames, 1);
}

#[test]
fn handshake_matches_existing_app_and_resynchronizes() {
    let mut detector = HandshakeDetector::new();
    for byte in b"noisePROGRAMxP" {
        assert!(!detector.feed(*byte));
    }
    for (index, &byte) in HANDSHAKE.iter().enumerate() {
        assert_eq!(detector.feed(byte), index == HANDSHAKE.len() - 1);
    }
    for byte in b"PROGRAM\x00" {
        assert!(!detector.feed(*byte));
    }
}

#[test]
fn crc_matches_xmodem_reference_and_checked_encoder_enforces_buffers() {
    assert_eq!(crc16_xmodem(b"123456789"), 0x31c3);
    assert_eq!(
        encode_checked(&mut [0; 7], 0x52, 0, &[]),
        Err(EncodeError::OutputTooSmall)
    );
    assert_eq!(
        encode_checked(&mut [0; 521], 0x57, 0, &[0; 513]),
        Err(EncodeError::PayloadTooLarge)
    );
}
