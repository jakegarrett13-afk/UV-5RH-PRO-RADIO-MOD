"""Record PRO physical matrix positions through the read-only K diagnostic.

Run only with firmware 0.2.2 or later. No upload/erase or radio TX commands.
The labels below describe the requested physical button sequence, not an
assumption about its wiring. Only a complete unique sequence is accepted.
"""
import argparse
import datetime
import json
from pathlib import Path
import time

import pro_readback as pro

LABELS = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "STAR", "HASH",
          "MENU", "EXIT", "UP", "DOWN", "VM", "AB", "BAND", "SIDE1"]


def main():
    import serial
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", nargs="?", default="COM5")
    parser.add_argument("--seconds", type=int, default=600)
    args = parser.parse_args()
    if not 1 <= args.seconds <= 600:
        raise ValueError("Recording window must be 1..600 seconds")
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    output = pro.ROOT / "research" / f"keypad_record_{stamp}.json"
    presses, events = [], []
    report = {"labels": LABELS, "complete": False, "presses": presses, "events": events}
    with serial.Serial(args.port, 115200, timeout=5, write_timeout=5) as port:
        reader = pro.Reader(port)
        reader.connect()
        report["before"] = reader.status()
        started = time.monotonic()
        stable, previous, repeated = 255, 255, 0
        print("LISTENING: " + ", ".join(LABELS), flush=True)
        try:
            while time.monotonic() - started < args.seconds:
                data = reader.request(0x4b)
                if len(data) != 1 or data[0] not in [*range(22), 255]:
                    raise RuntimeError("Invalid raw key response")
                raw = data[0]
                repeated = repeated + 1 if raw == previous else 1
                previous = raw
                if repeated >= 2 and raw != stable:
                    stable = raw
                    events.append({"seconds": round(time.monotonic() - started, 3), "raw": raw})
                    if raw != 255:
                        presses.append(raw)
                        label = LABELS[len(presses)-1] if len(presses) <= len(LABELS) else "EXTRA"
                        print(f"{len(presses)} {label}: physical index {raw}", flush=True)
                        if len(presses) == len(LABELS):
                            break
                time.sleep(0.05)
            report["after"] = reader.status()
            report["complete"] = len(presses) == 20 and len(set(presses)) == 20 and set(presses) == set(range(20))
            if report["complete"]:
                report["physical_to_label"] = {str(raw): label for raw, label in zip(presses, LABELS)}
            reader.request(0x45)
        finally:
            output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Saved {output}; complete={report['complete']}", flush=True)


if __name__ == "__main__":
    main()

