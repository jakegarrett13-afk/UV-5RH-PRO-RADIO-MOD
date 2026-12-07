# PRO firmware source

The active working kernel is `radio/`, independently copied from the preserved
PLUS project. See `../README.md` and `../PORT_STATUS.md` for live hardware status.
It has been built for Cortex-M3 and installed as hardware-test versions0.2,
0.2.1 and0.2.2 with explicit owner authorization. Build0.4 is current; protected migration and settings persistence are verified.

## Components

- `gps-core`: no_std NMEA RMC/GGA parser, coordinates/date/time/altitude/motion,
  checksum/range validation, no-fix and stale-fix handling.14 tests.
- `board-profile`: original experimental GPS register driver and MMIO backend,
  retained as evidence for the GPS-only diagnostic.4 tests.
- `programming-core`: unchanged PLUS handshake/frame model,6 tests against
  frames executed from the original HTML app.
- `hardware-core`: PRO E2/E3 RF transaction sequencing, bounded RX queue,
  RX-only stock-channel adapter, protected custom storage and app UTC conversion
  (seconds since2000), plus PRO battery bar thresholds.13 tests.
- `diagnostic`: installed earlier0.1 GPS-only diagnostic; acquired a real fix.
- `radio`: separate Cargo workspace containing the new kernel and source-only
  PLUS overlay apps. Replaces AT32 PAC/board/clock/RF/LCD/NOR/UART support with
  PRO interfaces. Do not build the inherited overlay configs without porting
  their target and arena addresses. Nine PRO app packages are installed and
  verified by readback; TEXT launch is confirmed.

## Current runtime

The GPS screen is upright and steady. Serial CPS framing and hardware status
work, CPUID is0x412fc230 and RF ID0x4829. SPI NOR is2MiB, JEDEC c46015;
0.2.2 physical reads match the original stock data after fixing stale RX bytes.
The complete2MiB backup is saved. Corrected keys, launcher and TEXT work.
42 channels and nine apps migrated into protected custom storage; all original
factory bytes remain unchanged. CPS settings persist across software reset.

TX remains disabled. Custom NOR writes are enabled only within the commissioned
namespace. Battery PC0/ADC1channel10 responds at about2048 counts (three PRO
stock bars); voltage accuracy is not calibrated. VOX and unmapped indicator/
flashlight outputs remain disabled. Receive audio is confirmed at462.725MHz
and150.000MHz; transmit calibration and remaining app runtime need validation.
Build0.3.1 explicitly starts RX after boot;0.3 required a channel change or
closing an app to activate RX. GPS fix is confirmed on0.4 with zero errors
during a30-second observation. Saved channels/settings and nine app packages
read back correctly after updating SETTINGS slot0. The owner confirms the battery icon and BAT ADC2044RAW.

## Build and checks

```powershell
py tools/build_radio.py
cargo test --manifest-path firmware-pro/Cargo.toml --workspace
cargo clippy --manifest-path firmware-pro/Cargo.toml -p pro-hardware-core --all-targets -- -D warnings
py -m unittest discover -s tools -p 'test_*.py' -v
```

The radio build uses8MHz HSI and continuous1ms SysTick, the clock path already
proven by the GPS-only diagnostic. GPS IRQ queues bytes; parsing runs in the
foreground during the main loop, delays and CPS sessions. LCD uses one-wire
SPI transmit and cached GPS rows. SWJ remap is written once; UART initialization
must not RMW AFIO_MAPR because unreliable SWJ_CFG readback can restore debug
functions on the RF and NOR pins.

`build_radio.py` does not access serial ports. It checks ELF/vector placement,
124KiB application budget,16KiB RAM and at least4KiB static-to-stack space,
then writes a V2 XOR-C8 package plus source hashes. It regenerates the build
manifest, so do not rebuild over an installed artifact's validation record
without preserving that record or incrementing its version.
