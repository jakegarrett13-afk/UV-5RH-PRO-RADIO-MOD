import unittest
from set_pro_tail import patched_settings

class TailSettingTests(unittest.TestCase):
    def test_only_tail_byte_can_change_and_all_payload_bytes_are_preserved(self):
        before=bytearray(range(168)); before[1]=1
        after=patched_settings(before,0)
        self.assertEqual([i for i,(a,b) in enumerate(zip(before,after)) if a!=b],[1])
        self.assertEqual(patched_settings(after,0),after)
        self.assertEqual(patched_settings(after,1),before)
        for data,value in [(b"short",0),(bytes([255])*168,0),(before,2)]:
            with self.assertRaises(ValueError): patched_settings(data,value)

if __name__=="__main__": unittest.main()
