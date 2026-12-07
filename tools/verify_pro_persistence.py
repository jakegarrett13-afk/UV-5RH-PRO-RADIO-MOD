"""Verify the committed PRO3 migration and a reversible CPS settings save."""
import json
import time

import serial

from commission_pro import OUT, Writer, digest


def main():
    report = {"success": False, "port": "COM5"}
    original = None
    changed = False
    try:
        with serial.Serial("COM5", 115200, timeout=10, write_timeout=5) as port:
            writer = Writer(port)
            writer.connect()
            report["before"] = status = writer.status()
            if status["storage_protocol"] != 3 or status["nor_read_only"] or not status["tx_inhibited"]:
                raise RuntimeError("Expected committed PRO3 hardware-test storage")
            expected_channels = (OUT / "channels.bin").read_bytes()
            actual = b"".join(writer.request(0x44, offset // 64)
                              for offset in range(0, 32768, 64))[:len(expected_channels)]
            if actual != expected_channels:
                raise RuntimeError("Committed logical channels differ from migration")
            report["logical_channel_table_sha256"] = digest(actual)
            original = writer.request(0x52, 0x9000)
            if original != (OUT / "settings.bin").read_bytes():
                raise RuntimeError("Settings changed since migration; refusing temporary edit")
            temporary = bytearray(original)
            temporary[16] = 3 if original[16] != 3 else 2
            try:
                changed = True
                writer.mutate(0x57, 0x9000, bytes(temporary))
                writer.request(0x45)
                time.sleep(2)
                writer.connect()
                if writer.request(0x52, 0x9000) != temporary:
                    raise RuntimeError("Temporary backlight setting did not survive reset")
                report["changed_setting_survived_reset"] = True
            finally:
                if changed:
                    writer.mutate(0x57, 0x9000, original)
                    writer.request(0x45)
                    time.sleep(2)
                    writer.connect()
                    if writer.request(0x52, 0x9000) != original:
                        raise RuntimeError("Original settings restoration failed")
                    report["original_settings_restored_after_reset"] = True
            report["after"] = writer.status()
            writer.request(0x45)
            report["success"] = True
    finally:
        (OUT / "persistence_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2), flush=True)


if __name__ == "__main__":
    main()
