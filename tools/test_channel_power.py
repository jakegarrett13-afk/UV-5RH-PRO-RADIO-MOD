import unittest

import correct_channel_power as correction


class ChannelPowerTests(unittest.TestCase):
    def test_complete_table_changes_only_power_and_preserves_every_other_byte(self):
        before, after, _ = correction.inputs()
        changed = [i for i, (a, b) in enumerate(zip(before, after)) if a != b]
        self.assertEqual(len(changed), 42)
        self.assertTrue(all(i % 32 == 14 for i in changed))
        self.assertEqual(before[4096:], after[4096:])
        self.assertEqual({i // 4096 for i in changed}, {0})

    def test_changed_name_or_bad_index_is_refused(self):
        before, _, backup = correction.inputs()
        damaged = bytearray(before)
        damaged[20] ^= 1
        with self.assertRaises(ValueError):
            correction.corrected_table(damaged, backup, [0])
        with self.assertRaises(ValueError):
            correction.corrected_table(before, backup, [640])
        with self.assertRaises(ValueError):
            correction.corrected_table(before[:-1], backup, [0])


if __name__ == "__main__":
    unittest.main()
