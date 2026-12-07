"""Prepare/apply the nine matching PRO0.6 apps; custom slots only, journaled."""
import argparse
import datetime
import json
from pathlib import Path
import struct

from commission_pro import BACKUP, BACKUP_SHA, Writer, digest
from verify_pro_ptt_calibration import connect_diagnostic

ROOT = Path(__file__).resolve().parent.parent
OLD = ROOT / "artifacts/radio-0.4-apps"
OUT = ROOT / "artifacts/radio-0.6-apps"
KERNEL = ROOT / "artifacts/radio-0.6"
PLAN = OUT / "update_plan.json"
JOURNAL = OUT / "update_journal.json"


def assets():
    old, new = [json.loads((folder / "manifest.json").read_text()) for folder in (OLD, OUT)]
    kernel = json.loads((KERNEL / "manifest.json").read_text())
    if len(old["apps"]) != 9 or len(new["apps"]) != 9 or new["kernel_sha256"] != kernel["binary_sha256"]:
        raise ValueError("Expected nine apps matching this kernel")
    arena = next(section for section in kernel["sections"] if section["name"] == ".uninit")
    if int(new["arena_origin"], 16) != arena["address"] or arena["size"] != 8192:
        raise ValueError("App arena does not match this kernel")
    items = []
    for slot, (before, after) in enumerate(zip(old["apps"], new["apps"])):
        if before["slot"] != slot or after["slot"] != slot or before["file"] != after["file"]:
            raise ValueError("Fixed app slot layout differs")
        for folder, item in ((OLD, before), (OUT, after)):
            data = (folder / item["file"]).read_bytes()
            if digest(data) != item["sha256"] or len(data) != item["bytes"] or not 108 <= len(data) <= 32768:
                raise ValueError("App package differs from its manifest/bounds")
        data = (OUT / after["file"]).read_bytes()
        if data[:4] != b"OVL1" or struct.unpack_from("<I", data, 4)[0] != int(new["abi_hash"], 16):
            raise ValueError("New app ABI marker differs")
        items.append({"slot": slot, "before": before, "after": after,
                      "physical_start": 0x1a0000 + slot * 32768})
    return kernel, new, items


def prepare():
    kernel, new, items = assets()
    plan = {"kernel_package_sha256": kernel["package_sha256"], "arena_origin": new["arena_origin"],
            "abi_hash": new["abi_hash"], "slots": items,
            "changed_slots": [item["slot"] for item in items if item["before"]["sha256"] != item["after"]["sha256"]],
            "write_range": [0x1a0000, 0x1e8000], "factory_data_writable": False}
    data = (json.dumps(plan, indent=2) + "\n").encode()
    PLAN.write_bytes(data)
    print(json.dumps({"plan_sha256": digest(data), "slots": 9, "prepared_only": True}))


def save_journal(journal):
    temporary = JOURNAL.with_suffix(".tmp")
    temporary.write_text(json.dumps(journal, indent=2) + "\n")
    temporary.replace(JOURNAL)


def recognizable_slot(actual, before, after, entry):
    if actual in (before, after):
        return True
    if not entry or entry.get("phase") != "writing" or entry.get("before_sha256") != digest(before):
        return False
    path = Path(entry["backup"])
    return path.is_file() and digest(path.read_bytes()) == digest(before)

def normal_update_idle(info,gain):
    legacy_normal=len(info)==36 and info[:4]==b"TXN1" and info[31]==2
    selected=len(info)==44 and ((info[:4]==b"TXN1" and info[31]==3) or (info[:4]==b"TXG1" and info[31]==4))
    return ((legacy_normal or selected) and not info[13] and not info[28] and not info[29]
            and len(gain)==8 and gain[:4]==b"MIC2" and gain[7]==1)


def apply(expected_hash, port_name):
    import serial
    kernel, _, items = assets()
    data = PLAN.read_bytes()
    plan = json.loads(data)
    if (digest(data) != expected_hash or plan["slots"] != items or not kernel["installed"]
            or plan["kernel_package_sha256"] != kernel["package_sha256"]
            or digest((KERNEL / kernel["package"]).read_bytes()) != kernel["package_sha256"]):
        raise ValueError("Exact installed kernel/plan required before any writes")
    backup = BACKUP.read_bytes()
    if digest(backup) != BACKUP_SHA:
        raise ValueError("Original factory backup differs")
    journal = json.loads(JOURNAL.read_text()) if JOURNAL.is_file() else {"plan_sha256": expected_hash, "slots": {}}
    if journal["plan_sha256"] != expected_hash:
        raise ValueError("Existing update journal belongs to a different plan")
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    backups = OUT / f"slot_backups_{stamp}"
    backups.mkdir()
    report = {"success": False, "plan_sha256": expected_hash,
              "kernel_package_sha256": kernel["package_sha256"], "port": port_name, "slots": []}
    try:
        with serial.Serial(port_name, 115200, timeout=15, write_timeout=5) as port:
            writer = Writer(port)
            port.timeout=3
            connect_diagnostic(writer)
            port.timeout=15
            try:
                status = writer.status()
                info = writer.request(0x54)
                legacy = len(info) == 36 and info[:4] == b"TXL1" and not info[12]
                normal=False
                if info[:4] in (b"TXN1",b"TXG1"):
                    gain = writer.request(0x54,1)
                    normal = normal_update_idle(info,gain)
                if (status["nor_read_only"] or status["jedec_id"] != "c46015"
                        or not (legacy or normal) or info[13]):
                    raise RuntimeError("Expected idle supported PRO with TX inhibited for app updates")
                if writer.read_range(0xc000, 16384) != backup[0xc000:0x10000]:
                    raise RuntimeError("Factory calibration differs; no writes sent")
                settings = writer.request(0x52, 0x9000)
                channels = writer.read_range(0x190000, 32768)
                pending = []
                for item in items:
                    slot = item["slot"]
                    before = (OLD / item["before"]["file"]).read_bytes().ljust(32768, b"\xff")
                    after = (OUT / item["after"]["file"]).read_bytes().ljust(32768, b"\xff")
                    actual = writer.read_range(item["physical_start"], 32768)
                    entry = journal["slots"].get(str(slot))
                    if not recognizable_slot(actual, before, after, entry):
                        raise RuntimeError(f"Slot{slot} differs from known apps or this update's saved journal")
                    if actual != after:
                        if actual == before:
                            path = backups / f"slot_{slot}.bin"
                            path.write_bytes(actual)
                            if digest(path.read_bytes()) != digest(before):
                                raise RuntimeError("Local slot backup failed")
                            entry = {"backup": str(path), "before_sha256": digest(before), "phase": "prepared"}
                            journal["slots"][str(slot)] = entry
                        pending.append((item, after, entry))
                    else:
                        report["slots"].append({"slot": slot, "already_current": True})
                    print(f"Checked and backed up slot{slot}", flush=True)
                save_journal(journal)
                for item, after, entry in pending:
                    slot = item["slot"]
                    entry["phase"] = "writing"
                    save_journal(journal)
                    writer.mutate(0x41, slot)
                    size = (item["after"]["bytes"] + 511) // 512 * 512
                    for offset in range(0, size, 512):
                        writer.mutate(0x61, offset, after[offset:offset + 512])
                    if writer.read_range(item["physical_start"], 32768) != after:
                        raise RuntimeError(f"Slot{slot} full readback differs")
                    entry["phase"] = "verified"
                    save_journal(journal)
                    report["slots"].append({"slot": slot, "sha256": item["after"]["sha256"]})
                    print(f"Installed and verified {item['after']['title']}", flush=True)
                if writer.read_range(0x190000, 32768) != channels or writer.request(0x52, 0x9000) != settings:
                    raise RuntimeError("Channels/settings changed during app update")
                if writer.read_range(0xc000, 16384) != backup[0xc000:0x10000]:
                    raise RuntimeError("Factory calibration differs after app update")
                report["channels_settings_and_factory_calibration_unchanged"] = True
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
            parser.error("--apply requires the exact prepared plan SHA")
        apply(args.expected_plan_sha256, args.port)
    else:
        prepare()
