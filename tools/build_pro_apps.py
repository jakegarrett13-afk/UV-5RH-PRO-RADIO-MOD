"""Build the nine PLUS apps for the PRO's Cortex-M3 and actual overlay arena.

No serial I/O. Uses the built kernel's ELF/ABI manifest; never the PLUS's
hardcoded RAM link address or prebuilt Cortex-M4 binaries.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import zlib

ROOT = Path(__file__).resolve().parent.parent
RADIO = ROOT / "firmware-pro/radio"
LAYOUT = [
    ("settings.app", "SETTINGS", ["settings/menu", "settings/radio", "settings/system"]),
    ("chanmgr.app", "CHAN MGR", ["chanmgr"]),
    ("searchqt.app", "SEARCH/QT SCAN", ["qtscan2", "search2"]),
    ("spectrum.app", "SPECTRUM", ["spectrum"]),
    ("bandsweep.app", "BAND SWEEP", ["bandsweep"]),
    ("foxhunt.app", "FOX HUNT", ["foxhunt"]),
    ("rptfinder.app", "RPT FINDER", ["rptfind"]),
    ("text.app", "TEXT", ["textapp"]),
    ("fm.app", "FM", ["fm"]),
]


def app_elf(path, origin):
    data = path.read_bytes()
    if data[:7] != b"\x7fELF\x01\x01\x01" or struct.unpack_from("<H", data, 18)[0] != 40:
        raise ValueError("Expected ARM little-endian ELF32")
    shoff, = struct.unpack_from("<I", data, 32)
    size, count, names = struct.unpack_from("<HHH", data, 46)
    sections = [struct.unpack_from("<10I", data, shoff + i * size) for i in range(count)]
    image, end = bytearray(), origin
    for name, kind, flags, address, offset, length, *_ in sections:
        if not flags & 2 or not length:
            continue
        if not origin <= address <= address + length <= origin + 8192:
            raise ValueError(f"Resident overlay outside 8KiB arena: {path.name}")
        end = max(end, address + length)
        if kind == 8:
            continue
        relative = address - origin
        image.extend(b"\0" * max(0, relative + length - len(image)))
        image[relative:relative + length] = data[offset:offset + length]
    entry = None
    for section in sections:
        if section[1] != 2:
            continue
        strings = sections[section[6]][4]
        for i in range(section[5] // 16):
            name, value, *_ = struct.unpack_from("<IIIBBH", data, section[4] + i * 16)
            stop = data.index(b"\0", strings + name)
            if data[strings + name:stop] == b"app_entry":
                entry = value - origin
    if entry is None or not entry & 1 or not 0 <= entry & ~1 < len(image):
        raise ValueError("Invalid app_entry")
    bss = end - origin - len(image)
    if bss < 0:
        raise ValueError("Invalid BSS placement")
    return bytes(image), bss, entry


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--kernel", default="radio-0.2.2")
    args = parser.parse_args()
    kernel = ROOT / "artifacts" / args.kernel
    manifest = json.loads((kernel / "manifest.json").read_text())
    arena = next(s for s in manifest["sections"] if s["name"] == ".uninit")
    if arena["size"] != 8192:
        raise ValueError("Resolve overlay arena symbol explicitly: .uninit has other allocations")
    origin = arena["address"]
    abi = RADIO / "abi/src/lib.rs"
    relative = str(abi.relative_to(ROOT)).replace("\\", "/")
    if hashlib.sha256(abi.read_bytes()).hexdigest() != manifest["source_sha256"][relative]:
        raise ValueError("Kernel ABI source changed; rebuild kernel first")
    build_hash = zlib.crc32(abi.read_bytes()) & 0xffffffff
    out = ROOT / "artifacts" / f"{args.kernel}-apps"
    out.mkdir(parents=True, exist_ok=True)
    target = RADIO / "target/pro-apps"
    built = {}
    report = {"target": "thumbv7m-none-eabi", "kernel": args.kernel,
              "kernel_sha256": manifest["binary_sha256"], "arena_origin": hex(origin),
              "abi_hash": hex(build_hash), "installed": False, "apps": []}
    for slot, (filename, title, paths) in enumerate(LAYOUT):
        body, descriptors, segments = bytearray(), [], []
        for part in paths:
            folder = RADIO / "apps" / part
            name = folder.name
            if part not in built:
                for source in folder.rglob("*.rs"):
                    if re.search(r"0x4800_?[0-9a-fA-F]+",source.read_text(encoding="utf-8")):
                        raise ValueError(f"PLUS GPIO access remains in selected PRO app: {source}")
                script = (folder / "app.x").read_text()
                script = re.sub(r"ORIGIN\s*=\s*0x[0-9a-fA-F]+", f"ORIGIN = {origin:#x}", script)
                link = out / f"{name}.x"
                link.write_text(script, encoding="utf-8")
                command = ["cargo", "rustc", "--manifest-path", str(folder / "Cargo.toml"),
                           "--release", "--target", "thumbv7m-none-eabi", "--target-dir", str(target),
                           "--bin", name, "--", "-C", f"link-arg=-T{link}"]
                result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
                (out / f"{name}.log").write_text(result.stdout, encoding="utf-8")
                if result.returncode:
                    raise RuntimeError(f"{part}:\n{result.stdout}")
                built[part] = app_elf(target / "thumbv7m-none-eabi/release" / name, origin)
            image, bss, entry = built[part]
            body.extend(b"\0" * (-len(body) % 4))
            offset = 108 + len(body)
            body.extend(image)
            descriptors.append(struct.pack("<IIIII", offset, len(image), bss, entry, zlib.crc32(image) & 0xffffffff))
            segments.append({"source": part, "image_bytes": len(image), "bss_bytes": bss, "entry_offset": entry})
        header = struct.pack("<4sIB3x16s", b"OVL1", build_hash, len(paths), title.encode().ljust(16, b"\0"))
        header += b"".join(descriptors) + b"\0" * 20 * (4 - len(descriptors))
        package = header + body
        if len(header) != 108 or len(package) > 32768:
            raise ValueError("Invalid overlay package dimensions")
        (out / filename).write_bytes(package)
        report["apps"].append({"slot": slot, "file": filename, "title": title, "bytes": len(package),
                               "sha256": hashlib.sha256(package).hexdigest(), "segments": segments})
        (out / "manifest.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print(f"{slot}: {title}: {len(package)} bytes, {len(paths)} segments", flush=True)
    print(f"Built nine PRO app packages at arena {origin:#x}; no installation performed.")


if __name__ == "__main__":
    main()

