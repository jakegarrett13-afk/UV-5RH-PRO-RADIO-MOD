"""The 80-byte container header the UV-5RH PRO V2 loader expects.

Every field is a fixed label padded with 0xFF, plus the payload length as a
big-endian word at offset 64, which package builders overwrite. Stock packages
carry exactly these bytes, so no stock firmware file is needed to build.
"""

def _field(text, width=16):
    return text + b"\xff" * (width - len(text))


V2_HEADER = (_field(b"BaoFeng") + _field(b"BF_5RH") + _field(b"V1.0.0.0") + _field(b"V2.0.0.0")
             + bytes([0x00, 0x06, 0x20, 0x00]) + bytes(12))

assert len(V2_HEADER) == 80
