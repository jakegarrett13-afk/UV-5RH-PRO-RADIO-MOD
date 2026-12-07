"""Identify the stock PRO update-loader family without changing flash.

Only DOWNLOAD is sent. No ACK, PROGRAM1, erase, firmware or font data can be
sent. Put the radio in update mode first, and power-cycle it after this probe.
Reference: public-domain fw_updater.py in kholdfuzion/Baofeng-5RHPRO-RE.
"""
import argparse
from datetime import datetime, timezone
import json
from pathlib import Path
import sys
import time

QUERY = b"DOWNLOAD"
FAMILIES = {b"#UPDATE?": "original PRO update loader", b"V2_00_00": "V2 PRO update loader"}


def identify(port, timeout=3):
    port.reset_input_buffer()
    if port.write(QUERY) != len(QUERY):
        raise RuntimeError("Short identification query write")
    port.flush()
    reply = bytearray()
    deadline = time.monotonic() + timeout
    while len(reply) < 8 and time.monotonic() < deadline:
        reply.extend(port.read(8 - len(reply)))
    raw = bytes(reply)
    return {"response_hex": raw.hex(), "response_ascii": raw.decode("ascii", "replace"),
            "family": FAMILIES.get(raw), "recognized": raw in FAMILIES,
            "transmitted_hex": QUERY.hex(), "persistent_writes": False}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port")
    args = parser.parse_args()
    import serial
    report = {"port": args.port, "timestamp_utc": datetime.now(timezone.utc).isoformat()}
    status = 1
    try:
        with serial.Serial(args.port, 115200, timeout=0.1, write_timeout=2,
                           rtscts=False, xonxoff=False, dsrdtr=False) as port:
            report.update(identify(port))
        status = 0 if report["recognized"] else 1
        print(json.dumps(report, indent=2))
    except (serial.SerialException, OSError, RuntimeError) as error:
        report["error"] = str(error)
        print(f"Identification failed: {error}", file=sys.stderr)
    finally:
        folder = Path("research/bootloader-identification")
        folder.mkdir(parents=True, exist_ok=True)
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
        (folder / f"{stamp}.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return status


if __name__ == "__main__":
    sys.exit(main())
