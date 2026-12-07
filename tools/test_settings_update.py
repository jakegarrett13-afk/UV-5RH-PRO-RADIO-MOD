import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import update_pro_settings_app as update


class SettingsUpdateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.old = self.root / "old"
        self.new = self.root / "new"
        kernel = self.root / "artifacts/radio-0.4"
        for folder in (self.old, self.new, kernel):
            folder.mkdir(parents=True)
        (kernel / "manifest.json").write_text(json.dumps({
            "binary_sha256": "kernel", "package_sha256": "package", "installed": False}))
        for folder in (self.old, self.new):
            manifest = {"arena_origin": "0x200006e0", "abi_hash": "hash",
                        "kernel_sha256": "kernel", "apps": []}
            for slot in range(9):
                data = bytes([slot, folder == self.new and slot == 0]) * 54
                filename = f"{slot}.app"
                (folder / filename).write_bytes(data)
                manifest["apps"].append({"slot": slot, "file": filename, "bytes": len(data),
                                         "sha256": update.digest(data)})
            (folder / "manifest.json").write_text(json.dumps(manifest))
        self.patch = patch.multiple(update, ROOT=self.root, OLD=self.old, NEW=self.new,
                                    PLAN=self.new / "plan.json")
        self.patch.start()
        self.addCleanup(self.temp.cleanup)
        self.addCleanup(self.patch.stop)

    def test_plan_is_confined_to_settings_slot(self):
        update.prepare()
        plan = json.loads(update.PLAN.read_text())
        self.assertEqual(plan["slot"], 0)
        self.assertEqual(plan["physical_range"], [0x1a0000, 0x1a8000])
        self.assertFalse(plan["writes_factory_data"])
        self.assertFalse(plan["resets_custom_storage"])

    def test_changes_to_any_other_app_are_refused(self):
        m = json.loads((self.new / "manifest.json").read_text())
        (self.new / "1.app").write_bytes(b"changed")
        m["apps"][1].update(bytes=7, sha256=update.digest(b"changed"))
        (self.new / "manifest.json").write_text(json.dumps(m))
        with self.assertRaisesRegex(ValueError, "Only SETTINGS"):
            update.inputs()

    def test_changed_arena_or_corrupt_asset_is_refused(self):
        m = json.loads((self.new / "manifest.json").read_text())
        m["arena_origin"] = "0x20001000"
        (self.new / "manifest.json").write_text(json.dumps(m))
        with self.assertRaises(ValueError):
            update.inputs()
        m["arena_origin"] = "0x200006e0"
        (self.new / "manifest.json").write_text(json.dumps(m))
        (self.new / "0.app").write_bytes(b"corrupt")
        with self.assertRaises(ValueError):
            update.inputs()

    def test_wrong_plan_or_uninstalled_kernel_never_opens_port(self):
        update.prepare()
        with patch("serial.Serial") as port:
            with self.assertRaises(ValueError):
                update.apply("wrong", "COM5")
            with self.assertRaises(ValueError):
                update.apply(update.digest(update.PLAN.read_bytes()), "COM5")
            port.assert_not_called()


if __name__ == "__main__":
    unittest.main()
