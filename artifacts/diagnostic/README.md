# Temporary GPS diagnostic 0.1

**Installed with explicit approval on December 5, 2026. Runtime serial and GPS reception are confirmed; a position fix is now confirmed using 11 satellites. This is not the final radio firmware.**

The diagnostic tests the candidate Air32-compatible CPU/GPS mapping without
opening the radio. It emits `PRO-DIAG` and GPS status lines on the programming
cable at **115200 baud**. GPS coordinates, when a valid fix is available, are
reported as signed degrees times 10,000,000. It polls GPS at 9600 baud using
candidate PA3 and PB6 active high. The screen may remain black.

It implements no RF/voice, channel programming, display, external flash,
settings, font or calibration access. Its application origin is `0x08001000`;
the stock update-loader region is outside the image. This linker placement is
checked, and the diagnostic is now running on the radio. GPS reception and UTC are
confirmed, with zero observed UART errors. A satellite position fix, altitude, UTC and date are now confirmed. GPS sharing
and full radio functionality are not yet implemented.

| File | Purpose |
|---|---|
| `UV-5RH_PRO_GPS_Diagnostic_0.1.dat` | V2 PRO container for the temporary diagnostic |
| `UV-5RH_PRO_GPS_Diagnostic_0.1.bin` | Raw application, not a whole-device image |
| `manifest.json` | Sizes, vector addresses, checksum and limitations |

The package SHA-256 is:

```text
a4d47373b531ba8daaeae912a1617d28d9755d1f1eb10fd02dbef6e38f189c1d
```

The decoded package payload was checked against the ELF-derived binary and FF
padding. The image is 11,520 bytes, padded to 12,288 in the container, with
initial stack `0x20004000` and reset vector `0x08001401`.

**Installation was explicitly approved and completed.** It replaces the stock executable
application and temporarily removes normal radio functions. The configuration
backups cannot restore executable firmware, and the exact original `v1_0_09`
image has not been located. Other published V2 images are not a verified
restoration of this unit's original software. All 12 programming blocks and the final checksum were acknowledged.
Flash receipts and updater logs are saved in `flash_receipts/`. This is loader
confirmation, not an independent readback or confirmation of runtime GPS operation.

Build source: `../../firmware-pro/diagnostic/`.
Rebuild locally: `py tools/build_diagnostic.py` from the project root.

## Runtime result

See `runtime_validation.json` and `telemetry/` for the captured evidence. The
latest capture contains 10 consecutive `GPS FIX` lines using 11 satellites,
with position, altitude, UTC and date and zero UART errors. Earlier captures
were still searching. No RF or normal radio operation is provided by this image.
