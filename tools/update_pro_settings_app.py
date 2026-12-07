"""Prepare/apply the bounded SETTINGS-slot update for PRO0.4; no storage reset."""
import argparse
import datetime
import hashlib
import json
from pathlib import Path

from commission_pro import Writer

ROOT = Path(__file__).resolve().parent.parent
OLD = ROOT / "artifacts/radio-0.3-apps"
NEW = ROOT / "artifacts/radio-0.4-apps"
PLAN = NEW / "settings_update_plan.json"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def inputs():
    old = json.loads((OLD / "manifest.json").read_text())
    new = json.loads((NEW / "manifest.json").read_text())
    kernel = json.loads((ROOT / "artifacts/radio-0.4/manifest.json").read_text())
    if (old["arena_origin"] != new["arena_origin"] or old["abi_hash"] != new["abi_hash"]
            or new["kernel_sha256"] != kernel["binary_sha256"]
            or len(old["apps"]) != 9 or len(new["apps"]) != 9):
        raise ValueError("Kernel/overlay compatibility check failed")
    for a, b in zip(old["apps"], new["apps"]):
        if a["slot"] != b["slot"] or a["file"] != b["file"]:
            raise ValueError("Slot layout changed")
        if digest((OLD / a["file"]).read_bytes()) != a["sha256"] or digest((NEW / b["file"]).read_bytes()) != b["sha256"]:
            raise ValueError("App asset differs from its manifest")
        if a["slot"] != 0 and a["sha256"] != b["sha256"]:
            raise ValueError("Only SETTINGS slot0 is allowed to change")
    before, after = old["apps"][0], new["apps"][0]
    if before["slot"] != 0 or after["slot"] != 0 or after["bytes"] > 32768:
        raise ValueError("Expected bounded slot0 SETTINGS update")
    return before, after, kernel


def prepare():
    before, after, kernel = inputs()
    plan = {"slot": 0, "physical_range": [0x1a0000, 0x1a8000],
            "before": before, "after": after,
            "kernel_package_sha256": kernel["package_sha256"],
            "writes_factory_data": False, "resets_custom_storage": False}
    data = (json.dumps(plan, indent=2) + "\n").encode()
    PLAN.write_bytes(data)
    print(json.dumps({"plan": str(PLAN), "sha256": digest(data), "prepared_only": True}))


def apply(expected_hash, port_name):
    import serial
    before, after, kernel = inputs()
    data = PLAN.read_bytes()
    plan = json.loads(data)
    if (digest(data) != expected_hash or plan["before"] != before or plan["after"] != after
            or plan["kernel_package_sha256"] != kernel["package_sha256"] or not kernel["installed"]):
        raise ValueError("Selected plan/kernel does not match installed build/assets")
    package = (NEW / after["file"]).read_bytes()
    expected_slot = package.ljust(32768, b"\xff")
    report = {"success": False, "plan_sha256": expected_hash, "port": port_name, "slot": 0}
    try:
        with serial.Serial(port_name, 115200, timeout=10, write_timeout=5) as port:
            writer = Writer(port)
            writer.connect()
            try:
                status = writer.status()
                report["before"] = status
                if status["storage_protocol"] != 3 or status["nor_read_only"] or status["jedec_id"] != "c46015" or not status["tx_inhibited"]:
                    raise RuntimeError("Expected commissioned PRO3 hardware-test storage")
                original = writer.read_range(0x1a0000, 32768)
                if original == expected_slot:
                    report["already_installed"] = True
                else:
                    if original != (OLD / before["file"]).read_bytes().ljust(32768, b"\xff"):
                        raise RuntimeError("Existing SETTINGS differs; refusing to replace unknown app")
                    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
                    backup = NEW / f"settings_slot_before_{stamp}.bin"
                    backup.write_bytes(original)
                    if digest(backup.read_bytes()) != digest(original):
                        raise RuntimeError("Local backup verification failed")
                    report["backup"] = str(backup)
                    writer.mutate(0x41, 0)
                    padded = package + b"\xff" * (-len(package) % 512)
                    for offset in range(0, len(padded), 512):
                        writer.mutate(0x61, offset, padded[offset:offset + 512])
                    if writer.read_range(0x1a0000, 32768) != expected_slot:
                        raise RuntimeError("SETTINGS slot readback differs")
                report["after_sha256"] = digest(expected_slot)
            finally:
                writer.request(0x45)
            report["success"] = True
    finally:
        (NEW / "settings_update_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--expected-plan-sha256")
    parser.add_argument("--port", default="COM5")
    args = parser.parse_args()
    if args.apply:
        if not args.expected_plan_sha256:
            parser.error("--apply requires the exact prepared plan SHA256")
        apply(args.expected_plan_sha256, args.port)
    else:
        prepare()
