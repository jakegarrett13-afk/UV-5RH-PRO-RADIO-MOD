import contextlib
import io
import unittest
from unittest.mock import patch

import stock_backup as backup


class Port:
    baudrate = 115200

    def __init__(self, reply=b"", corrupt_header=False, response_command=b"R"):
        self.reply = reply
        self.sent = []
        self.corrupt_header = corrupt_header
        self.response_command = response_command

    def write(self, data):
        self.sent.append(data)
        if data == backup.INFO:
            self.reply += b"BF-5RH".ljust(16, b"\xff")
        elif len(data) == 4 and data[:1] == b"R":
            header = b"BAD!" if self.corrupt_header else self.response_command + data[1:]
            self.reply += header + bytes([data[1]]) * backup.BLOCK_SIZE
        else:
            self.reply += b"A"
        return len(data)

    def read(self, length):
        data, self.reply = self.reply[:length], self.reply[length:]
        return data

    def flush(self):
        pass

    def reset_input_buffer(self):
        self.reply = b""


class BackupTests(unittest.TestCase):
    def test_upload_erase_and_bootloader_frames_refused_before_io(self):
        port = Port()
        reader = backup.Reader(port)
        for data in (b"W", b"W\x00\x00\x00", b"ERASE", b"\xaa\x03", b"R\xc0\x00\x00"):
            with self.assertRaises(ValueError):
                reader.send(data)
        self.assertEqual(port.sent, [])

    def test_bounds(self):
        for offset in (-1, 1, 49152, 65536):
            with self.assertRaises(ValueError):
                backup.read_frame(offset)

    def test_full_read_session(self):
        port = Port()
        reader = backup.Reader(port)
        with contextlib.redirect_stdout(io.StringIO()):
            model = reader.connect()
            image = reader.download()
        self.assertEqual(backup.decode_string(model), "BF-5RH")
        self.assertEqual(len(image), 49152)
        self.assertEqual(image[4096:8192], b"\x10" * 4096)
        self.assertEqual(port.sent[-1], backup.END)
        self.assertEqual(len([x for x in port.sent if len(x) == 4 and x[:1] == b"R"]), 12)
        self.assertNotIn(b"W", port.sent)

    def test_bad_header_rejected(self):
        port = Port(corrupt_header=True)
        with self.assertRaisesRegex(RuntimeError, "Unexpected block header"):
            backup.Reader(port).download()
        self.assertEqual(len(port.sent), 1)

    def test_live_radio_w_response_is_receive_only(self):
        port = Port(response_command=b"W")
        with contextlib.redirect_stdout(io.StringIO()):
            image = backup.Reader(port).download()
        self.assertEqual(len(image), 49152)
        self.assertTrue(all(not frame.startswith(b"W") for frame in port.sent))

    def test_short_response_rejected(self):
        port = Port(b"ab")
        with patch.object(backup.time, "monotonic", side_effect=[0, 0, 7]):
            with self.assertRaisesRegex(RuntimeError, "Short response"):
                backup.Reader(port).receive(3)

    def test_refused_ack(self):
        with self.assertRaisesRegex(RuntimeError, "refused"):
            backup.Reader(Port(b"N")).ack()

    def test_metadata_and_length(self):
        image = bytearray(b"\xff" * backup.IMAGE_SIZE)
        image[0x50:0x58] = b"v1_0_09\xff"
        self.assertEqual(backup.describe(image)["firmware_version"], "v1_0_09")
        self.assertFalse(backup.describe(image)["contains_executable_firmware"])
        with self.assertRaises(ValueError):
            backup.describe(image[:-1])


if __name__ == "__main__":
    unittest.main()
