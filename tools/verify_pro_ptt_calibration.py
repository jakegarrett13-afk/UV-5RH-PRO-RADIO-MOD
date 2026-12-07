"""Read-only PRO0.5 PA preview/PTT checks; never arms or keys transmission."""
import argparse
import json
from pathlib import Path
import struct
import time

import serial

from pro_readback import Reader

ROOT = Path(__file__).resolve().parent.parent


def connect_diagnostic(reader):
    # PTT shares UART RX. A handshake sent at the end of a press can lose a
    # byte; retry the read-only handshake without sending END/reset first.
    for attempt in range(3):
        try:
            reader.connect()
            return attempt + 1
        except RuntimeError:
            if attempt == 2:
                raise
            time.sleep(2.1)


def parse_profile(data):
    if len(data) != 32 or data[:4] != b"CAL1" or data[31] != 1 or data[19] != 1:
        raise ValueError("Expected TX-inhibited PRO PA preview")
    result = {"frequency_hz": struct.unpack_from("<I", data, 4)[0], "valid": data[11] == 1}
    if result["valid"]:
        result.update(targets=list(data[8:11]), words=list(struct.unpack_from("<HHH", data, 12)),
                      gain=data[18], lower_address=struct.unpack_from("<I", data, 20)[0],
                      upper_address=struct.unpack_from("<I", data, 24)[0],
                      offset_mhz=data[28], width_mhz=data[29])
    return result


def parse_ptt(data):
    if len(data) != 10 or data[0] != 1:
        raise ValueError("Expected PRO0.5 qualified PTT diagnostic")
    return {"raw_pressed": bool(data[1]), "qualified_pressed": bool(data[2]),
            "release_seen": bool(data[3]), "press_count": struct.unpack_from("<H", data, 4)[0],
            "last_duration_ms": struct.unpack_from("<I", data, 6)[0]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="COM5")
    parser.add_argument("--phase", choices=["baseline", "after-press"], default="baseline")
    parser.add_argument("--kernel", choices=["radio-0.5", "radio-0.5.1"], default="radio-0.5")
    args = parser.parse_args()
    out = ROOT / "artifacts" / args.kernel
    from emulate_pro_calibration import Stock  # needs Unicorn and the stock firmware
    reference = Stock()
    report = {"success": False, "phase": args.phase, "port": args.port, "read_only": True,
              "pa_reference_package_sha256": reference.package_sha}
    try:
        with serial.Serial(args.port, 115200, timeout=3, write_timeout=5) as port:
            reader = Reader(port)
            report["connection_attempts"] = connect_diagnostic(reader)
            try:
                report["hardware"] = reader.status()
                if not report["hardware"]["tx_inhibited"]:
                    raise RuntimeError("Expected TX-inhibited firmware")
                report["ptt"] = ptt = parse_ptt(reader.request(0x4b, 1))
                report["gps_uart_errors"], report["gps_queue_overflows"] = struct.unpack("<HH", reader.request(0x4b, 2))
                profiles = []
                for selection in range(3):
                    profile = parse_profile(reader.request(0x51, selection))
                    if not profile["valid"] and selection:
                        raise RuntimeError("Fixed-frequency PA preview failed")
                    if profile["valid"]:
                        targets, reads = reference.targets(profile["frequency_hz"])
                        words = [reference.pa_word(target, power) for power, target in enumerate(targets)]
                        if (profile["targets"] != targets or profile["words"] != words
                                or profile["lower_address"] != reads[0][0]
                                or profile["upper_address"] != reads[-1][0]
                                or profile["gain"] != reference.backup[0xc4c3]):
                            raise RuntimeError("On-device PA preview differs from stock reference execution")
                    profiles.append(profile)
                report["profiles"] = profiles
                if args.phase == "after-press":
                    if ptt["raw_pressed"] or ptt["qualified_pressed"] or not ptt["release_seen"]:
                        raise RuntimeError("PTT has not returned to released state")
                    if not 1 <= ptt["press_count"] <= 3 or not 150 <= ptt["last_duration_ms"] <= 3000:
                        raise RuntimeError("Expected a short physical PTT press/release before this session")
            finally:
                reader.request(0x45)
            report["success"] = True
    finally:
        (out / f"{args.phase}_ptt_calibration_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
