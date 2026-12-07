# UV-5RH PRO GPS firmware port

The current radio runs the **0.4 hardware-test kernel** built from the owner's
UV-5RM PLUS source. This is an active port, not a complete radio release.
GPS reception, CPU identity, RF register access, LCD orientation and serial CPS
communication have now been tested on the connected unit. All42 channels and nine apps are installed in protected custom storage.
Settings persistence and the corrected keypad/launcher/TEXT have been tested.
Receive audio is confirmed at462.725MHz and150.000MHz. Channel power labels
were corrected to preserve stock Low/Mid/High ordering before any TX enable. Build0.4 adds battery
bars using PRO ADC thresholds; voltage calibration remains unfinished. TX is
disabled pending transmit calibration and RF validation.

## Hardware verified on this radio

- COM5, CH340, 115200 baud. Loader `V2_00_00`.
- User startup ID: `5RH-501-NRF B`, `v 1_0_09`, BF / Factory.
- Actual CPUID `0x412fc230`: Cortex-M3 r2p0.
- GPS USART2 PA3 receive, 9600 baud, PB6 power high. The earlier GPS diagnostic
  acquired 10 consecutive fixes using 11 satellites, including altitude/date/UTC.
- RF two-wire register bus PA14/PC15, address E2/E3. Chip ID reads `0x4829`.
- LCD SPI2 PB13/PB15, PB12 CS, PA12 DC, PA8 reset. User confirms upright,
  steady screen after the 0.2.1 display fix. Brightness uses DAC2 on PA5.
- NOR SPI3 PB3/PB4/PB5, PA15 CS. JEDEC `c46015`, capacity 2,097,152 bytes.
  0.2.2 fixes the stale receive-byte offset. Hardware and software SPI reads
  both match the reference stock prefix exactly; the complete2MiB backup is saved.
- Measured PRO keypad mapping is installed; user confirms EXIT,5,MENU and CALL.
- GPS held a fix throughout a30-second observation on0.4, with zero UART errors.
- Battery PC0/ADC1channel10 reads about2048 counts, mapping to three stock PRO
  battery bars. The owner confirms the icon and SETTINGS BAT ADC2044RAW.
- Channels, settings and all nine apps read back correctly after the update.

The actual GPIO wiring is different from the PLUS. Do not install a PLUS
executable or use its calibration addresses on this board.

## Source and build

- `UV-5RM-PLUS/`: the full UV-5RM PLUS repo (originally a 554-file source
  snapshot named `base-uv5rm-plus/`, verified by SHA-256).
  Original desktop project `UV-5RM PLUS`, commit
  `256d6f15bc745c458818eae38c819ea48040a2be`, remains untouched.
- `firmware-pro/radio/`: independent working kernel port, Cortex-M3, 8 MHz HSI,
  conservative 16 KiB RAM budget. Continuous 1 ms SysTick and interrupt GPS queue.
- `firmware-pro/gps-core/`: NMEA navigation parser.
- `firmware-pro/hardware-core/`: tested RF transactions, serial queue, stock
  channel conversion and UTC conversion.
- `firmware-pro/programming-core/`: PLUS wire framing verified against the
  actual unchanged HTML programming app.
- `artifacts/radio-0.4/`: built image, V2 package, ELF, manifest, build log,
  linker map and flash receipts.
- `PORT_STATUS.md`: detailed engineering handoff and current checkpoints.

```powershell
py tools/build_radio.py
cargo test --manifest-path firmware-pro/Cargo.toml --workspace
py -m unittest discover -s tools -p 'test_*.py' -v
```

Component checks cover GPS, RF transactions, protected storage and CPS frames.
The hardware core passed Clippy with warnings denied. The inherited kernel
still emits unused-code and deprecated-pre_init warnings; a successful build
is not full hardware validation.

## Programming app and storage

The same programming app is available as `UV-5RH_PRO_Channels.html`, copied
byte-for-byte from the PLUS page except its window title. It uses the same
`PROGRAMBF-5RH` handshake and A6/CRC16 frames. All42 active factory channels
were converted without name truncation; this snapshot is FM with no tones.
Custom channels/settings and nine Cortex-M3 apps occupy a separate protected
namespace. Full factory-data comparison passed before committing migration.
A temporary CPS backlight-setting change survived reset, then the original
setting was restored and verified after another reset. All nine app packages
were read back; TEXT has been opened on the radio. GPS sharing and full app/RF
interoperability still require work.

Raw physical NOR readback is separate from the compatibility channel view:

```powershell
py tools/pro_readback.py COM5
# --full is only for pre-migration read-only storage; the complete backup exists.
```

Full backup requires valid JEDEC identity and a byte-for-byte match of the
first49,152 bytes to the original stock configuration hash before proceeding.
The reader never sends a flash-program or erase command.

## Preserved stock data and recovery limits

Three original49,152-byte stock configuration reads matched SHA-256:
`49f995385b29f3fdc5a5449e31cf74aa6b37ef8ea1f9b2135b34a25c15bc4483`.
Reference: `backups/20261206T023829_650026Z/stock_configuration.bin`.
These are configuration backups, not executable recovery images. The exact
original `v1_0_09` executable was not found. Public stock packages are different
versions and are not a verified rollback for this unit. The original loader
is outside the linked application region.

## Next checkpoints

Receive audio, GPS and battery UI are confirmed. Build0.5 is prepared for
read-only PA preview/PTT checks and GPS service during drawing. Its PA model
matches emulated stock code; RF output is not measured. Validate PTT and menu
GPS reception, finish PRO TX/audio/remaining outputs and text/location
interoperability. TX remains blocked until
PRO PA/calibration and RF behavior have been verified.
