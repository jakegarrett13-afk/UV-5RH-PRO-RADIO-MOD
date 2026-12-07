import hashlib
import json
from pathlib import Path
import unittest

import build_radio
from pro_container import V2_HEADER

RELEASE = Path(__file__).resolve().parent.parent / "artifacts/radio-0.14.5"


class ContainerHeaderTest(unittest.TestCase):
    def test_header_fields(self):
        self.assertEqual(V2_HEADER[:7], b"BaoFeng")
        self.assertEqual(V2_HEADER[16:22], b"BF_5RH")
        self.assertEqual(V2_HEADER[48:56], b"V2.0.0.0")

    def test_repackaging_release_binary_is_byte_identical(self):
        manifest = json.loads((RELEASE / "manifest.json").read_text())
        payload = (RELEASE / "UV-5RH_PRO_0.14.5_CHANNEL_MEMORY.bin").read_bytes()
        package = build_radio.package_binary(payload)
        self.assertEqual(package, (RELEASE / manifest["package"]).read_bytes())
        self.assertEqual(hashlib.sha256(package).hexdigest(), manifest["package_sha256"])


if __name__ == "__main__":
    unittest.main()
