import unittest
from unittest.mock import patch
import bootloader_identify as probe


class Port:
    def __init__(self, reply):
        self.reply = reply
        self.sent = []
    def reset_input_buffer(self): pass
    def flush(self): pass
    def write(self, data):
        self.sent.append(data)
        return len(data)
    def read(self, length):
        # Deliberately fragment the response to exercise partial serial reads.
        value, self.reply = self.reply[:2], self.reply[2:]
        return value


class IdentifyTests(unittest.TestCase):
    def test_both_families_query_only_without_ack_or_erase(self):
        for reply in probe.FAMILIES:
            port = Port(reply)
            result = probe.identify(port)
            self.assertTrue(result['recognized'])
            self.assertEqual(result['family'], probe.FAMILIES[reply])
            self.assertEqual(port.sent, [b'DOWNLOAD'])
            self.assertFalse(result['persistent_writes'])

    def test_unknown_response_is_not_accepted(self):
        port = Port(b'UNKNOWN!')
        result = probe.identify(port)
        self.assertFalse(result['recognized'])
        self.assertIsNone(result['family'])
        self.assertEqual(port.sent, [b'DOWNLOAD'])

    def test_no_response_is_not_accepted(self):
        port = Port(b'')
        with patch.object(probe.time, 'monotonic', side_effect=[0, 0, 4]):
            result = probe.identify(port)
        self.assertFalse(result['recognized'])
        self.assertEqual(result['response_hex'], '')
        self.assertEqual(port.sent, [b'DOWNLOAD'])


if __name__ == '__main__': unittest.main()
