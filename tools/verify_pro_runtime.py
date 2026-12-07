"""Read-only checks of commissioned PRO channels/apps and ongoing GPS reception."""
import argparse
import hashlib
import json
from pathlib import Path
import time

import serial

from pro_readback import Reader

ROOT = Path(__file__).resolve().parent.parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", required=True)
    parser.add_argument("--port", default="COM5")
    args = parser.parse_args()
    artifact = ROOT / "artifacts" / args.kernel
    if not (artifact / "manifest.json").is_file():
        raise ValueError("Unknown built kernel")
    migration = ROOT / "artifacts/radio-0.3-migration"
    apps = ROOT / "artifacts" / f"{args.kernel}-apps"
    if not (apps / "manifest.json").is_file():
        apps = ROOT / "artifacts/radio-0.3-apps"
    manifest = json.loads((apps / "manifest.json").read_text())
    report = {"success": False, "read_only": True, "port": args.port,
              "kernel_artifact": args.kernel, "apps": []}
    try:
        with serial.Serial(args.port, 115200, timeout=10, write_timeout=5) as port:
            reader = Reader(port)
            reader.connect()
            try:
                report["before"] = status = reader.status()
                print(json.dumps(status), flush=True)
                if (status["storage_protocol"] != 3 or status["nor_read_only"]
                        or status["jedec_id"] != "c46015" or not status["tx_inhibited"]):
                    raise RuntimeError("Expected commissioned PRO3 hardware-test storage")
                expected = (migration / "channels.bin").read_bytes()
                corrected = ROOT / "artifacts/channel-power-correction"
                if (corrected / "application_report.json").is_file():
                    correction = json.loads((corrected / "application_report.json").read_text())
                    if correction.get("success"):
                        corrected_data = (corrected / "after.bin").read_bytes()
                        if hashlib.sha256(corrected_data).hexdigest() != correction["channel_image_sha256"]:
                            raise RuntimeError("Corrected channel reference hash differs")
                        expected = corrected_data[:len(expected)]
                channels = b"".join(reader.request(0x44, offset // 64)
                                    for offset in range(0, 32768, 64))[:len(expected)]
                if channels != expected:
                    raise RuntimeError("Saved channels differ from migration copy")
                report["channels_sha256"] = hashlib.sha256(channels).hexdigest()
                settings = reader.request(0x52, 0x9000)
                report["settings_match_migration"] = settings == (migration / "settings.bin").read_bytes()
                (artifact / "runtime_settings.bin").write_bytes(settings)
                print("Logical channel table verified; settings read back", flush=True)
                for app in manifest["apps"]:
                    size = (app["bytes"] + 511) // 512 * 512
                    data = reader.read_range(0x1a0000 + app["slot"] * 32768, size)[:app["bytes"]]
                    digest = hashlib.sha256(data).hexdigest()
                    if digest != app["sha256"]:
                        raise RuntimeError(f"Installed app differs: {app['title']}")
                    report["apps"].append({"title": app["title"], "sha256": digest})
                    print(f"Verified {app['title']}", flush=True)
                start = reader.status()
                samples = [start]
                deadline = time.monotonic() + 30
                while time.monotonic() < deadline:
                    time.sleep(1)
                    samples.append(reader.status())
                report["gps_observation"] = {
                    "seconds": 30,
                    "received_bytes": (samples[-1]["gps_bytes"] - start["gps_bytes"]) & 0xffffffff,
                    "new_errors": (samples[-1]["gps_errors"] - start["gps_errors"]) & 0xffffffff,
                    "all_samples_have_fix": all(s["gps_fix"] for s in samples),
                    "samples": samples,
                }
                report["after"] = samples[-1]
                report["success"] = True
            finally:
                reader.request(0x45)
    finally:
        (artifact / "runtime_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps({k: v for k, v in report.items() if k != "gps_observation"}, indent=2))
    print(json.dumps({k: v for k, v in report["gps_observation"].items() if k != "samples"}))


if __name__ == "__main__":
    main()
