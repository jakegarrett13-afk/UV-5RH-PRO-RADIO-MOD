# PRO0.4 battery hardware test

Installed onCOM5; loader acknowledged all72 blocks and final checksum.
Normal restart and SETTINGS slot0 update completed. All42 channels, settings
and nine app packages read back correctly. GPS held its fix for30seconds with
zero reception errors. Battery reads 2047..2049 counts (three bars).
Owner confirms battery bars look good and BAT ADC2044RAW. Voltage is not calibrated.
Monitor audio and RX at462.725MHz/150.000MHz were confirmed on0.3.1.

Package: UV-5RH_PRO_0.4_RX_BATTERY_TEST.dat
SHA256: 3bf91731f9058e6796ed77a3ed44ea635b81be444b1deaf431736d787ba1c62f

Adds PC0/ADC1channel10 battery reads, using published PRO initialization and
12-bit bar thresholds1608/1840/1968/2064. Calibration/conversion waits are
bounded. A failed read displays BAT? rather than an empty/full battery.
The icon redraws only when its displayed state changes. No voltage scale is
assumed. ADC status is included in the existing32-byte hardware-status response.
The stock-family evidence is research/pro_battery_mapping.json; the input responds on this radio.
Icon/SETTINGS UI is confirmed; battery-voltage accuracy remains unverified.

SETTINGS changes BATCAL to read-only BAT ADC; it displays raw readings without
offering the unvalidated PLUS voltage calibration. Only slot0 changes. The
other eight packages are byte-identical, with the same arena0x200006e0 and
ABI0x7588dc5a. A bounded host updater backs up the existing SETTINGS slot and
verifies all32KiB after replacement. No channel/settings reset is needed.

Checks: kernel vector/flash/RAM checks passed;70,460 raw bytes,72blocks and
6,432 bytes static-to-stack.13 hardware-core tests, Clippy with warnings denied,
and28 Python tests passed. Inherited kernel warnings remain in build.log.
TX remains inhibited. VOX, unmapped indicators/flashlight, transmit calibration
and GPS/text interoperability remain unfinished.

Install after manual update mode onCOM5:

```powershell
py tools/install_test_build.py 0.4 --expected-sha256 3bf91731f9058e6796ed77a3ed44ea635b81be444b1deaf431736d787ba1c62f --port COM5
```

After normal restart, update the SETTINGS app:

```powershell
py tools/update_pro_settings_app.py --apply --expected-plan-sha256 877899048605b85a82e7dfa1ca622ca99af30a3171880e10ab0d561ecfb96f0b --port COM5
py tools/verify_pro_runtime.py --kernel radio-0.4 --port COM5
```

Do not rerun the original commissioning/migration on the committed device.
