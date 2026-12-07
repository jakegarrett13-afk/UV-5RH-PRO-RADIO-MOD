"""Read retained menu drawing times and GPS status, then reset normally."""
import argparse
import json
from pathlib import Path
import struct
import serial
import pro_readback as pro
from verify_pro_ptt_calibration import connect_diagnostic

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="COM5")
    args = parser.parse_args()
    report = {"success": False, "read_only": True}
    try:
        with serial.Serial(args.port, 115200, timeout=3, write_timeout=5) as port:
            reader = pro.Reader(port)
            connect_diagnostic(reader)
            try:
                data = reader.request(0x56)
                if len(data) != 16 or data[:4] != b"DSP1":
                    raise RuntimeError("Display timing diagnostic unavailable")
                report.update(zip(("last_menu_ms", "max_menu_ms", "menu_opens"), struct.unpack_from("<III", data, 4)))
                report["hardware"] = reader.status()
                report["manual_test"] = reader.request(0x54).hex()
                report["success"] = report["menu_opens"] > 0
            finally:
                reader.request(0x45)
    finally:
        root = Path(__file__).resolve().parent.parent
        (root / "artifacts/radio-0.6.1/display_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))

if __name__ == "__main__":
    main()
