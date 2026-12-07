"""Read-only APRS status framing; never connects a radio."""
import struct
import unittest
from general_tx_check import parse_aprs
from pro_readback import frame


def packet():
    out = bytearray(64)
    out[:8] = b'APR1APR1'
    out[9] = 3  # 5 minute interval at config byte 5.
    out[14:23] = b'UV5RH-1  '
    out[26] = 2  # 300 ms TX delay.
    struct.pack_into('<6I', out, 36, 0, 0xffffffff, 0, 0, 0, 64_000_000)
    return out


class AprsStatusTest(unittest.TestCase):
    def test_fixed_read_only_aprs_selector_is_allowed(self):
        self.assertEqual(frame(0x4b,7)[1:6],b'K\x00\x07\x00\x00')
        with self.assertRaises(ValueError):
            frame(0x4b,8)
    def test_default_is_off_with_separate_station_id(self):
        result = parse_aprs(packet())
        self.assertFalse(result['beacons_enabled'])
        self.assertEqual(result['device_id'], 'UV5RH-1')
        self.assertEqual(result['interval_seconds'], 300)
        self.assertEqual(result['tx_delay_ms'], 300)
        self.assertIsNone(result['last_sent_uptime_ms'])

    def test_transmit_report_and_cycle_units(self):
        data = packet()
        data[8] = 1
        struct.pack_into('<I', data, 10, 144_390_000)
        struct.pack_into('<6I', data, 36, 2, 5000, 144_390_000, 800, 640, 64_000_000)
        result = parse_aprs(data)
        self.assertTrue(result['beacons_enabled'])
        self.assertEqual(result['report_frequency_hz'], 144_390_000)
        self.assertEqual(result['packets_sent'], 2)
        self.assertEqual(result['max_symbol_late_us'], 10)

    def test_separate_callsign_and_legacy_compatibility(self):
        legacy = parse_aprs(packet())
        self.assertEqual(legacy['callsign'], '')
        self.assertEqual(legacy['source_id'], 'UV5RH-1')
        data = packet()
        data[4:8] = b'APR2'
        data[27:36] = b'K7ABC-7  '
        result = parse_aprs(data)
        self.assertEqual(result['callsign'], 'K7ABC-7')
        self.assertEqual(result['source_id'], 'K7ABC-7')
        self.assertEqual(result['device_id'], 'UV5RH-1')
        data[27:36] = b'ABC-16   '
        with self.assertRaises(ValueError):
            parse_aprs(data)

    def test_bad_version_bounds_and_truncation(self):
        for index, value in ((0, 0), (4, 0), (8, 2), (9, 5), (23, 4), (24, 3),
                             (25, 3), (26, 4), (27, 1), (60, 2), (61, 2), (63, 1)):
            data = packet()
            data[index] = value
            with self.subTest(index=index), self.assertRaises(ValueError):
                parse_aprs(data)
        with self.assertRaises(ValueError):
            parse_aprs(packet()[:-1])


if __name__ == '__main__':
    unittest.main()
