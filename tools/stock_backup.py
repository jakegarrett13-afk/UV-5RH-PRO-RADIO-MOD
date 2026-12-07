# SPDX-License-Identifier: GPL-3.0-or-later
"""Read-only 5RH Pro GPS clone backup. No firmware or memory upload support.

Protocol reference: steinbrueckri/chirp, baofeng-5rh-gps branch,
chirp/drivers/baofeng_5rh_pro.py (GPL-3.0-or-later).
Run with stock firmware on its normal screen: py tools/stock_backup.py COM5
The 48 KiB image is configuration data, NOT executable firmware recovery.
"""
import argparse
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import sys
import time

ANNOUNCE = bytes(12) + b"\xff" * 4
SYNC = b"PROGRAM\x00"
PASSWORD = b"\xff" * 8
INFO = b"INFORMATION"
END = b"END\x00"
IMAGE_SIZE = 49152
BLOCK_SIZE = 4096


def read_frame(offset):
    if offset not in range(0, IMAGE_SIZE, BLOCK_SIZE):
        raise ValueError("Read address outside the known configuration image")
    return bytes((0x52, offset >> 8, offset & 255, 0))


ALLOWED = frozenset((ANNOUNCE, SYNC, PASSWORD, INFO, b"R", END)) | frozenset(
    read_frame(offset) for offset in range(0, IMAGE_SIZE, BLOCK_SIZE)
)


class Reader:
    def __init__(self, port):
        self.port = port
        self.trace = []

    def send(self, packet):
        if packet not in ALLOWED:
            raise ValueError("Refused packet outside read-only protocol allowlist")
        self.trace.append({"tx": packet.hex(), "baud": self.port.baudrate})
        if self.port.write(packet) != len(packet):
            raise RuntimeError("Short serial write")
        self.port.flush()

    def receive(self, length, timeout=6):
        data = bytearray()
        deadline = time.monotonic() + timeout
        while len(data) < length and time.monotonic() < deadline:
            data.extend(self.port.read(length - len(data)))
        self.trace.append({"rx_length": len(data), "expected_length": length,
                           "rx_prefix": data[:32].hex()})
        if len(data) != length:
            raise RuntimeError(f"Short response: {len(data)}/{length} bytes")
        return bytes(data)

    def ack(self):
        reply = self.receive(1)
        if reply != b"A":
            raise RuntimeError(f"Radio refused read-only handshake: {reply.hex()}")

    def connect(self):
        for baud in (115200, 19200):
            self.port.baudrate = baud
            self.port.reset_input_buffer()
            self.send(ANNOUNCE)
            try:
                reply = self.receive(1, timeout=1)
            except RuntimeError:
                reply = b""
            if reply == b"A":
                break
            time.sleep(1)
        else:
            raise RuntimeError("No GPS stock-protocol response at 115200 or 19200")
        self.send(SYNC)
        self.ack()
        self.send(PASSWORD)
        self.ack()
        self.send(INFO)
        model = self.receive(16)
        print(f"Model bytes: {model.hex()} ({decode_string(model)})", flush=True)
        self.send(b"R")
        self.ack()
        return model

    def download(self):
        image = bytearray()
        for offset in range(0, IMAGE_SIZE, BLOCK_SIZE):
            frame = read_frame(offset)
            self.send(frame)
            response = self.receive(4 + BLOCK_SIZE)
            # This unit returns W + the requested address for read payloads.
            # W is accepted only on RECEIVE; outbound W is still forbidden.
            if response[:4] not in (frame, b"W" + frame[1:]):
                raise RuntimeError(f"Unexpected block header at {offset:#06x}: {response[:4].hex()}")
            image.extend(response[4:])
            print(f"Read {len(image)}/{IMAGE_SIZE}", flush=True)
        self.send(END)
        self.ack()
        return bytes(image)


def decode_string(data):
    return data.split(b"\xff", 1)[0].split(b"\x00", 1)[0].decode("gb2312", "replace")


def describe(image):
    if len(image) != IMAGE_SIZE:
        raise ValueError("Incomplete configuration image")
    return {
        "firmware_version": decode_string(image[0x50:0x58]),
        "hardware_version": decode_string(image[0x58:0x60]),
        "program_date": decode_string(image[0x60:0x70]),
        "bytes": len(image),
        "sha256": hashlib.sha256(image).hexdigest(),
        "contains_executable_firmware": False,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port")
    parser.add_argument("--output", type=Path, default=Path("backups"))
    args = parser.parse_args()
    import serial
    stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S_%fZ")
    folder = args.output / stamp
    folder.mkdir(parents=True, exist_ok=False)
    reader = None
    report = {"port": args.port, "timestamp_utc": stamp, "success": False}
    try:
        with serial.Serial(args.port, 115200, timeout=0.1, write_timeout=2,
                           rtscts=False, xonxoff=False, dsrdtr=False) as port:
            reader = Reader(port)
            model = reader.connect()
            report["model"] = decode_string(model)
            report["model_hex"] = model.hex()
            report["baud"] = port.baudrate
            image = reader.download()
        (folder / "stock_configuration.bin").write_bytes(image)
        report.update(describe(image))
        report["success"] = True
        print(json.dumps(report, indent=2), flush=True)
        print(f"Configuration backup saved to {folder.resolve()}")
        return 0
    except (serial.SerialException, OSError, RuntimeError, ValueError) as error:
        report["error"] = str(error)
        print(f"Read failed: {error}", file=sys.stderr)
        return 1
    finally:
        if reader is not None:
            report["trace"] = reader.trace
        (folder / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    sys.exit(main())
