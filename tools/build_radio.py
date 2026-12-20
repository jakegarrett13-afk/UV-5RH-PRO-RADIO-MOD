"""Build the PRO hardware-test kernel and V2 package; never opens a port."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess

from pro_container import V2_HEADER

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "artifacts/radio-0.14.6"
FLASH_BASE = 0x08001000
FLASH_LIMIT = 124 * 1024


def flatten_elf(data):
    if data[:7] != b"\x7fELF\x01\x01\x01":
        raise ValueError("Expected little-endian ELF32")
    if struct.unpack_from("<H", data, 18)[0] != 40:
        raise ValueError("Expected ARM ELF")
    phoff, shoff = struct.unpack_from("<II", data, 28)
    phsize, phnum, shsize, shnum, shnames = struct.unpack_from("<HHHHH", data, 42)
    sections = [struct.unpack_from("<10I", data, shoff + i * shsize) for i in range(shnum)]
    strings = sections[shnames][4]
    allocated = []
    for name, kind, flags, address, offset, size, *_ in sections:
        if flags & 2 and size:
            end = data.index(b"\0", strings + name)
            allocated.append({"name": data[strings + name:end].decode(),
                              "address": address, "size": size, "nobits": kind == 8})
    image = bytearray()
    for i in range(phnum):
        kind, offset, vaddr, paddr, filesz, memsz, flags, alignment = struct.unpack_from("<8I", data, phoff + i * phsize)
        if kind != 1 or filesz == 0:
            continue
        if paddr < FLASH_BASE:
            if filesz >= 4096:
                raise ValueError("Unexpected load segment below application")
            continue
        if paddr + filesz > FLASH_BASE + FLASH_LIMIT:
            raise ValueError("Load segment outside the PRO linker budget")
        relative = paddr - FLASH_BASE
        image.extend(b"\xff" * max(0, relative + filesz - len(image)))
        image[relative:relative + filesz] = data[offset:offset + filesz]
    if len(image) < 304:
        raise ValueError("Missing interrupt vectors")
    stack, reset = struct.unpack_from("<II", image)
    if not (0x20000000 < stack <= 0x20004000 and reset & 1 and FLASH_BASE <= reset & ~1 < FLASH_BASE + len(image)):
        raise ValueError("Invalid application vectors")
    ram_end = max(s["address"] + s["size"] for s in allocated if 0x20000000 <= s["address"] < 0x20004000)
    if stack - ram_end < 4096:
        raise ValueError("Less than 4 KiB available for foreground stack")
    for irq in (37, 38):
        handler = struct.unpack_from("<I", image, (16 + irq) * 4)[0]
        if not (handler & 1 and FLASH_BASE <= handler & ~1 < FLASH_BASE + len(image)):
            raise ValueError(f"Invalid USART IRQ {irq}")
    return bytes(image), allocated, stack - ram_end


def package_binary(payload, template=V2_HEADER):
    header = bytearray(template[:80])
    if len(header) != 80 or header[:7] != b"BaoFeng" or header[16:22] != b"BF_5RH" or header[48:56] != b"V2.0.0.0":
        raise ValueError("Expected PRO V2 container header")
    if not payload or len(payload) > FLASH_LIMIT:
        raise ValueError("Invalid image length")
    padded = payload + b"\xff" * (-len(payload) % 4096)
    struct.pack_into(">I", header, 64, len(padded))
    return bytes(header) + bytes(b ^ 0xc8 for b in padded)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    command = ["cargo", "rustc", "--manifest-path", str(ROOT / "firmware-pro/radio/Cargo.toml"),
               "--locked", "--release", "--target", "thumbv7m-none-eabi", "--bin", "pro-radio", "--",
               "-C", "link-arg=-Tlink.x", "-C", f"link-arg=-Map={OUT / 'kernel.map'}"]
    result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (OUT / "build.log").write_text(result.stdout, encoding="utf-8")
    if result.returncode:
        raise RuntimeError(result.stdout)
    elf = ROOT / "firmware-pro/radio/target/thumbv7m-none-eabi/release/pro-radio"
    payload, sections, stack_free = flatten_elf(elf.read_bytes())
    arena = next(s for s in sections if s["name"] == ".uninit")
    if arena["address"] != 0x20000800 or arena["size"] != 8192:
        raise ValueError("Overlay arena moved: review ABI generation and rebuild all apps before release")
    package = package_binary(payload)
    stem = "UV-5RH_PRO_0.14.6_RX_FIXES"
    (OUT / f"{stem}.bin").write_bytes(payload)
    (OUT / f"{stem}.dat").write_bytes(package)
    (OUT / f"{stem}.elf").write_bytes(elf.read_bytes())
    subprocess.run(["cargo", "run", "--manifest-path", str(ROOT / "firmware-pro/Cargo.toml"),
                    "-p", "pro-hardware-core", "--example", "boot_tune_vector", "--", str(OUT / "startup_tune.bin")],
                   cwd=ROOT, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    tune = (OUT / "startup_tune.bin").read_bytes()
    source_hashes = {str(p.relative_to(ROOT)).replace("\\", "/"): hashlib.sha256(p.read_bytes()).hexdigest()
                     for base in ("firmware-pro/radio/src", "firmware-pro/radio/abi", "firmware-pro/gps-core", "firmware-pro/hardware-core")
                     for p in (ROOT / base).rglob("*") if p.is_file() and "target" not in p.parts}
    source_hashes.update({str(p.relative_to(ROOT)).replace("\\", "/"): hashlib.sha256(p.read_bytes()).hexdigest()
                          for p in (ROOT / "firmware-pro/radio").iterdir() if p.name in ("Cargo.toml", "Cargo.lock", "memory.x", "build.rs")})
    metadata = {
        "version": "0.14.6", "purpose": "UV-5RM 2026-12-20 receive fixes: real BK4829 AM demodulator/filter/AGC, AFC off in all modes, tighter narrow RF filter, AGC reset on every app exit, no mic sampling with RX audio open",
        "installed": False, "hardware_validated": False, "required_loader": "V2_00_00",
        "startup_tune": {"file": "startup_tune.bin", "sha256": hashlib.sha256(tune).hexdigest(), "notes": 10, "pitches": "C#6 F#5 F#5 C#6 F#5 F#5 C#6 F#5 D6 F#5", "note_ms": 250, "repeat_count": 1, "gap_ms": 8, "boot_budget_ms": 3500, "controls": "Apply configure_boot_tune.py after flashing; existing BOOTSND controls playback"},
        "aprs_defaults": {"enabled": False, "station": "UV5RH-1", "callsign": "", "interval_seconds": 300, "report_channel": "current", "power": "low", "path": "direct"},
        "aprs_storage": {"logical_sector": "0x19b000", "physical_sector": "0x1f9000", "bytes": 4096, "write_policy": "claim only if uniformly erased, uniformly zero-filled, or an existing valid APR1/APR2 record; never at boot or per beacon"},
        "binary_bytes": len(payload), "package_bytes": len(package), "static_ram_to_stack_bytes": stack_free,
        "flash_origin": hex(FLASH_BASE), "ram_budget": 16384,
        "target": "thumbv7m-none-eabi", "clock_hz": 64_000_000, "fallback_clock_hz": 8_000_000,
        "binary_sha256": hashlib.sha256(payload).hexdigest(), "package_sha256": hashlib.sha256(package).hexdigest(),
        "package": f"{stem}.dat", "sections": sections,
        "enabled": ["Channel/side memory saved 2 s after the selection settles, deferred during TX and scan", "RX green indicator BK4829 GPIO1 (stock squelch 0x08014506/0x08014b10, owner-confirmed on 0.14.3) and TX red indicator BK4829 GPIO2 (stock TX indicator callback 0x08018418)", "Separate APRS callsign as AX.25 source and device ID in report text; legacy ID fallback", "Owner-approved C#6 F#5 F#5 C#6 F#5 F#5 C#6 F#5 D6 F#5 once, exact 120 BPM eighth-note timing", "Settings/Channel Manager/Apps/Text/GPS/APRS launcher", "1200 baud Bell 202 AX.25 position beacon TX; off by default; UV5RH-1", "Reaper boot/menu artwork with orange accents", "Smooth DAC backlight fade with3.5-second total boot budget", "Read-only boot timing diagnostic", "GPS page with lower-side shortcut and saved15-minute UTC offset", "Fix-gated main clock and stock PRO voltage calculation", "TX generator cleanup and mic-free roger tail", "interrupt GPS reception with deferred parsing",
                    "GPS UTC clock and live observer-coordinate API", "PRO LCD and RF two-wire drivers",
                    "receiver/keypad test", "PLUS CPS handshake, CRC frames and read adapter",
                    "physical NOR backup and hardware status", "Protected custom storage after explicit verified migration", "Measured front-key mapping and separate side-key detection", "PC0 battery ADC and PRO stock bar thresholds", "Qualified PTT diagnostic and read-only PRO PA preview", "Calibrated voice/VOX/app TX across stock calibration bands, normal user TXINH/FLOCK/TOT controls", "MIC GAIN five-bit control with voice-tested default31", "Validated release tail55.1Hz with factoryC4D8 gain and300ms hold", "GPS parser service during long LCD drawing and separate error counters", "TEXT first quick option sends live GPS location", "System device ID with case-preserving TEXT signatures", "TEXT keypad reference removed; all ten saved quick texts preserved",
                    "AM through the BK4829 AM demodulator (REG31 bit0, REG42/2A, 0x43=0x345C, AM AGC) at calibrated volume", "AFC disabled in every mode (REG73 bit4)", "Narrow RF filter step 2 (0x43=0x2048)", "Fixed AGC released whenever an app exits", "Mic level not sampled while receive audio is open"],
        "disabled": ["PC arming commands (not used by normal voice/apps)",
                     "VOX measurement", "Flashlight output (stock PA7 identified, not driven)",
                     "Writes to factory data, calibration and the metadata tail"],
        "limitations": ["GPS, LCD, CPU, RF ID and NOR reads were validated with earlier PRO kernels",
                        "Voltage exactly follows published PRO stock routine with0.1V resolution; no independent meter measurement",
                        "Owner validated voice/TEXT TX, audio, GPS key and voltage on0.10.1; carried into0.11",
                        "Owner confirmed corrected LCD idle-off/startup fade on0.12.2; retained unchanged",
                        "APRS is beacon transmit only; no APRS receive decoder, digipeater or IGate",
                        "APRS physical oscillator/deviation, cycle-counter timing and over-air interoperability still require radio testing",
                        "PRO factory calibration and owner voice checks are retained; power/deviation/spectral output are not independently measured",
                        "Pre-migration stock channel view is RX-only; host preserves this snapshot separately",
                        "Existing apps require matching ABI hash and overlay arena; validate compatibility before installing",
                        "Original v1_0_09 executable is unavailable; configuration backup is not executable recovery"],
        "source_sha256": source_hashes,
    }
    (OUT / "manifest.json").write_text(json.dumps(metadata, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({k: v for k, v in metadata.items() if k not in ("source_sha256", "sections")}, indent=2))


if __name__ == "__main__":
    main()
