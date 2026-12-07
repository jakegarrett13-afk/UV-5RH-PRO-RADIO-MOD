import struct
import unittest
import zlib
from commission_new_radio import make_token, profile_settings, validate_status, unit_folder


class NewRadioTests(unittest.TestCase):
    def test_token_binds_this_units_first64k_and_requires_full_backup(self):
        data=bytearray(0x200000)
        a=make_token(data)
        self.assertEqual(a[:15],b'PRO3-INITIALIZE')
        self.assertEqual(struct.unpack('<I',a[15:])[0],zlib.crc32(data[:65536]))
        data[0xc000]=17
        self.assertNotEqual(make_token(data),a)
        with self.assertRaises(ValueError):make_token(data[:65536])

    def test_new_unit_profile_preserves_preferences_but_clears_saved_location_and_band(self):
        template=bytes(range(168))
        tune=bytes(v for n in (41,34,34,41,34,34,41,34,42,34) for v in (n,8))+bytes(76)
        inhibited,desired=profile_settings(template,tune)
        self.assertEqual(inhibited[3],1)
        self.assertEqual(desired[3],0)
        self.assertEqual(desired[32:40],struct.pack('<ii',0x7fffffff,0x7fffffff))
        self.assertEqual(desired[56:66],bytes(10))
        self.assertEqual(desired[72:],tune)
        for i in (0,1,9,10,23,25,29,66,67,70,71):
            self.assertEqual(desired[i],template[i])

    def test_new_unit_gets_its_own_device_id_not_the_templates(self):
        from configure_device_id import patched_settings
        template=patched_settings(bytes(range(168)),'Jake')
        tune=bytes(v for n in (41,34,34,41,34,34,41,34,42,34) for v in (n,8))+bytes(76)
        for args,expected in (((),b'UV-5RH'),(('K7ABC',),b'K7ABC')):
            inhibited,desired=profile_settings(template,tune,*args)
            for s in (inhibited,desired):
                self.assertEqual(s[40:56],b'ID\x01'+bytes([len(expected)])+expected.ljust(12,b'\0'))
        with self.assertRaises(ValueError):profile_settings(template,tune,'HAS SPACE')

    def test_wrong_hardware_or_committed_unit_cannot_be_initialized(self):
        s={'jedec_id':'c46015','cpuid':'0x412fc230','rf_chip_id':'0x4829',
           'storage_protocol':3,'flash_responding':True,'flash_capacity':0x200000,
           'nor_read_only':True,'tx_inhibited':True}
        validate_status(s)
        for k,v in [('jedec_id','ffffff'),('cpuid','unknown'),('rf_chip_id','0x4819'),
                    ('nor_read_only',False),('tx_inhibited',False),('flash_capacity',0x100000)]:
            with self.subTest(field=k),self.assertRaises(ValueError):validate_status({**s,k:v})

    def test_unit_paths_cannot_escape_project(self):
        for name in ('..','../radio','x/y','x\\y','C:\\temp',''):
            with self.assertRaises(ValueError):unit_folder(name)


if __name__=='__main__':unittest.main()
