import struct
import unittest
from general_tx_check import parse_info,device_id,parse_timing
from configure_device_id import patched_settings
from update_pro06_apps import normal_update_idle

class GeneralTests(unittest.TestCase):
    def test_timing_diagnostic_requires_elapsed_time_and_intact_stack_boundary(self):
        data=bytearray(b'TMG1'+bytes([1,1,0,0])+struct.pack('<6I',100,200,100,3000,3144,0x20003800))
        self.assertEqual(parse_timing(data)['legacy_loop_ms'],200)
        for offset,value in [(5,0),(16,200),(24,0)]:
            damaged=bytearray(data)
            if offset==5:damaged[offset]=value
            else:struct.pack_into('<I',damaged,offset,value)
            with self.assertRaises(ValueError):parse_timing(damaged)
    def info(self):
        d=bytearray(44);d[:4]=b'TXG1';d[31]=4;d[36]=0;d[37]=255;d[38]=2
        struct.pack_into('<I',d,4,150000000);return d
    def test_general_diagnostic_cannot_be_confused_with_test_kernel_or_active_upgrade(self):
        d=self.info();self.assertEqual(parse_info(d)['development_cutoff_ms'],0)
        self.assertTrue(normal_update_idle(d,b'MIC2\x1f\x01\x00\x01'))
        self.assertFalse(normal_update_idle(d,b'MIC2\x1f\x01\x00\x00'))
        for at,val in [(13,1),(28,1),(29,1)]:
            changed=bytearray(d);changed[at]=val
            self.assertFalse(normal_update_idle(changed,b'MIC2\x1f\x01\x00\x01'))
        for at,val in [(8,1),(14,1),(31,3),(32,1)]:
            changed=bytearray(d);changed[at]=val
            with self.assertRaises(ValueError):parse_info(changed)
    def test_device_id_changes_only_tagged_boot_label_preserving_mic_and_all_controls(self):
        before=bytes(range(168));after=patched_settings(before,'Jake')
        self.assertEqual(after[:40],before[:40]);self.assertEqual(after[56:],before[56:])
        self.assertEqual(device_id(after),'Jake');self.assertEqual(device_id(patched_settings(before,'')),'')
        for name in ['bad name','x'*13,'bad\n','é']:
            with self.assertRaises((ValueError,UnicodeError)):patched_settings(before,name)

if __name__=='__main__':unittest.main()
