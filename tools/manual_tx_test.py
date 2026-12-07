"""Explicitly arm one physical factory-Low test; never keys RF from the PC."""
import argparse
import json
from pathlib import Path
import struct

import serial

import pro_readback as pro
from commission_pro import digest
from verify_pro_ptt_calibration import connect_diagnostic, parse_profile, parse_ptt
from clock_check import parse_clock

ROOT = Path(__file__).resolve().parent.parent
FREQUENCY = 462650000


def arm_frame(frequency, mic_step=None):
    if frequency != FREQUENCY:
        raise ValueError("Only the reviewed462.650MHz test frequency is allowed")
    payload = b"PRO6-MANUAL-LOW" + struct.pack("<I", frequency)
    if mic_step is not None:
        if not 0 <= mic_step <= 31:
            raise ValueError("Microphone override must be a five-bit trim")
        payload += bytes([mic_step])
    body = struct.pack(">BHH", 0x4d, 0, len(payload)) + payload
    return b"\xa6" + body + struct.pack(">H", pro.crc16(body))


def parse_info(data):
    if (len(data) != 36 or data[:4] != b"TXL1" or data[31] != 1 or data[14] != 1
            or struct.unpack_from("<I", data, 4)[0] != FREQUENCY
            or struct.unpack_from("<I", data, 8)[0] != 3000
            or struct.unpack_from("<I", data, 32)[0] != 60000):
        raise ValueError("Unexpected manual-test capability/limits")
    return {"frequency_hz": FREQUENCY, "limit_ms": 3000, "arm_window_ms": 60000,
            "armed": bool(data[12]), "active": bool(data[13]), "general_tx_blocked": True,
            "stop_reason": data[15], "transmissions": struct.unpack_from("<H", data, 16)[0],
            "last_pa_word": struct.unpack_from("<H", data, 18)[0],
            "last_duration_ms": struct.unpack_from("<I", data, 20)[0],
            "selected_tx_frequency_hz": struct.unpack_from("<I", data, 24)[0],
            "raw_ptt": bool(data[28]), "qualified_ptt": bool(data[29]), "stop_write_errors": data[30]}

def parse_gain(data):
    if len(data) != 8 or data[:4] != b"MIC1" or data[4] not in (*range(32),255) or data[5] > 1:
        raise ValueError("Unexpected gain/bandwidth diagnostic")
    return {"mic_step": None if data[4] == 255 else data[4], "wide_fm": bool(data[5])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arm", action="store_true")
    parser.add_argument("--expected-package-sha256")
    parser.add_argument("--after-test", action="store_true")
    parser.add_argument("--port", default="COM5")
    parser.add_argument("--mic-step", type=int, choices=range(32))
    parser.add_argument("--kernel", choices=("radio-0.6", "radio-0.6.1", "radio-0.6.2", "radio-0.6.3"), default="radio-0.6.3")
    args = parser.parse_args()
    out = ROOT / "artifacts" / args.kernel
    if args.arm and args.after_test:
        parser.error("Select arm or after-test")
    if args.mic_step is not None and (not args.arm or args.kernel != "radio-0.6.3"):
        parser.error("--mic-step requires --arm and radio-0.6.3")
    manifest = json.loads((out / "manifest.json").read_text())
    from emulate_pro_calibration import Stock  # needs Unicorn and the stock firmware
    reference = Stock()
    targets, _ = reference.targets(FREQUENCY)
    expected_word = reference.pa_word(targets[0], 0)
    expected_mic = (0xe950 & ~0x1f) | reference.backup[0xc4c0]
    if args.mic_step is not None:
        expected_mic = (expected_mic & ~0x1f) | args.mic_step
    previous_arm = None
    if args.after_test and args.kernel == "radio-0.6.3":
        previous_arm = json.loads((out / "manual_arm_report.json").read_text())
        if not previous_arm.get("success") or previous_arm.get("kernel_package_sha256") != manifest["package_sha256"]:
            raise ValueError("Matching successful arm report required for audio readback")
        expected_mic = previous_arm["expected_mic_word"]
    if args.arm:
        apps = json.loads((ROOT / "artifacts" / f"{args.kernel}-apps/application_report.json").read_text())
        if (not manifest["installed"] or args.expected_package_sha256 != manifest["package_sha256"]
                or digest((out / manifest["package"]).read_bytes()) != manifest["package_sha256"]
                or not apps.get("success") or apps["kernel_package_sha256"] != manifest["package_sha256"]):
            raise ValueError("Reviewed installed kernel and matching app update required before arming")
    report = {"success": False, "port": args.port, "mode": "arm" if args.arm else "after-test" if args.after_test else "read-only",
              "pc_keys_transmitter": False, "expected_low_pa_word": expected_word,
              "kernel_package_sha256": manifest["package_sha256"], "expected_mic_word": expected_mic,
              "requested_mic_step": args.mic_step if not previous_arm else previous_arm["requested_mic_step"]}
    try:
        with serial.Serial(args.port, 115200, timeout=3, write_timeout=5) as port:
            reader = pro.Reader(port)
            connect_diagnostic(reader)
            keep_armed = False
            arm_sent = False
            try:
                report["hardware"] = reader.status()
                if args.kernel in ("radio-0.6.2", "radio-0.6.3"):
                    report["clock"] = parse_clock(reader.request(0x48))
                    if args.arm and report["clock"]["status"] != 0:
                        raise RuntimeError("Validate the clock fallback before any manual TX test")
                report["ptt"] = parse_ptt(reader.request(0x4b, 1))
                report["gps_uart_errors"], report["gps_queue_overflows"] = struct.unpack("<HH", reader.request(0x4b, 2))
                detail = reader.request(0x4b, 3)
                if len(detail) != 10 or detail[0] != 1:
                    raise RuntimeError("Missing extended GPS error diagnostics")
                report["gps_error_types"] = dict(zip(("overrun", "framing", "noise", "parity"), struct.unpack_from("<HHHH", detail, 2)))
                report["info"] = info = parse_info(reader.request(0x54))
                if args.kernel == "radio-0.6.3":
                    report["gain_info"] = parse_gain(reader.request(0x54,1))
                    if args.arm and not report["gain_info"]["wide_fm"]:
                        raise RuntimeError("Set PRO to wide FM to match the receiving UV-5RM PLUS")
                debug = reader.request(0x55)
                if len(debug) not in (24,36) or debug[:4] != b"RFT1":
                    raise RuntimeError("Missing RF test readback diagnostics")
                report["rf_debug"] = {"fault_stage": debug[4], "last_register": debug[5],
                    "mic": struct.unpack_from("<H", debug, 6)[0], "deviation": struct.unpack_from("<H", debug, 8)[0],
                    "gpio": struct.unpack_from("<H", debug, 10)[0], "pa": struct.unpack_from("<H", debug, 12)[0],
                    "state": struct.unpack_from("<H", debug, 14)[0], "actual_frequency_word": struct.unpack_from("<I", debug, 16)[0],
                    "expected_frequency_word": struct.unpack_from("<I", debug, 20)[0]}
                if len(debug) == 36:
                    report["rf_audio_registers"] = dict(zip(("mic_agc_19","bandwidth_43","af_path_47",
                        "tx_mute_50","dc_filter_7e","compression_29"),struct.unpack_from("<6H",debug,24)))
                if args.arm:
                    if (info["selected_tx_frequency_hz"] != FREQUENCY or info["raw_ptt"]
                            or info["qualified_ptt"] or not report["ptt"]["release_seen"]):
                        raise RuntimeError("Tune simplex462.650MHz on main radio screen and release PTT before arming")
                    profile = parse_profile(reader.request(0x51, 0))
                    if not profile["valid"] or profile["frequency_hz"] != FREQUENCY or profile["words"][0] != expected_word:
                        raise RuntimeError("Factory Low calibration preview differs")
                    arm_sent = True
                    port.write(arm_frame(FREQUENCY,args.mic_step))
                    response = pro.response(port, 0x4d, 0)
                    armed = parse_info(response)
                    if not armed["armed"] or armed["active"]:
                        raise RuntimeError("Expected armed but not transmitting")
                    report["armed_info"] = armed
                    keep_armed = True
                elif args.after_test:
                    if (info["armed"] or info["active"] or info["raw_ptt"] or info["qualified_ptt"]
                            or info["transmissions"] != 1 or info["last_pa_word"] != expected_word
                            or not 50 <= info["last_duration_ms"] <= 3100 or info["stop_write_errors"]
                            or info["stop_reason"] not in (1, 2)):
                        raise RuntimeError("Manual-test completion/cutoff evidence did not pass")
                    if report["rf_debug"]["fault_stage"]:
                        raise RuntimeError("RF start/readback reported a fault")
                    if args.kernel == "radio-0.6.3" and (report["rf_debug"]["mic"] != expected_mic
                            or report["gain_info"]["mic_step"] != report["requested_mic_step"]):
                        raise RuntimeError("Microphone trim readback differs from the armed comparison")
            finally:
                if not keep_armed:
                    # Arm may already have returned to main if its reply was
                    # lost. A fresh handshake disarms before END/reset.
                    if arm_sent:
                        connect_diagnostic(reader)
                    reader.request(0x45)
            report["success"] = True
    finally:
        (out / f"manual_{report['mode']}_report.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
