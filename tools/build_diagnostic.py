"""Build/package the temporary PRO GPS diagnostic. Never opens a serial port."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "firmware-pro/diagnostic/Cargo.toml"
OUTPUT = ROOT / "artifacts/diagnostic"


def main():
    subprocess.run(["cargo", "rustc", "--manifest-path", str(MANIFEST), "--release",
                    "--target", "thumbv7m-none-eabi", "--features", "image", "--",
                    "-C", "link-arg=-Tlink.x"], cwd=ROOT, check=True)
    OUTPUT.mkdir(parents=True, exist_ok=True)
    elf = ROOT / "firmware-pro/target/thumbv7m-none-eabi/release/pro-diagnostic"
    binary = OUTPUT / "UV-5RH_PRO_GPS_Diagnostic_0.1.bin"
    subprocess.run([sys.executable, str(ROOT / "UV-5RM-PLUS/UV-5RM Custom Firmware/source-changes/elf2bin.py"),
                    str(elf), str(binary)], cwd=ROOT, check=True)
    payload = binary.read_bytes()
    if not 0 < len(payload) <= 28 * 1024:
        raise ValueError("Diagnostic exceeds its conservative linker budget")
    stack, reset = struct.unpack_from("<II", payload)
    if not (0x20000000 < stack <= 0x20004000 and 0x08001000 <= reset & ~1 < 0x08008000 and reset & 1):
        raise ValueError("Diagnostic vector placement is incorrect")
    template = ROOT / "research/Baofeng-5RHPRO-RE/firmware/BF_5RH_501_v2_0_9.dat"
    header = bytearray(template.read_bytes()[:80])
    if header[:7] != b"BaoFeng" or header[16:22] != b"BF_5RH" or header[48:56] != b"V2.0.0.0":
        raise ValueError("Unknown V2 container header")
    padded = payload + b"\xff" * (-len(payload) % 4096)
    struct.pack_into(">I", header, 64, len(padded))
    container = bytes(header) + bytes(byte ^ 0xc8 for byte in padded)
    package = OUTPUT / "UV-5RH_PRO_GPS_Diagnostic_0.1.dat"
    package.write_bytes(container)
    metadata = {
        "purpose": "Temporary GPS-only hardware diagnostic, NOT full radio firmware",
        "hardware_validation": "NOT INSTALLED OR TESTED ON THE RADIO",
        "approved_for_installation": False,
        "required_loader_identity": "V2_00_00",
        "flash_application_origin": "0x08001000",
        "original_bootloader_outside_linker_region": True,
        "binary_bytes": len(payload), "container_payload_bytes": len(padded),
        "initial_stack": hex(stack), "reset_vector": hex(reset),
        "binary_sha256": hashlib.sha256(payload).hexdigest(),
        "package_sha256": hashlib.sha256(container).hexdigest(),
        "package": package.name,
        "source": "firmware-pro/diagnostic/src/main.rs",
        "constraints": ["No normal voice/RF functions", "No display initialization; screen may stay black",
            "GPS pin/register assumptions still experimental", "No external flash or settings write support",
            "Installing replaces the stock executable application", "Exact original v1_0_09 executable is unavailable"],
    }
    (OUTPUT / "manifest.json").write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(metadata, indent=2))


if __name__ == "__main__": main()
