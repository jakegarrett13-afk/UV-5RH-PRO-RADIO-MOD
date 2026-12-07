"""Correct only migrated channel-power labels, with full-sector preservation."""
import argparse
import json
from pathlib import Path

from commission_pro import BACKUP, BACKUP_SHA, Writer, channel_record, digest

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "artifacts/channel-power-correction"
MIGRATION = ROOT / "artifacts/radio-0.3-migration"


def corrected_table(before, backup, active):
    if len(before) != 32768 or len(backup) != 2097152:
        raise ValueError("Expected complete channel sector image and original NOR")
    after = bytearray(before)
    for index in active:
        if not 0 <= index < 640:
            raise ValueError("Invalid stock channel index")
        offset = index * 32
        raw = backup[0x80 + index * 48:0x80 + (index + 1) * 48]
        expected = channel_record(raw, True, bool(before[offset + 15] & 4))
        original = before[offset:offset + 32]
        if original[:14] != expected[:14] or original[15:] != expected[15:]:
            raise ValueError("Channel differs beyond its power field")
        after[offset + 14] = expected[14]
    return bytes(after)


def inputs():
    backup = BACKUP.read_bytes()
    old = (MIGRATION / "channels.bin").read_bytes().ljust(32768, b"\xff")
    if digest(backup) != BACKUP_SHA:
        raise ValueError("Original NOR hash differs")
    active = json.loads((MIGRATION / "plan.json").read_text())["active_channel_indices"]
    return old, corrected_table(old, backup, active), backup


def prepare():
    before, after, _ = inputs()
    changed = [i for i, (a, b) in enumerate(zip(before, after)) if a != b]
    if not changed or any(i % 32 != 14 for i in changed):
        raise ValueError("Expected only channel power-byte changes")
    sectors = sorted({i // 4096 for i in changed})
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "before.bin").write_bytes(before)
    (OUT / "after.bin").write_bytes(after)
    plan = {"before_sha256": digest(before), "after_sha256": digest(after),
            "changed_channel_indices": [i // 32 for i in changed], "sectors": sectors,
            "only_record_byte_changed": 14, "stock_to_plus_power": [1, 2, 0, 0],
            "factory_data_writable": False, "tx_enabled": False}
    data = (json.dumps(plan, indent=2) + "\n").encode()
    (OUT / "plan.json").write_bytes(data)
    print(json.dumps({"sha256": digest(data), "changed_channels": len(changed), "sectors": sectors}))


def apply(expected_hash, port_name):
    import serial
    before, after, backup = inputs()
    plan_data = (OUT / "plan.json").read_bytes()
    plan = json.loads(plan_data)
    sectors = sorted({i // 4096 for i, (a, b) in enumerate(zip(before, after)) if a != b})
    if (digest(plan_data) != expected_hash or digest(before) != plan["before_sha256"]
            or digest(after) != plan["after_sha256"] or sectors != plan["sectors"]
            or not sectors or max(sectors) >= 7):
        raise ValueError("Prepared bounded correction plan differs")
    report = {"success": False, "plan_sha256": expected_hash, "port": port_name}
    try:
        with serial.Serial(port_name, 115200, timeout=10, write_timeout=5) as port:
            writer = Writer(port)
            writer.connect()
            try:
                report["status"] = status = writer.status()
                if (status["storage_protocol"] != 3 or status["nor_read_only"]
                        or not status["tx_inhibited"] or status["jedec_id"] != "c46015"):
                    raise RuntimeError("Expected committed TX-inhibited PRO storage")
                actual = writer.read_range(0x190000, 32768)
                saved_settings = writer.request(0x52, 0x9000)
                saved_vfo = writer.request(0x52, 0x8000)
                if actual == after:
                    report["already_applied"] = True
                else:
                    if actual != before:
                        raise RuntimeError("Channels changed since migration; refusing to replace them")
                    if writer.read_range(0xc000, 16384) != backup[0xc000:0x10000]:
                        raise RuntimeError("Factory calibration differs; no writes sent")
                    (OUT / "device_before.bin").write_bytes(actual)
                    if digest((OUT / "device_before.bin").read_bytes()) != digest(actual):
                        raise RuntimeError("Local backup verification failed")
                    for sector in sectors:
                        # CPS erases each touched sector once. Re-send every
                        # nonempty record in it, including unchanged channels.
                        for offset in range(sector * 4096, (sector + 1) * 4096, 32):
                            record = after[offset:offset + 32]
                            if record != b"\xff" * 32:
                                writer.mutate(0x57, offset, record)
                    if writer.read_range(0x190000, 32768) != after:
                        raise RuntimeError("Complete channel-image readback differs")
                if writer.request(0x52, 0x9000) != saved_settings or writer.request(0x52, 0x8000) != saved_vfo:
                    raise RuntimeError("Settings or VFO state changed")
                if writer.read_range(0xc000, 16384) != backup[0xc000:0x10000]:
                    raise RuntimeError("Factory calibration differs after correction")
                report["channel_image_sha256"] = digest(after)
                report["factory_calibration_settings_and_vfo_unchanged"] = True
            finally:
                writer.request(0x45)
            report["success"] = True
    finally:
        (OUT / "application_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--expected-plan-sha256")
    parser.add_argument("--port", default="COM5")
    args = parser.parse_args()
    if args.apply:
        if not args.expected_plan_sha256:
            parser.error("--apply requires the exact plan SHA256")
        apply(args.expected_plan_sha256, args.port)
    else:
        prepare()
