"""Install an explicitly authorized PRO test package. Requires its exact SHA.

The reviewed public updater checks V2 loader identity before erasing the
application. This tool does not bypass validation or control power/buttons.
"""
import argparse
import datetime
import hashlib
import importlib.util
import json
import logging
from pathlib import Path
import shutil
import struct

ROOT = Path(__file__).resolve().parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", choices=["0.2", "0.2.1", "0.2.2", "0.3", "0.3.1", "0.4", "0.5", "0.5.1", "0.6", "0.6.1", "0.6.2", "0.6.3", "0.7", "0.7.1", "0.7.2", "0.8", "0.9", "0.9.1", "0.10", "0.10.1", "0.11", "0.12", "0.12.1", "0.12.2", "0.13", "0.13.1", "0.14", "0.14.1", "0.14.2", "0.14.3", "0.14.4", "0.14.5", "0.14.6"])
    parser.add_argument("--expected-sha256", required=True)
    parser.add_argument("--port", default="COM5")
    parser.add_argument("--prebuilt", action="store_true",
                        help="Flash the published package as-is: its SHA-256 is still checked, "
                             "but the working source need not match (e.g. older releases)")
    args = parser.parse_args()
    out = ROOT / f"artifacts/radio-{args.version}"
    manifest = json.loads((out / "manifest.json").read_text())
    package = out / manifest["package"]
    data = package.read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    if digest != args.expected_sha256 or digest != manifest["package_sha256"]:
        raise ValueError("Package differs from the selected, reviewed build")
    if data[48:56] != b"V2.0.0.0" or len(data) != 80 + struct.unpack_from(">I", data, 64)[0]:
        raise ValueError("Wrong loader family or container length")
    for path, expected in ({} if args.prebuilt else manifest["source_sha256"]).items():
        source = ROOT / path
        if not source.exists() or hashlib.sha256(source.read_bytes()).hexdigest() != expected:
            raise ValueError(f"Working source differs from this build: {path} (use --prebuilt to flash the published package)")
    spec = importlib.util.spec_from_file_location("reviewed_pro_updater", ROOT / "tools/vendor/fw_updater.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    receipts = out / "flash_receipts"
    receipts.mkdir(exist_ok=True)
    receipt = {"timestamp_utc": datetime.datetime.now(datetime.timezone.utc).isoformat(), "port": args.port,
               "package": str(package), "sha256": digest, "updater_reported_success": False,
               "verification": "Loader block acknowledgments and final checksum; not an independent executable readback"}
    try:
        receipt["updater_reported_success"] = module.updater(args.port, 115200, str(package), verbose=False, force=False)
        if receipt["updater_reported_success"]:
            manifest["installed"] = True
            manifest["hardware_validated"] = False
            manifest["installation_verification"] = "V2 loader acknowledged all blocks and final checksum; normal startup validation pending"
            (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    finally:
        logging.shutdown()
        (receipts / f"{stamp}.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
        if (ROOT / "fw_update.log").exists():
            shutil.copy2(ROOT / "fw_update.log", receipts / f"{stamp}.log")
    print("\nFLASH_RESULT " + json.dumps(receipt))
    if not receipt["updater_reported_success"]:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
