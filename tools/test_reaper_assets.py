import struct
import unittest
from unittest.mock import Mock,patch
import pro_readback as pro
from update_pro011_assets import LogoWriter


class LogoWriteTests(unittest.TestCase):
    def test_rejects_outside_image_and_unaligned_or_short_writes_before_io(self):
        port=Mock();w=LogoWriter(port)
        for offset,size in [(-512,512),(1,512),(40960,512),(65535,512),(0,511),(0,513)]:
            with self.assertRaises(ValueError):w.write_logo_chunk(offset,bytes(size))
        port.write.assert_not_called()

    def test_every_image_chunk_uses_only_bounded_logo_command_with_valid_crc(self):
        port=Mock();w=LogoWriter(port)
        with patch('update_pro011_assets.pro.response',return_value=b''):
            for offset in range(0,40960,512):w.write_logo_chunk(offset,bytes([offset//512])*512)
        self.assertEqual(port.write.call_count,80)
        for index,call in enumerate(port.write.call_args_list):
            frame=call.args[0]
            self.assertEqual(frame[0],0xa6)
            self.assertEqual(struct.unpack('>BHH',frame[1:6]),(0x6c,index*512,512))
            self.assertEqual(frame[6:-2],bytes([index])*512)
            self.assertEqual(int.from_bytes(frame[-2:],'big'),pro.crc16(frame[1:-2]))

    def test_boot_diagnostic_is_read_only_and_bounded(self):
        self.assertEqual(pro.frame(0x4b,5)[1:4],b'K\x00\x05')
        with self.assertRaises(ValueError):pro.frame(0x4b,8)


if __name__=='__main__':unittest.main()
