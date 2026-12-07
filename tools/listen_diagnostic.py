"""Passively capture the GPS diagnostic UART; never sends serial data."""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import time


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port")
    parser.add_argument("--seconds", type=float, default=10)
    parser.add_argument("--baud", type=int, default=115200)
    args = parser.parse_args()
    if not 0 < args.seconds <= 60:
        parser.error("Capture duration must be greater than zero and at most 60 seconds")
    import serial
    folder = Path("artifacts/diagnostic/telemetry")
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    data = bytearray()
    with serial.Serial(args.port, args.baud, timeout=0.1, rtscts=False,
                       xonxoff=False, dsrdtr=False) as port:
        deadline = time.monotonic() + args.seconds
        while time.monotonic() < deadline:
            data.extend(port.read(4096))
    raw = bytes(data)
    text = raw.decode("ascii", "replace")
    (folder / f"{stamp}.bin").write_bytes(raw)
    (folder / f"{stamp}.txt").write_text(text, encoding="utf-8")
    lines = text.splitlines()
    cpus = re.findall(r"CPU=([0-9A-Fa-f]{8})", text)
    report = {"port": args.port, "baud": args.baud, "duration_seconds": args.seconds,
              "bytes": len(raw), "sha256": hashlib.sha256(raw).hexdigest(),
              "banner_seen": "PRO-DIAG" in text, "cpu_ids": sorted(set(cpus)),
              "gps_fix_lines": sum("GPS FIX " in line for line in lines),
              "gps_search_lines": sum("GPS SEARCH " in line for line in lines),
              "text_log": str(folder / f"{stamp}.txt"), "serial_bytes_sent": 0}
    (folder / f"{stamp}.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2), flush=True)
    relevant = [line for line in lines if "PRO-DIAG" in line or "GPS " in line]
    for line in relevant[:4]:
        print(re.sub(r"(lat_e7|lon_e7)=-?\d+", r"\1=[saved in local log]", line), flush=True)
    if not relevant and raw:
        print("Raw prefix:", raw[:48].hex(), flush=True)


if __name__ == "__main__":
    main()
