import struct
import unittest
from low_ptt_check import parse_info,parse_mic,parse_tail
from update_pro07_apps import require_settings_only

class LowPttTests(unittest.TestCase):
    def tail_data(self):
        return b"TAL1"+bytes([1,1,0x45,0])+struct.pack("<II6HI",2,300,0x0471,0x9045,0x8000,0,0,0,3000)

    def test_tail_readbacks_match_tone_factory_gain_and_muting(self):
        parsed=parse_tail(self.tail_data())
        self.assertEqual(parsed["tails_sent"],2)
        self.assertEqual(parsed["last_tail_ms"],300)
        for offset,value in [(16,0),(18,0x9000),(20,0)]:
            data=bytearray(self.tail_data()); struct.pack_into("<H",data,offset,value)
            with self.assertRaises(ValueError): parse_tail(data)

    def test_tail_diagnostic_cannot_extend_the_total_rf_limit(self):
        data=bytearray(self.tail_data()); struct.pack_into("<I",data,28,3300)
        with self.assertRaises(ValueError): parse_tail(data)
        self.assertEqual(__import__("pro_readback").frame(0x54,2)[1],0x54)

    def test_compat_tail_reports_zero_tone_without_claiming_verified_tone(self):
        data=bytearray(self.tail_data())
        data[4]=2; data[7]=12
        struct.pack_into("<H",data,16,0)
        struct.pack_into("<H",data,20,0)
        result=parse_tail(data)
        self.assertFalse(result["tone_readback_verified"])
        self.assertTrue(result["tone_zero_readback"])
        self.assertTrue(result["control_readback_verified"])
        self.assertFalse(result["voice_mute_write_used"])
        for offset,value in [(7,10),(7,4),(7,28),(18,0)]:
            damaged=bytearray(data)
            if offset==7: damaged[offset]=value
            else: struct.pack_into("<H",damaged,offset,value)
            with self.assertRaises(ValueError): parse_tail(damaged)

    def test_compat_tail_accepts_exact_tone_and_preserves_unrelated_mute_bits(self):
        data=bytearray(self.tail_data())
        data[4]=2; data[7]=10
        struct.pack_into("<H",data,20,0x0010)
        self.assertTrue(parse_tail(data)["tone_readback_verified"])
        data[7]=12
        with self.assertRaises(ValueError): parse_tail(data)

    def test_normal_ptt_cannot_be_mistaken_for_one_shot_arming(self):
        data=bytearray(36)
        data[:4]=b"TXN1"
        struct.pack_into("<II",data,4,462650000,3000)
        data[14]=1
        data[31]=2
        self.assertFalse(parse_info(data)["normal_ptt_available"])
        for start,value in [(4,b"TXL1"),(31,b"\x01"),(32,b"\x01")]:
            damaged=bytearray(data)
            damaged[start:start+len(value)]=value
            with self.assertRaises(ValueError): parse_info(damaged)

    def test_normal_mic_default_and_setting_are_checked(self):
        self.assertEqual(parse_mic(b"MIC2\x1f\x01\x00\x01")["mic_step"],31)
        self.assertEqual(parse_mic(b"MIC2\x10\x01\x11\x00")["mic_step"],16)
        with self.assertRaises(ValueError): parse_mic(b"MIC2\x1f\x01\x11\x00")

    def test_app_update_scope_excludes_other_slots(self):
        items=[{"slot":slot,"before":{"sha256":"old"},"after":{"sha256":"new" if slot==0 else "old"}} for slot in range(9)]
        require_settings_only(items)
        items[1]["after"]["sha256"]="changed"
        with self.assertRaises(ValueError): require_settings_only(items)

if __name__ == "__main__": unittest.main()
