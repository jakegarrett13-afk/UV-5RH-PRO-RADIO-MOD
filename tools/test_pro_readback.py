import json
from pathlib import Path
import struct
import unittest

import pro_readback as pro
import build_radio


class Port:
    def __init__(self, data=b""):
        self.data = data
        self.sent = []

    def read(self, count):
        result, self.data = self.data[:count], self.data[count:]
        return result

    def write(self, data):
        self.sent.append(data)


def reply(cmd, addr, data):
    body = struct.pack(">BHH", cmd, addr, len(data)) + data
    return b"\xa6" + body + struct.pack(">H", pro.crc16(body))


class ReadbackTests(unittest.TestCase):
    def test_display_timing_is_read_only_and_fixed_selection(self):
        self.assertEqual(pro.frame(0x56)[1], 0x56)
        with self.assertRaises(ValueError):
            pro.frame(0x56, 1)

    def test_optional_battery_status_and_failed_sensor(self):
        data = bytearray(32)
        data[:4] = b"PRO2"
        reader = lambda raw: pro.Reader(Port(reply(0x49, 0, raw))).status()
        self.assertIsNone(reader(data)["battery_raw"])
        data[27] = 1
        struct.pack_into("<H", data, 28, 2000)
        data[30:32] = bytes([3, 1])
        self.assertEqual(reader(data)["battery_raw"], 2000)
        self.assertEqual(reader(data)["battery_bars"], 3)
        data[28:32] = bytes([255, 255, 255, 0])
        self.assertIsNone(reader(data)["battery_raw"])
        self.assertIsNone(reader(data)["battery_bars"])

    def test_original_html_read_frames_match(self):
        fixture = json.loads((Path(__file__).resolve().parent.parent / "research/programmer_wire_fixtures.json").read_text())
        for case in fixture["fixtures"]:
            if case["command"] in pro.ALLOWED and not case["data"]:
                self.assertEqual(pro.frame(case["command"], case["address"]), bytes(case["wire"]))

    def test_upload_and_erase_commands_refused(self):
        for cmd in [0x57, 0x6c, 0x41, 0x61, 0x53, 0x4d, 0x06, 0xff, -1]:
            with self.assertRaises(ValueError):
                pro.frame(cmd)
        for addr in [-1, 65536]:
            with self.assertRaises(ValueError):
                pro.frame(0x64, addr)

    def test_physical_read_address_units(self):
        port = Port(reply(0x64, 2, bytes(range(256)) * 2))
        self.assertEqual(pro.Reader(port).read_range(1024, 512), bytes(range(256)) * 2)
        self.assertEqual(port.sent, [pro.frame(0x64, 2)])

    def test_corrupt_truncated_wrong_address_and_oversized_replies(self):
        cases = [reply(0x64, 0, b"x")[:-1], reply(0x64, 1, b"x"),
                 reply(0x64, 0, b"x")[:-2] + b"\0\0", reply(0x64, 0, b"x" * 513)]
        for case in cases:
            with self.assertRaises(RuntimeError):
                pro.response(Port(case), 0x64, 0)

    def test_raw_bounds_rejected_before_io(self):
        for start, size in [(-1, 512), (1, 512), (0, 0), (0, 513), (0x1000000, 512)]:
            port = Port()
            with self.assertRaises(ValueError):
                pro.Reader(port).read_range(start, size)
            self.assertEqual(port.sent, [])

    def test_floating_flash_is_not_a_valid_jedec_identity(self):
        data = bytearray(32)
        data[:4] = b"PRO2"
        data[4:7] = b"\xff\xff\xff"
        status = pro.Reader(Port(reply(0x49, 0, data))).status()
        self.assertFalse(status["jedec_valid"])
        self.assertIsNone(status["flash_capacity"])

    def test_v2_container_roundtrip_and_limits(self):
        header = bytearray(80)
        header[:7] = b"BaoFeng"
        header[16:22] = b"BF_5RH"
        header[48:56] = b"V2.0.0.0"
        payload = b"abc" * 1000
        package = build_radio.package_binary(payload, header)
        self.assertEqual(struct.unpack_from(">I", package, 64)[0], 4096)
        decoded = bytes(b ^ 0xc8 for b in package[80:])
        self.assertEqual(decoded[:len(payload)], payload)
        self.assertEqual(decoded[len(payload):], b"\xff" * (4096 - len(payload)))
        for bad in [b"", bytes(build_radio.FLASH_LIMIT + 1)]:
            with self.assertRaises(ValueError):
                build_radio.package_binary(bad, header)


if __name__ == "__main__":
    unittest.main()
