import struct
import tempfile
from pathlib import Path
import unittest
from unittest.mock import patch

import manual_tx_test as manual
import update_pro06_apps as apps
import pro_readback as pro


class ManualTxTests(unittest.TestCase):
    def test_mic_override_is_bounded_and_distinct_from_read_only_access(self):
        frame = manual.arm_frame(462650000,16)
        self.assertEqual(frame[6:-2], b"PRO6-MANUAL-LOW"+struct.pack("<I",462650000)+b"\x10")
        self.assertEqual(int.from_bytes(frame[-2:],"big"),pro.crc16(frame[1:-2]))
        for step in (-1,32,255):
            with self.assertRaises(ValueError): manual.arm_frame(462650000,step)
        self.assertEqual(manual.parse_gain(b"MIC1\x10\x01\x00\x00"),{"mic_step":16,"wide_fm":True})
        with self.assertRaises(ValueError): manual.parse_gain(b"MIC1\x20\x01\x00\x00")
        self.assertEqual(pro.frame(0x54,1)[1],0x54)
        with self.assertRaises(ValueError): pro.frame(0x54,3)

    def info(self):
        data = bytearray(36)
        data[:4] = b"TXL1"
        struct.pack_into("<II", data, 4, 462650000, 3000)
        data[14] = 1
        data[31] = 1
        struct.pack_into("<I", data, 32, 60000)
        return data

    def test_arming_is_separate_from_read_only_commands_and_has_exact_token(self):
        frame = manual.arm_frame(462650000)
        self.assertEqual(frame[1], 0x4d)
        self.assertEqual(frame[6:-2], b"PRO6-MANUAL-LOW" + struct.pack("<I", 462650000))
        self.assertEqual(int.from_bytes(frame[-2:], "big"), pro.crc16(frame[1:-2]))
        with self.assertRaises(ValueError):
            manual.arm_frame(462725000)
        with self.assertRaises(ValueError):
            pro.frame(0x4d)

    def test_other_frequencies_limits_or_general_tx_enable_are_rejected(self):
        self.assertFalse(manual.parse_info(self.info())["active"])
        for offset, value in [(4, 462725000), (8, 10000), (32, 120000)]:
            data = self.info()
            struct.pack_into("<I", data, offset, value)
            with self.assertRaises(ValueError):
                manual.parse_info(data)
        data = self.info()
        data[14] = 0
        with self.assertRaises(ValueError):
            manual.parse_info(data)

    def test_app_resume_accepts_only_exact_saved_backup(self):
        before, after = b"original", b"new"
        self.assertTrue(apps.recognizable_slot(before, before, after, None))
        self.assertFalse(apps.recognizable_slot(b"unknown", before, after, None))
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "slot.bin"
            path.write_bytes(before)
            entry = {"phase": "writing", "before_sha256": apps.digest(before), "backup": str(path)}
            self.assertTrue(apps.recognizable_slot(b"partial", before, after, entry))
            path.write_bytes(b"damaged")
            self.assertFalse(apps.recognizable_slot(b"partial", before, after, entry))

    def test_uninstalled_kernel_refuses_app_writes_before_opening_port(self):
        with patch("serial.Serial") as port:
            with self.assertRaises(ValueError):
                apps.apply("wrong", "COM5")
            port.assert_not_called()


if __name__ == "__main__":
    unittest.main()
