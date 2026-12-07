# UV-5RH PRO Radio Mod

Custom firmware for the **Baofeng UV-5RH PRO** (AIR32 Cortex-M3 + BK4829 RF chip, with GPS).
It ports the [UV-5RM PLUS Radio Mod](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod)
firmware, which is included in full in [`UV-5RM-PLUS/`](UV-5RM-PLUS/) and is itself built on [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open),
to the PRO's different board: a new MCU, LCD, NOR flash, keypad and RF drivers, plus GPS and APRS.

> **Flashing is at your own risk and cannot be undone.** No verified copy of the factory
> v1_0_09 firmware exists, so there is no known way back to stock, and CHIRP stops working
> once the radio is converted. This has been run on two radios. Each radio's factory
> calibration is kept in place and never copied between units.

**Current release: 0.14.5**, running on two radios and confirmed by the owner on both.

| File | SHA-256 |
|---|---|
| [`artifacts/radio-0.14.5/UV-5RH_PRO_0.14.5_CHANNEL_MEMORY.dat`](artifacts/radio-0.14.5/) | `61f08c51db5dd89e8991e2825876c7635fb50d9aab0f61923ba5f3b5edc746a8` |

## Features

| Feature | What it does |
|---|---|
| **Main menu** | Settings, Channel Manager, Apps, Text, GPS and APRS |
| **Apps** | Search/QT scan, Spectrum, Band Sweep, Fox Hunt, Repeater Finder and FM radio |
| **TEXT** | Short messages between radios, with delivery confirmation and ten quick texts. The first quick text sends your live GPS position |
| **GPS** | Fix status, position and UTC clock, with a saved local time offset in 15-minute steps. The main-screen clock appears once there is a fix |
| **APRS** | 1200-baud AX.25 position beacons, automatic or on demand. Off by default |
| **Channel memory** | The selected channel and A/B side are saved 2 s after you stop changing them, so they survive a power cycle (the PRO has no soft power switch) |
| **RX/TX LEDs** | Green lights while receiving, red while transmitting, driven through the BK4829 GPIO pins as the stock firmware does |
| **Look and feel** | Reaper boot and menu artwork, a smooth backlight fade, and a configurable startup tune. The boot budget is 3.5 s |
| **Transmit** | Calibrated voice/VOX/app TX using each radio's own factory calibration. Normal TX inhibit, frequency lock and timeout controls apply |

### APRS options

- **Beacons:** off by default. MENU toggles automatic reports.
- **Interval:** 30 s, 1, 2, 5 or 10 minutes. The default is 5 minutes.
- **Report channel:** *Current* uses the main side's receive frequency, simplex. Repeater offsets and subaudio are not applied.
  - Or enter a custom frequency as seven digits: `1443900` means 144.3900 MHz.
- **Device ID:** a label of up to nine characters. The default is `UV5RH-1`.
- **Callsign:** 1–6 letters and digits, plus an optional SSID from 0 to 15. It becomes the AX.25 source address.
  - When a callsign is set, the device ID moves into the comment as `ID:<label>`.
- **Path:** Direct, WIDE1-1, WIDE2-1, or WIDE1-1,WIDE2-1.
- **Power:** Low, Medium or High, set separately from voice power. **Symbol:** person, car or home.
- **TX delay:** 100, 200, 300 or 500 ms.
- **Send now:** queues a single beacon.

Beacons need a fresh GPS fix. They wait while the radio is receiving, PTT is held or a scan is running. If the channel is busy, the beacon retries after 5 s.

APRS receive, digipeating and internet gating are not implemented. The packets have been decoded by Dire Wolf from synthetic audio, but RF deviation and spectrum have not been measured.

## Hardware notes

- **MCU:** AIR32 (Cortex-M3).
  - GPS is on USART2, the LCD on SPI2, and the 2 MiB NOR flash (GT25Q16A) on SPI3.
- **RF:** BK4829, on a bit-banged two-wire bus (PA14/PC15).
  - REG 0x33 is the chip's GPIO register.
  - GPIO1 drives the green RX LED and GPIO2 the red TX LED.
  - GPIO3–6 switch the band filters.
- **Programming:** CH340 serial at 115200 baud.
- **Bootloader:** a V2 loader (`V2_00_00`). To enter update mode, power on while holding **PTT and both side buttons**.
- **Factory data and calibration live in NOR.** The firmware treats it as read-only, and custom settings sit in separate wear-leveled records.

More detail is in [`research/HARDWARE_RESEARCH.md`](research/HARDWARE_RESEARCH.md) and the other `research/*.md` evidence files.

## Repository layout

| Path | Contents |
|---|---|
| `firmware-pro/radio/` | The radio kernel (Rust, `thumbv7m-none-eabi`) and the overlay apps |
| `firmware-pro/hardware-core/` | Host-testable logic, including RF sequencing, APRS/AFSK, storage, LEDs and channel memory |
| `firmware-pro/gps-core/` | `no_std` NMEA parser |
| `firmware-pro/programming-core/` | PC programming protocol |
| `firmware-pro/text-simulator/` | Host simulator for the TEXT protocol |
| `tools/` | Python build, flash, commissioning and diagnostic scripts, with their tests |
| `tools/vendor/fw_updater.py` | The V2 bootloader flasher (public domain, from kholdfuzion/Baofeng-5RHPRO-RE) |
| `artifacts/radio-0.14.5/` | The current release |
| `artifacts/radio-0.14.2/`, `radio-0.14.2-apps/`, `radio-0.14.1/`, `radio-0.11/` | Kernel, apps, settings template and Reaper logo used to commission a stock radio |
| `artifacts/` (other) | Every earlier build from 0.2 on, with manifests, reports and flash receipts |
| `UV-5RM-PLUS/` | The complete UV-5RM PLUS Radio Mod: source, ready-to-flash firmware, apps and flashing guide (see below) |
| `UV Channels.html` | Browser-based channel programming app |
| `research/` | Hardware notes, evidence files and offline analysis of the stock firmware |
| `backups/`, `radios/` | NOR backups and commissioning records from the two development radios (reference only; never write them to another radio) |
| `Reaper.png` | Source image for the boot logo |
| `PORT_STATUS.md` | Full development log, one section per version |

## Building

You need:

- Rust with the `thumbv7m-none-eabi` target.
- Python 3 with `pyserial` (`py -m pip install pyserial`).

Everything else is in this repo.

```powershell
rustup target add thumbv7m-none-eabi

py tools/build_radio.py                     # writes artifacts/radio-0.14.5/
cargo test --manifest-path firmware-pro/Cargo.toml --workspace
cargo clippy --manifest-path firmware-pro/Cargo.toml -p pro-hardware-core --all-targets -- -D warnings
py -m unittest discover -s tools -p "test_*.py"
```

`artifacts/radio-0.14.5/manifest.json` records the SHA-256 of every source file the release was built from, plus the binary and package hashes. A test (`tools/test_pro_container.py`) checks that repackaging the release binary reproduces the published `.dat` exactly.

**Rebuilding elsewhere won't match the published hash.** Rust mixes the folder location of the shared crates into symbol names, and the linker orders code by those names. So a build in a different folder produces the same code in a different layout, with a different SHA-256. The published `.dat` is the build that was tested on the radios: flash it unless you're changing the code. If you flash your own build, pass its SHA-256 (from the new `manifest.json`) to `install_test_build.py`.

To rebuild the overlay apps: `py tools/build_pro_apps.py --kernel radio-0.14.2`.

### Optional tools

`py tools/setup_tools.py` downloads two GPL-2.0 tools into `.tools/` from their official sources:

- **Dire Wolf 1.8.1:** for `tools/check_aprs_vectors.py`, which decodes the APRS test audio.
- **Unicorn 2.1.4:** for the `tools/emulate_*.py` research scripts.

Neither is needed to build or flash. The `emulate_pro_calibration.py` script also needs the stock Baofeng firmware from [kholdfuzion/Baofeng-5RHPRO-RE](https://github.com/kholdfuzion/Baofeng-5RHPRO-RE), cloned into `research/Baofeng-5RHPRO-RE/`.

## Flashing

**Radios already running this firmware:** put the radio in update mode, then run:

```powershell
py tools/install_test_build.py 0.14.5 --expected-sha256 61f08c51db5dd89e8991e2825876c7635fb50d9aab0f61923ba5f3b5edc746a8 --port COM5
```

The tool refuses a package whose hash doesn't match. Settings, channels, apps and calibration are left untouched.

To check a radio afterwards without transmitting:

```powershell
py tools/general_tx_check.py --kernel radio-0.14.5 --timing --boot --screen --aprs --port COM5
```

### Converting a stock radio

A stock radio is converted in six steps. Pick a unit name for it, such as `radio-03`. Each step checks the one before, and nothing is written to the factory data or calibration. Between steps, wait about 5 s after the radio restarts.

1. **Back up the stock configuration** with the radio on and running stock firmware:
   ```powershell
   py tools/stock_backup.py COM5 --output backups/radio-03-stock
   ```
2. **Flash the 0.14.2 commissioning kernel.** Put the radio in update mode, then run:
   ```powershell
   py tools/install_test_build.py 0.14.2 --prebuilt --expected-sha256 a3fe0c66ff2baab3d3371a58ec55d2dfebc5bd7f7852c758c195d3a9fd985fec --port COM5
   ```
   `--prebuilt` flashes the published package as-is. Its SHA-256 is still checked, but the source in this repo has moved on since 0.14.2.
   Then power on normally. Transmit stays inhibited until commissioning finishes.
3. **Back up the whole 2 MiB NOR flash** to `radios/radio-03/`. This takes a few minutes and writes nothing to the radio:
   ```powershell
   py tools/commission_new_radio.py backup --unit radio-03 --stock backups/radio-03-stock/<timestamp>/stock_configuration.bin --port COM5
   ```
4. **Prepare the plan** offline. This converts the radio's own channels and prints a `plan_sha256`:
   ```powershell
   py tools/commission_new_radio.py prepare --unit radio-03
   ```
   The radio's TEXT signature (device ID) starts as `UV-5RH`. To use your own name, add `--device-id YOURNAME` (up to 12 characters, no spaces).
5. **Apply the plan.** This installs the channels, the nine apps, the Reaper logo and the settings, verifies the factory data is unchanged, and then enables transmit:
   ```powershell
   py tools/commission_new_radio.py apply --unit radio-03 --expected-plan-sha256 <plan_sha256> --port COM5
   ```
6. **Update to 0.14.5** with the `install_test_build.py` command above.

To change the TEXT signature later, run `py tools/configure_device_id.py --name YOURNAME --port COM5`, or edit it in Settings on the radio. The APRS device ID (default `UV5RH-1`) and callsign are separate, and are set in the APRS menu.

Keep `radios/<unit>/` safe. It is that radio's only full backup and can't be recreated. The `backups/` and `radios/` folders in this repo belong to the two development radios: they are reference copies, never to be written to your radio.

## UV-5RM PLUS firmware (included)

[`UV-5RM-PLUS/`](UV-5RM-PLUS/) is a full copy of the
[UV-5RM PLUS Radio Mod](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod) repo, with its
history, so both radios' firmware is in one place:

| Path | Contents |
|---|---|
| [`UV-5RM-PLUS/README.md`](UV-5RM-PLUS/README.md) | PLUS features and how to check that your radio is the right hardware |
| [`UV-5RM-PLUS/FLASHING.md`](UV-5RM-PLUS/FLASHING.md) | Step-by-step flashing guide for the PLUS |
| `UV-5RM-PLUS/UV-5RM Custom Firmware/UV-5RM_PLUS_Custom_Firmware.BF` | Ready-to-flash PLUS firmware |
| `UV-5RM-PLUS/UV-5RM Custom Firmware/apps/` | PLUS app packages |
| `UV-5RM-PLUS/UV-5RM Custom Firmware/firmware-source/` | PLUS source code, which the PRO port started from |
| `UV-5RM-PLUS/UV-5RM_PLUS_Channels.html` | PLUS channel programming app |

> **The PLUS and PRO files are not interchangeable.** The `.BF` file and apps in `UV-5RM-PLUS/`
> are for the **UV-5RM PLUS (5RHNRF hardware) only**. Never flash them on a UV-5RH PRO, and never
> flash the PRO files in `artifacts/` on a PLUS. The boards use different chips.

To pull in later changes from the PLUS repo:

```powershell
git subtree pull --prefix=UV-5RM-PLUS https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod.git main
```

## Credits and license

- [bf-5rh-firmware-open](https://github.com/sophiel-meow/bf-5rh-firmware-open): the open firmware this work is based on.
- [UV-5RM PLUS Radio Mod](https://github.com/jakegarrett13-afk/UV-5RM-PLUS-Radio-Mod) (`UV-5RM-PLUS/`): the PLUS firmware this is ported from.
- [kamilsss655/uv-k5-firmware-custom](https://github.com/kamilsss655/uv-k5-firmware-custom): modem settings for the TEXT protocol.
- `research/baofeng_5rh_pro.py`: GPL-3.0 CHIRP driver by Dan, used as the stock programming-protocol reference.
- `research/air32-sdk-reference/`: excerpts from the AIR32 SDK (MIT, license included).
- [kholdfuzion/Baofeng-5RHPRO-RE](https://github.com/kholdfuzion/Baofeng-5RHPRO-RE) (source of the vendored public-domain `fw_updater.py`), [MrJeems/Baofeng_UV-5RM-Pro-GPS](https://github.com/MrJeems/Baofeng_UV-5RM-Pro-GPS) and [stefendy-dotcom/NUSA-UV5RH-PRO-V2-APRS](https://github.com/stefendy-dotcom/NUSA-UV5RH-PRO-V2-APRS): PRO reverse-engineering references.
- [APRS Protocol Reference 1.0.1](https://www.aprs.org/doc/APRS101.PDF) and [Dire Wolf](https://github.com/wb2osz/direwolf): protocol reference and independent decoder.

This project is licensed under the GNU General Public License v3.0; see [LICENSE](LICENSE).
Transmitting requires an appropriate license for the frequencies you use. Check your local regulations.
