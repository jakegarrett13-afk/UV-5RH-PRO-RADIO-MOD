"""Read-only CPS backup client for the PRO 0.2 test kernel, not the GPS-only diagnostic.

No bootloader, erase or upload command is implemented. Full backups require
valid JEDEC identity and an exact match to the pre-flash stock configuration.
"""
import argparse
import datetime
import hashlib
import json
from pathlib import Path
import struct
import time

ROOT = Path(__file__).resolve().parent.parent
HANDSHAKE = b"PROGRAMBF-5RH"
ALLOWED = {0x48, 0x49, 0x44, 0x64, 0x52, 0x45, 0x50, 0x4b, 0x51, 0x54, 0x55, 0x56}
EXPECTED_CONFIG_SHA256 = "49f995385b29f3fdc5a5449e31cf74aa6b37ef8ea1f9b2135b34a25c15bc4483"


def crc16(data):
    crc = 0
    for b in data:
        crc ^= b << 8
        for _ in range(8):
            crc = ((crc << 1) ^ (0x1021 if crc & 0x8000 else 0)) & 0xffff
    return crc


def frame(cmd, addr=0):
    if cmd not in ALLOWED or not 0 <= addr <= 65535:
        raise ValueError("Only bounded read/status/session-end requests are allowed")
    if cmd == 0x50 and addr > 3:
        raise ValueError("Only the four fixed read-only SPI configurations are allowed")
    if (cmd == 0x51 and addr > 2) or (cmd == 0x4b and addr > 7) or (cmd == 0x54 and addr > 2) or (cmd in (0x48, 0x55, 0x56) and addr != 0):
        raise ValueError("Only the fixed calibration/key diagnostic selections are allowed")
    body = struct.pack(">BHH", cmd, addr, 0)
    return b"\xa6" + body + struct.pack(">H", crc16(body))


def exact(port, size):
    out = bytearray()
    while len(out) < size:
        part = port.read(size - len(out))
        if not part:
            raise RuntimeError(f"Serial timeout: {len(out)}/{size} bytes")
        out.extend(part)
    return bytes(out)


def response(port, cmd, addr):
    header = exact(port, 6)
    if header[0] != 0xa6:
        raise RuntimeError("Unexpected CPS header; this requires the PRO 0.2 kernel")
    got_cmd, got_addr, size = struct.unpack(">BHH", header[1:])
    if size > 512:
        raise RuntimeError("Oversized response")
    payload = exact(port, size)
    received_crc, = struct.unpack(">H", exact(port, 2))
    if crc16(header[1:] + payload) != received_crc:
        raise RuntimeError("Response CRC mismatch")
    if got_addr != addr or got_cmd != cmd:
        raise RuntimeError(f"Unexpected response {got_cmd:#x} at {got_addr:#x}")
    return payload


class Reader:
    def __init__(self, port):
        self.port = port

    def connect(self):
        self.port.reset_input_buffer()
        self.port.write(HANDSHAKE)
        if exact(self.port, 1) != b"\x06":
            raise RuntimeError("PRO CPS handshake not acknowledged")

    def request(self, cmd, addr=0):
        self.port.write(frame(cmd, addr))
        return response(self.port, cmd, addr)

    def status(self):
        data = self.request(0x49)
        if len(data) != 32 or data[:4] != b"PRO2":
            raise RuntimeError("Not the PRO 0.2 hardware-test kernel")
        manufacturer, memory_type, exponent = data[4:7]
        capacity = 1 << exponent if 0x14 <= exponent <= 0x18 else None
        return {"jedec_id": data[4:7].hex(), "flash_responding": bool(data[7]),
                "flash_capacity": capacity, "cpuid": hex(struct.unpack_from("<I", data, 8)[0]),
                "gps_bytes": struct.unpack_from("<I", data, 12)[0],
                "gps_errors": struct.unpack_from("<I", data, 16)[0],
                "rf_chip_id": hex(struct.unpack_from("<H", data, 20)[0]),
                "gps_enabled": bool(data[22]), "gps_fix": bool(data[23]),
                "tx_inhibited": bool(data[24] & 1), "nor_read_only": bool(data[24] & 2),
                "adc_unvalidated": bool(data[24] & 4), "spi_read_mode": data[25], "storage_protocol": data[26],
                "battery_raw": struct.unpack_from("<H", data, 28)[0] if data[27] == 1 and data[31] == 1 else None,
                "battery_bars": data[30] if data[27] == 1 and data[31] == 1 else None,
                "jedec_valid": manufacturer not in (0, 255) and memory_type not in (0, 255) and capacity is not None}

    def read_range(self, start, size, progress=None):
        if start < 0 or start % 512 or size <= 0 or size % 512 or start + size > 0x1000000:
            raise ValueError("Raw reads must be aligned and fit the 24-bit NOR address range")
        image = bytearray()
        for offset in range(start, start + size, 512):
            block = self.request(0x64, offset // 512)
            if len(block) != 512:
                raise RuntimeError("Short NOR block")
            image.extend(block)
            if progress:
                progress(len(image), size)
        return bytes(image)


def main():
    import serial
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", nargs="?", default="COM5")
    parser.add_argument("--full", action="store_true", help="Back up physical NOR after verifying the stock configuration")
    parser.add_argument("--spi-mode", type=int, choices=[0,1,2,3], help="0 hardware mode3, 1 hardware mode0, 2 software mode0, 3 software mode3")
    args = parser.parse_args()
    stamp = datetime.datetime.now(datetime.timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    out = ROOT / "backups" / f"pro-kernel-{stamp}"
    out.mkdir(parents=True)
    report = {"port": args.port, "success": False, "full_backup": args.full, "read_only": True}
    try:
        with serial.Serial(args.port, 115200, timeout=5, write_timeout=5) as port:
            reader = Reader(port)
            reader.connect()
            if args.spi_mode is not None:
                reader.request(0x50, args.spi_mode)
            report["hardware"] = status = reader.status()
            print(json.dumps(status, indent=2), flush=True)
            if args.full:
                if not status["jedec_valid"] or not status["flash_responding"] or not status["nor_read_only"]:
                    raise RuntimeError("Valid, responding read-only NOR identity is required before backup")
                original = reader.read_range(0, 49152)
                digest = hashlib.sha256(original).hexdigest()
                report["configuration_sha256"] = digest
                (out / "configuration_verification.bin").write_bytes(original)
                if digest != EXPECTED_CONFIG_SHA256:
                    raise RuntimeError("NOR read does not match the saved stock configuration; investigate mapping first")
                last_print = time.monotonic()
                def progress(done, total):
                    nonlocal last_print
                    if time.monotonic() - last_print >= 15:
                        print(f"Reading {done}/{total} bytes", flush=True)
                        last_print = time.monotonic()
                image = reader.read_range(0, status["flash_capacity"], progress)
                if image[:49152] != original:
                    raise RuntimeError("Full backup prefix changed during read")
                (out / "external_nor.bin").write_bytes(image)
                report["nor_sha256"] = hashlib.sha256(image).hexdigest()
                report["nor_bytes"] = len(image)
            reader.request(0x45)  # Same normal application reset as the HTML app.
            report["success"] = True
    finally:
        (out / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(f"Saved {out}")


if __name__ == "__main__":
    main()
