import json
from pathlib import Path
import unittest

import commission_pro as migration
from test_pro_readback import Port, reply


class MigrationTests(unittest.TestCase):
    def record(self):
        raw = bytearray(48)
        raw[:4] = bytes.fromhex("00254914")
        raw[4:8] = raw[:4]
        raw[16] = 6  # High power, wide.
        raw[32:36] = b"TEST"
        return raw

    def test_snapshot_channel_frequency_name_power_and_scan(self):
        raw = self.record()
        result = migration.channel_record(raw, True, True)
        self.assertEqual(result[:8], raw[:8])
        self.assertEqual(result[12], 0x1f)
        self.assertEqual(result[14:16], bytes([0, 4]))
        self.assertEqual(result[20:24], b"TEST")
        self.assertEqual(migration.channel_record(raw, False, True), b"\xff" * 32)

    def test_rx_only_intent_and_zero_tx_simplex(self):
        raw = self.record()
        raw[19] = 0x20
        self.assertEqual(migration.channel_record(raw, True, False)[4:8], b"\xff" * 4)
        raw[19] = 0
        raw[4:8] = bytes(4)
        self.assertEqual(migration.channel_record(raw, True, False)[4:8], raw[:4])

    def test_all_stock_power_levels_map_to_plus_labels(self):
        raw = self.record()
        for stock, plus in [(0, 1), (1, 2), (2, 0), (3, 0)]:
            raw[16] = stock | 4
            self.assertEqual(migration.channel_record(raw, True, False)[14], plus)

    def test_unsupported_or_corrupt_input_refused(self):
        for field, value in [(24, 2), (8, 1), (0, 0xfa), (32, 0x81)]:
            raw = self.record()
            raw[field] = value
            with self.assertRaises(ValueError):
                migration.channel_record(raw, True, True)

    def test_mutations_are_rejected_before_port_io(self):
        port = Port()
        writer = migration.Writer(port)
        cases = [(0x58, 0, b"wrong"), (0x57, -32, bytes(32)),
                 (0x57, 0xb000, bytes(32)), (0x41, 9, b""),
                 (0x61, 32768, bytes(512)), (0x61, 1, bytes(512)),
                 (0x20, 0, b""), (0xc7, 0, b"")]
        for case in cases:
            with self.assertRaises(ValueError):
                writer.mutate(*case)
        self.assertEqual(port.sent, [])

    def test_existing_html_write_frame_is_preserved(self):
        fixtures = json.loads((Path(__file__).resolve().parent.parent / "research/programmer_wire_fixtures.json").read_text())
        count = 0
        for case in fixtures["fixtures"]:
            if case["command"] != 0x57 or len(case["data"]) != 32:
                continue
            port = Port(reply(0x57, case["address"], b""))
            migration.Writer(port).mutate(0x57, case["address"], bytes(case["data"]))
            self.assertEqual(port.sent, [bytes(case["wire"])])
            count += 1
        self.assertGreater(count, 0)

    def test_per_unit_initializer_is_bounded_to_exact_prefix_plus_crc(self):
        import struct
        token=b'PRO3-INITIALIZE'+struct.pack('<I',0x12345678)
        port=Port(reply(0x58,0,b''))
        self.assertEqual(migration.Writer(port).mutate(0x58,data=token),b'')
        self.assertIn(token,port.sent[0])
        for data in (token[:-1],token+b'X',b'X'+token[1:]):
            with self.assertRaises(ValueError):
                migration.Writer(Port()).mutate(0x58,data=data)


if __name__ == "__main__":
    unittest.main()
