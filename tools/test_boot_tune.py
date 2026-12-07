import unittest
from configure_boot_tune import boot_payload


class BootTuneTest(unittest.TestCase):
    def tune(self):
        return bytes(v for note in (41,34,34,41,34,34,41,34,42,34) for v in (note,8))+bytes(76)

    def test_supplied_sequence_and_all_other_settings_are_preserved(self):
        original = bytes(range(168))
        result = boot_payload(original, self.tune())
        self.assertEqual(result[30:32], b'\x02\x01')
        self.assertEqual(result[72:], self.tune())
        for i in range(168):
            if i not in (30,31) and i < 72:
                self.assertEqual(result[i], original[i])
        self.assertEqual(boot_payload(result, self.tune()), result)

    def test_wrong_tune_or_record_length_is_rejected(self):
        with self.assertRaises(ValueError):
            boot_payload(bytes(168), bytes(96))
        with self.assertRaises(ValueError):
            boot_payload(bytes(167), self.tune())

    def test_old_kernel_keeps_its_original_approved_tune(self):
        old = bytes(v for note in (29,34,34,29,34,34,29,34,30,34)*2 for v in (note,3))+bytes(56)
        self.assertEqual(boot_payload(bytes(168),old,'0.14')[72:],old)
        with self.assertRaises(ValueError):
            boot_payload(bytes(168),self.tune(),'0.14')


if __name__ == '__main__':
    unittest.main()
