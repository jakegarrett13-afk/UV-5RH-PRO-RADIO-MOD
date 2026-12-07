"""Read PRO clock registers and retained MENU timing before END/reset."""
import argparse
import json
from pathlib import Path
import struct
import serial
import pro_readback as pro
from verify_pro_ptt_calibration import connect_diagnostic

def parse_clock(data):
    if len(data) != 48 or data[:4] != b"CLK1":
        raise ValueError("Missing clock diagnostic")
    names = ("status", "core_hz", "pclk1_hz", "pclk2_hz", "chip_id", "rom_entry",
             "rcc_cr", "rcc_cfgr", "cps_uart_brr", "gps_uart_brr", "systick_reload")
    result = dict(zip(names, struct.unpack_from("<11I", data, 4)))
    fast = result["status"] == 0
    core, pclk1 = (64000000, 32000000) if fast else (8000000, 8000000)
    if (result["core_hz"] != core or result["pclk2_hz"] != core or result["pclk1_hz"] != pclk1
            or result["cps_uart_brr"] != (core + 57600) // 115200
            or result["gps_uart_brr"] != (pclk1 + 4800) // 9600
            or result["systick_reload"] != core // 1000 - 1):
        raise ValueError("Clock/UART/SysTick diagnostic disagreement")
    if fast and (result["rcc_cr"] & (1 << 25) == 0 or result["rcc_cfgr"] & 0x103fffff != 0x19c40a):
        raise ValueError("PLL source/multiplier/divisors differ from reviewed64MHz plan")
    if not fast and result["rcc_cfgr"] & 0x3fff != 0:
        # ADC initialization sets /4 in fallback; exclude its bits14:15.
        raise ValueError("HSI fallback source/bus divisors disagree")
    return result

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--port", default="COM5")
    parser.add_argument("--kernel", choices=("radio-0.6.2","radio-0.6.3"),default="radio-0.6.3")
    parser.add_argument("--require-menu", action="store_true")
    args = parser.parse_args()
    report = {"success": False, "read_only": True}
    try:
        with serial.Serial(args.port, 115200, timeout=3, write_timeout=5) as port:
            reader = pro.Reader(port)
            connect_diagnostic(reader)
            try:
                report["clock"] = clock = parse_clock(reader.request(0x48))
                data = reader.request(0x56)
                if len(data) != 16 or data[:4] != b"DSP1":
                    raise RuntimeError("Missing menu timing")
                report.update(zip(("last_menu_ms", "max_menu_ms", "menu_opens"), struct.unpack_from("<III", data, 4)))
                report["hardware"] = reader.status()
                report["manual_test"] = reader.request(0x54).hex()
                report["success"] = clock["status"] == 0 and (not args.require_menu or report["menu_opens"] > 0)
            finally:
                reader.request(0x45)
    finally:
        root = Path(__file__).resolve().parent.parent
        (root / "artifacts" / args.kernel / "clock_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    if not report["success"]:
        raise SystemExit(1)

if __name__ == "__main__":
    main()
