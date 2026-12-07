import struct
import unittest
from clock_check import parse_clock
import pro_readback as pro

class ClockCheckTests(unittest.TestCase):
    def data(self):
        return b"CLK1" + struct.pack("<11I", 0,64000000,32000000,64000000,
            0x1a000000,0x1fffd101,0x03030003,0x19c40a,556,3333,63999)

    def test_bus_clock_and_actual_divisor_mismatches_are_rejected(self):
        self.assertEqual(parse_clock(self.data())["core_hz"],64000000)
        for offset,value in [(12,64000000),(36,69),(40,6667),(44,7999),(32,0x39c40a)]:
            data = bytearray(self.data())
            struct.pack_into("<I",data,offset,value)
            with self.assertRaises(ValueError): parse_clock(data)

    def test_fallback_is_reported_but_never_misidentified_as_fast_clock(self):
        data = b"CLK1" + struct.pack("<11I",4,8000000,8000000,8000000,
            0,0,3,0x4000,69,833,7999)
        self.assertEqual(parse_clock(data)["status"],4)
        self.assertEqual(pro.frame(0x48)[1],0x48)
        with self.assertRaises(ValueError): pro.frame(0x48,1)

if __name__ == "__main__": unittest.main()
