import struct
import unittest
from set_pro_power import patched_vfo
from low_ptt_check import parse_info

class PowerTests(unittest.TestCase):
    def vfo(self):
        data=bytearray(range(64))
        for base in (0,32):
            data[base:base+8]=bytes([4,6,2,6,5,0,0,0])
            data[base+14]=0x1f; data[base+16]=1
        return data

    def test_only_requested_side_power_changes_and_stored_order_is_preserved(self):
        for side in (0,1):
            for name,raw in [('low',1),('medium',2),('high',0)]:
                before=self.vfo(); after=patched_vfo(before,side,name)
                self.assertEqual(after[side*32+16],raw)
                expected=bytearray(before); expected[side*32+16]=raw
                self.assertEqual(after,expected)

    def test_other_frequencies_offsets_bad_power_and_bad_records_are_refused(self):
        for offset,value in [(0,5),(1,255),(14,0x20),(16,255)]:
            damaged=self.vfo(); damaged[offset]=value
            with self.assertRaises(ValueError): patched_vfo(damaged,0,'high')
        for data,side,power in [(b'',0,'low'),(self.vfo(),2,'low'),(self.vfo(),0,'turbo')]:
            with self.assertRaises(ValueError): patched_vfo(data,side,power)

    def info(self):
        data=bytearray(44); data[:4]=b'TXN1'
        struct.pack_into('<II',data,4,462650000,3000)
        data[14]=1; data[31]=3; data[36]=1; data[37]=255; data[38]=2
        return data

    def test_power_diagnostic_checks_version_levels_and_current_vs_last(self):
        data=self.info()
        self.assertEqual(parse_info(data)['selected_power'],'medium')
        self.assertIsNone(parse_info(data)['last_power'])
        struct.pack_into('<H',data,16,1); data[37]=2
        parsed=parse_info(data)
        self.assertEqual(parsed['last_power'],'high')
        self.assertEqual(parsed['selected_power'],'medium')
        for offset,value in [(31,2),(36,3),(37,255),(38,3),(39,2),(40,2),(41,1)]:
            damaged=bytearray(data); damaged[offset]=value
            with self.assertRaises(ValueError): parse_info(damaged)

if __name__=='__main__': unittest.main()
