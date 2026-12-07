import struct
import unittest
from unittest.mock import Mock, patch

import pro_readback
from verify_pro_ptt_calibration import parse_profile, parse_ptt, connect_diagnostic


class PttCalibrationTests(unittest.TestCase):
    @patch("verify_pro_ptt_calibration.time.sleep")
    def test_connection_retry_preserves_latch_by_not_sending_reset(self, sleep):
        reader = Mock()
        reader.connect.side_effect = [RuntimeError("timeout"), None]
        self.assertEqual(connect_diagnostic(reader), 2)
        reader.request.assert_not_called()
        reader.connect.side_effect = RuntimeError("timeout")
        with self.assertRaises(RuntimeError):
            connect_diagnostic(reader)
        reader.request.assert_not_called()

    def test_profile_word_order_matches_stock_reference_values(self):
        data = bytearray(32)
        data[:4] = b"CAL1"
        struct.pack_into("<I", data, 4, 150000000)
        data[8:12] = bytes([111, 170, 234, 1])
        struct.pack_into("<HHH", data, 12, 0x6fa0, 0xaaa0, 0xeabf)
        data[18:20] = bytes([0x3f, 1])
        data[31] = 1
        profile = parse_profile(data)
        self.assertEqual(profile["frequency_hz"], 150000000)
        self.assertEqual(profile["words"], [0x6fa0, 0xaaa0, 0xeabf])
        data[19] = 0
        with self.assertRaises(ValueError):
            parse_profile(data)

    def test_ptt_snapshot_duration_and_truncated_replies(self):
        data = bytes([1, 0, 0, 1]) + struct.pack("<HI", 1, 700)
        self.assertEqual(parse_ptt(data), {"raw_pressed": False, "qualified_pressed": False,
                                         "release_seen": True, "press_count": 1,
                                         "last_duration_ms": 700})
        for invalid in (b"", data[:-1], bytes(10)):
            with self.assertRaises(ValueError):
                parse_ptt(invalid)

    def test_new_commands_have_no_payload_and_bounded_selections(self):
        self.assertEqual(len(pro_readback.frame(0x4b,4)),8) # Read-only timing/stack self-check.
        for command in (0x51, 0x4b):
            self.assertEqual(len(pro_readback.frame(command, 2)), 8)
            with self.assertRaises(ValueError):
                pro_readback.frame(command, 8 if command == 0x4b else 3)


if __name__ == "__main__":
    unittest.main()
