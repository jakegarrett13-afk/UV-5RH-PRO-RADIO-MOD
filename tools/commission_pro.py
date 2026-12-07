"""Prepare/apply the one-time PRO custom-storage migration.

Preparation is offline. --apply requires the exact prepared-plan SHA, a complete
matching NOR backup and firmware protocol3. Writes are confined by firmware to
190000..1FDFFF. Factory data and the metadata tail are verified before commit.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import time

import pro_readback as pro

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "artifacts/radio-0.3-migration"
BACKUP = ROOT / "backups/pro-kernel-20261206T042258_325920Z/external_nor.bin"
BACKUP_SHA = "44dc9a135c02a57f025ed1c70b01a15d2aec277fa4a717a8e78b14463b4d9902"
APPS = ROOT / "artifacts/radio-0.3-apps"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def channel_record(raw, active, scan):
    if len(raw) != 48:
        raise ValueError("Expected a stock48-byte channel")
    if not active:
        return b"\xff" * 32
    if raw[24] != 0 or raw[8:12] != b"\0" * 4:
        raise ValueError("This migration refuses unsupported AM/tone conversion")
    if any(b >> 4 > 9 or b & 15 > 9 for b in raw[:4]) or raw[:4] == bytes(4):
        raise ValueError("Invalid stock receive frequency")
    name = raw[32:48].split(b"\0")[0].split(b"\xff")[0]
    if not name.isascii():
        raise ValueError("Non-ASCII channel name requires an explicit migration decision")
    out = bytearray(32)
    out[:8] = raw[:8]
    if raw[19] & 0x20:
        out[4:8] = b"\xff" * 4
    elif raw[4:8] == bytes(4):
        out[4:8] = raw[:4]  # Stock CPS treats zero TX as simplex.
    elif raw[4:8] != b"\xff" * 4 and any(b >> 4 > 9 or b & 15 > 9 for b in raw[4:8]):
        raise ValueError("Invalid stock transmit frequency")
    out[12] = 0x1f  # No accidental ANI/contact selection.
    # Stock0/1/2 = Low/Mid/High; PLUS1/2/0 = Low/Mid/High.
    out[14] = (1, 2, 0, 0)[raw[16] & 3]
    out[15] = (0 if raw[16] & 4 else 0x40) | (4 if scan else 0)
    out[20:20 + min(12, len(name))] = name[:12]
    return bytes(out)


def default_settings():
    """Serialize the actual Rust Settings::DEFAULT rather than duplicating it."""
    path = str(ROOT / "firmware-pro/radio/src/flash_map.rs").replace("\\", "/")
    source = OUT / "settings_defaults.rs"
    source.write_text('mod drivers {pub mod norflash {pub const CAL_BLOCK_ADDR:u32=0xf210;}}\n'
                      f'#[path="{path}"] mod flash_map;\n'
                      'fn main(){use std::io::Write;std::io::stdout().write_all(&flash_map::Settings::DEFAULT.to_bytes()).unwrap();}\n')
    binary = OUT / "settings_defaults.exe"
    subprocess.run(["rustc", "--edition=2021", "-A", "warnings", str(source), "-o", str(binary)], check=True)
    result = subprocess.run([str(binary)], check=True, stdout=subprocess.PIPE).stdout
    if len(result) != 168 or result[3] != 1:
        raise ValueError("Unexpected settings layout or TX inhibition default")
    return result


def prepare():
    OUT.mkdir(parents=True, exist_ok=True)
    backup = BACKUP.read_bytes()
    if len(backup) != 2097152 or digest(backup) != BACKUP_SHA:
        raise ValueError("Full, verified original NOR backup is required")
    table = bytearray(b"\xff" * (1016 * 32))
    active = []
    truncated = []
    for index in range(640):
        used = not backup[0x7a20 + index // 8] & (1 << (index % 8))
        scan = not backup[0x81a0 + index // 8] & (1 << (index % 8))
        raw = backup[0x80 + index * 48:0x80 + (index + 1) * 48]
        table[index * 32:(index + 1) * 32] = channel_record(raw, used, scan)
        if used:
            active.append(index)
            name = raw[32:48].split(b"\0")[0].split(b"\xff")[0]
            if len(name) > 12:
                truncated.append(index + 1)
    (OUT / "channels.bin").write_bytes(table)
    settings = default_settings()
    (OUT / "settings.bin").write_bytes(settings)
    app_manifest = json.loads((APPS / "manifest.json").read_text())
    kernel = json.loads((ROOT / "artifacts/radio-0.3/manifest.json").read_text())
    if app_manifest["kernel_sha256"] != kernel["binary_sha256"] or len(app_manifest["apps"]) != 9:
        raise ValueError("App packages do not match the selected kernel")
    for app in app_manifest["apps"]:
        if digest((APPS / app["file"]).read_bytes()) != app["sha256"]:
            raise ValueError("App package hash changed")
    plan = {"version": "0.3", "applied": False, "backup_sha256": BACKUP_SHA,
            "kernel_package_sha256": kernel["package_sha256"], "channels_sha256": digest(table),
            "settings_sha256": digest(settings), "active_channel_indices": active,
            "active_channels": len(active), "names_truncated_to_12_chars": truncated,
            "apps": app_manifest["apps"], "write_window": [0x190000, 0x1fe000],
            "protected_regions": [[0, 0x190000], [0x1fe000, 0x200000]],
            "preserved": ["All factory channels/settings bytes", "Original calibration", "Voice resources", "Fonts", "Metadata tail"],
            "tx_inhibited": True, "readback_verification_before_commit": True}
    data = (json.dumps(plan, indent=2) + "\n").encode()
    (OUT / "plan.json").write_bytes(data)
    print(json.dumps({"active_channels": len(active), "app_count": 9, "plan_sha256": digest(data),
                      "plan": str(OUT / "plan.json"), "prepared_only": True}, indent=2))


class Writer(pro.Reader):
    def mutate(self, command, address=0, data=b""):
        valid = (command == 0x58 and address == 0 and (data == b"PRO3-INITIALIZE"
                    or len(data)==19 and data[:15]==b"PRO3-INITIALIZE")
                 or command == 0x59 and address == 0 and data == b"PRO3-COMMIT"
                 or command == 0x57 and (0 <= address < 32512 and address % 32 == 0 and len(data) == 32
                                        or address == 0x9000 and len(data) == 168)
                 or command == 0x41 and 0 <= address < 9 and not data
                 or command == 0x61 and 0 <= address < 32768 and address % 512 == 0 and len(data) == 512)
        if not valid:
            raise ValueError("Request is outside this migration's explicit write operations")
        body = struct.pack(">BHH", command, address, len(data)) + data
        self.port.write(b"\xa6" + body + struct.pack(">H", pro.crc16(body)))
        return pro.response(self.port, command, address)


def apply(expected_hash, port_name):
    import serial
    plan_data = (OUT / "plan.json").read_bytes()
    if digest(plan_data) != expected_hash:
        raise ValueError("Prepared plan differs from the explicitly selected plan")
    plan = json.loads(plan_data)
    backup = BACKUP.read_bytes()
    channels, settings = (OUT / "channels.bin").read_bytes(), (OUT / "settings.bin").read_bytes()
    if digest(backup) != BACKUP_SHA or digest(channels) != plan["channels_sha256"] or digest(settings) != plan["settings_sha256"]:
        raise ValueError("Migration inputs changed")
    for app in plan["apps"]:
        if digest((APPS / app["file"]).read_bytes()) != app["sha256"]:
            raise ValueError("App package changed")
    report = {"success": False, "plan_sha256": expected_hash, "port": port_name}
    try:
        with serial.Serial(port_name, 115200, timeout=60, write_timeout=5) as port:
            writer = Writer(port)
            writer.connect()
            status = writer.status()
            report["before"] = status
            if status.get("storage_protocol") != 3 or status["jedec_id"] != "c46015" or not status["tx_inhibited"]:
                raise RuntimeError("Expected PRO3 storage firmware, correct NOR and TX inhibition")
            if not status["nor_read_only"]:
                raise RuntimeError("Storage is already committed; this tool will not reset existing custom data")
            writer.request(0x50, 0)
            if writer.read_range(0, 65536) != backup[:65536] or writer.read_range(0x1fe000, 8192) != backup[0x1fe000:]:
                raise RuntimeError("Factory identity/calibration/tail differs from backup; no writes sent")
            print("Factory verification passed; initializing protected custom settings area", flush=True)
            writer.mutate(0x58, data=b"PRO3-INITIALIZE")
            for index in plan["active_channel_indices"]:
                writer.mutate(0x57, index * 32, channels[index * 32:(index + 1) * 32])
            writer.mutate(0x57, 0x9000, settings)
            if writer.read_range(0x190000, 32768)[:len(channels)] != channels:
                raise RuntimeError("Physical channel migration verification failed")
            if writer.request(0x52, 0x9000) != settings:
                raise RuntimeError("Settings verification failed")
            for app in plan["apps"]:
                data = (APPS / app["file"]).read_bytes()
                writer.mutate(0x41, app["slot"])
                padded = data + b"\xff" * (-len(data) % 512)
                for offset in range(0, len(padded), 512):
                    writer.mutate(0x61, offset, padded[offset:offset + 512])
                if writer.read_range(0x1a0000 + app["slot"] * 32768, len(padded))[:len(data)] != data:
                    raise RuntimeError(f"App verification failed: {app['title']}")
                print(f"Installed and verified {app['title']}", flush=True)
            last_progress = time.monotonic()
            def progress(done, total):
                nonlocal last_progress
                if time.monotonic() - last_progress > 15:
                    print(f"Verifying protected factory region {done}/{total}", flush=True)
                    last_progress = time.monotonic()
            protected = writer.read_range(0, 0x190000, progress)
            if protected != backup[:0x190000] or writer.read_range(0x1fe000, 8192) != backup[0x1fe000:]:
                raise RuntimeError("Protected region mismatch; refusing commit")
            report["protected_regions_unchanged"] = True
            writer.mutate(0x59, data=b"PRO3-COMMIT")
            if writer.read_range(0x19b000, 512)[:16] != b"PRO3-STORAGE-v1!":
                raise RuntimeError("Commit marker verification failed")
            report["after"] = writer.status()
            writer.request(0x45)
            report["success"] = True
    finally:
        (OUT / "application_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print("Migration committed; original factory regions match the backup.", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--expected-plan-sha256")
    parser.add_argument("--port", default="COM5")
    args = parser.parse_args()
    if args.apply:
        if not args.expected_plan_sha256:
            parser.error("--apply requires --expected-plan-sha256")
        apply(args.expected_plan_sha256, args.port)
    else:
        prepare()


if __name__ == "__main__":
    main()
