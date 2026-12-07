# Research with the radio assembled â€” December 5, 2026

The owner prefers not to open the radio. Continue through public teardown
photos, offline firmware analysis, and read-only serial queries. No new serial
commands or radio writes were issued during this research follow-up.

## Public board photos found

Source: [amoxu teardown discussion, issue 10](https://github.com/amoxu/Baofeng-UV-5RM-5RH-RE/issues/10).
The images were downloaded from the issue comments through GitHub's API and
visually inspected. These show another owner's 2024 unit, not the connected
radio. The second picture's PCB marking appears to be `BF-5RH-501 V1.2`.

| Item | Visible marking | Confidence / limitation |
|---|---|---|
| Processor | `XL9951Q`, second line `2404CJW9` | Legible in public photo; no reliable datasheet or underlying chip identity found |
| Radio chip | `FD6818` | Legible in public photo; same broad RF family as PLUS source, but wiring not established |
| GNSS module | `GM36` | Legible in public photo; not yet confirmed on connected radio |

Local images:

- `teardown_1.jpg`: high-resolution component side, processor/RF/GNSS visible.
- `teardown_2.jpg`: other PCB side, board revision marking visible.
- `teardown_9.jpg`: another contributor's Ghidra screenshot, not a board photo.

Provenance is retained in `teardown_issue.json` and `teardown_comments.json`.

## GNSS interface documented

The [GM36 supplier page](https://www.wintec-semi.com/product-77809-68582-180472.html)
identifies an AT6558R-based GNSS module.
The [GM36 user manual](https://atta.szlcsc.com/upload/public/pdf/source/20250605/F1FB3A1701529BB285CE487EEC5D124C.pdf)
describes UART NMEA0183 output and a default rate of 9600 baud, 8N1. This supports
reusing hardware-independent NMEA parsing logic from the owner's UV-32 project.
It does not establish the PRO board's power-control or UART pin connections.

## Offline firmware evidence

Published packages were already obtained from
[kholdfuzion/Baofeng-5RHPRO-RE](https://github.com/kholdfuzion/Baofeng-5RHPRO-RE).
The source's `fwtool.py` documents the 80-byte header and payload XOR `0xC8`.
Payloads were decoded in memory and disassembled using the installed Capstone
library. No updater, downloaded executable, or firmware image was executed.

For **published v1_0_92**, interpreting the code at a candidate application
base of `0x08001000` gives a coherent initialization routine at `0x0800A784`:

- GPIO initialization calls use port base `0x40010800` and pin masks `4` / `8`.
- A serial configuration stores baud value `0x2580` (9600).
- The serial peripheral base is `0x40004400`.
- The corresponding interrupt candidate uses the same peripheral address and
  DMA address `0x4002006C`.

These addresses and masks are consistent with **STM32F1-style GPIOA PA2/PA3
and USART2**. Together with the documented GM36 defaults, this is a useful
GPS-interface candidate. It is not a verified GPS mapping: another serial
function could use 9600 baud, the processor is not identified from this alone,
and the connected radio reports **v1_0_09**, not v1_0_92.

Saved analysis:

- `static_uart_candidates.txt`: candidate vector handlers in published v1/v2 packages.
- `static_uart_literals.txt`: resolved UART register literals in published v1_0_92.
- `static_9600_candidates.txt`: candidate 9600-baud initialization context.
- `static_gps_init_candidate.txt`: GPIO/UART initialization with literal addresses.

The v1 package has initial stack `0x2000FB30`, beyond the PLUS project's
16 KiB RAM range. This is evidence that the published PRO firmware targets a
different memory configuration, not proof of the connected unit's RAM size.

## Exact-version programming reference found

[CHIRP issue 11834](https://chirpmyradio.com/issues/11834) contains reports of
GPS PRO units on `v1_0_09` / `v1_0_0`, including successful clone operations.
[MrJeems/Baofeng_UV-5RM-Pro-GPS](https://github.com/MrJeems/Baofeng_UV-5RM-Pro-GPS)
contains a programming driver, configuration images, menu references, and
serial captures. It was cloned to `UV5RM-Pro-GPS/` for comparison.

The driver proposes GNSS-enable as bit `0x80` at image offset `0x79A3` and
timezone at `0x7998`. These are **external mapping claims**, not yet checked by
controlled changes on this radio. They are configuration offsets, not MCU pin
assignments or an executable GPS driver.

## FCC route checked

The [FCC exhibit index for 2AJGM-5RHPRO](https://fccid.io/2AJGM-5RHPRO)
lists internal photos, schematics, and block diagram as metadata only.
The [manufacturer confidentiality request](https://manuals.plus/m/aec7201cbac4f8c9b72b2cd05d81bc20c9592fedc5431969a8b136fba4765023.pdf)
requests long-term confidentiality for those materials. The filing therefore
did not supply public internal photos or a schematic for this investigation.

## What is still unresolved

- Whether the public PCB and processor correspond to `5RH-501-NRF B` on the
  connected unit, rather than another PRO revision.
- Processor identity, register compatibility, memory sizes, and clock setup.
- GPS power enable, UART routing/remap, and how stock GPS sharing is implemented.
- A matching executable firmware/recovery image for `v1_0_09`.

Next work can remain offline: correlate the public UART candidate with NMEA
parsing and power-control routines, compare published firmware generations,
and inspect exact-version serial/configuration references. The original PLUS
programming interface remains a requirement of the eventual custom firmware.
The photos and these findings do not justify flashing the PLUS image.

## Subsequent findings and implemented source

The deeper analysis tool `tools/analyze_firmware.py` follows Thumb calls and
simple startup trampolines. It indexed 1,188 routine candidates in published
v1_0_92 and 1,470 in v2_0_9. Computed branches may remain unresolved; these are
analysis candidates rather than complete decompilations.

The distinctive clock sequence at `0x08001260` matches the
[Air32F103 SDK RCC extension](https://github.com/openLuat/luatos-soc-air32f103/blob/c10eaeb13dd133f35bc9d8ed1137072897339db2/Libraries/AIR32F10xLib/src/air32f10x_rcc_ex.c).
It uses all three unlock words, the same peripheral addresses and the ROM
function table address. This is substantially stronger family evidence than
the generic STM32-like register addresses. Seven SDK reference files and the
SDK license are saved under `air32-sdk-reference/`.

Both published versions have the same candidate GPS pins and switching:

| Package | UART init | Enable/disable | UART | Switch |
|---|---|---|---|---|
| v1_0_92 | `0x0800A784` | `0x0800815C` | USART2 / PA2 TX, PA3 RX, 9600 | PB6 high on, low off |
| v2_0_9 | `0x080102A0` | `0x0800DA10` | USART2 / PA2 TX, PA3 RX, 9600 | PB6 high on, low off |

The corresponding candidate parser follows the UART/DMA buffer and compares
NMEA `$`, comma separators and RMC/GGA letters. Supporting instruction
excerpts are saved in `cross_version_gps_evidence.txt` and
`gps_parser_comparisons.txt`. The user-selected PLUS instead uses PA2/PA3 for
its RF bus. The PRO code's RF access uses two-wire E2/E3 transactions on
PA14/PC15. The PLUS image is therefore not a suitable executable for this board.

The owner's actual radio was put into update mode and queried with **only**
`DOWNLOAD`. It returned **`V2_00_00`**. The report is saved under
`bootloader-identification/`. After the owner returned it to normal operation,
a third stock configuration read matched the original SHA-256 exactly. This
confirms loader family, not exact PCB revision or original-image recovery.

New source is in `../firmware-pro/`: tested GPS parser/driver candidates,
original-app-compatible programming framing, and a temporary GPS-only
diagnostic. The diagnostic was built and its container checked, but it has
not been installed. Full radio firmware and on-device GPS validation remain
unfinished. Installing the diagnostic requires an explicit user decision
because it replaces the stock executable; no exact v1_0_09 restore image exists
among the located files.

## Authorized installation and live result

On December 5, 2026 the owner explicitly approved flashing the temporary
GPS diagnostic. All 12 blocks and the final checksum were accepted. After a
normal restart, the application ran and reported continuous GPS reception and
UTC with zero observed UART errors. This confirms the candidate GPS receive
path on this unit. A position fix was not observed during the captures; GPS
sharing, RF and the complete custom firmware remain unfinished. Evidence is
in `../artifacts/diagnostic/runtime_validation.json`.

## Location fix confirmed

A later COM5 capture on December 5, 2026 contains 10 consecutive GPS FIX
reports using 11 satellites, with zero UART errors. Position, altitude,
UTC and date are present. The GPS receive/power mapping and acquisition
path now work on the connected unit. See `../artifacts/diagnostic/telemetry/20261206T034448_484494Z.txt`.
GPS sharing and full radio functions remain unimplemented.

## PRO kernel hardware commissioning, December5,2026

Actual CPUID0x412fc230 confirms Cortex-M3 r2p0. The owner authorized and installed
PRO test kernels0.2,0.2.1,0.2.2. Screen orientation and repaint were corrected;
the owner confirms an upright, steady GPS page. The RF chip now reads4829.
The AFIO fix writes SWJdisable and SPI3 remap together and removes later UART
MAPR RMW. LCD brightness is **DAC2 PA5 (40007414, enable bit16)**, not DAC1 PA4.
NOR JEDEC c46015 identifies2MiB; hardware/software mode0/mode3 read prefixes
match the saved stock configuration. SPI stale RX bytes caused a one-byte
offset before0.2.2; the driver now drains RX and waits BSY. Full NOR backup is
in progress. User reports the physical key ordering differs from the PLUS.
See artifacts/radio-0.2.2/spi_probe.json and PORT_STATUS.md.

## Historical V1 backlight inference, superseded for this unit

DAC2 PA5 is the brightness control, but DAC4095 alone does NOT disable the LCD backlight. Published stock on routine0x08006524 drives PD2 LOW through GPIOD BRR0x40011414; off callback0x080026f8 drives PD2 HIGH through BSRR0x40011410, then DAC2=4095. Prior custom builds left PD2 low continuously, so panel DISPOFF appeared bright white. Actual stock ARM emulation confirms both sequences; see pro_backlight_gate_verification.json. Build0.12.1 adds gate control and earliest pre_init closure; hardware appearance remains pending.

## Connected-unit LCD polarity correction, December6,2026

Owner confirms PD2 changes the KEYPAD lamps while LCD stays white at DAC4095; Reaper did not fade. The published V1_0_92 inverse LCD DAC polarity is therefore wrong for this unit. Actual V2_0_9 routines0x0800BD00/0x0800620C use LCD DAC2=0 for off and1800/2000/2200/2400/4095 for increasing brightness, with PD2 independently low/on and high/off for keypad lamps. See pro_lcd_keypad_polarity.json. Build0.12.2 uses0(off)..2400(previous normal) and zeros DAC2 at pre_init before configuring PA5 analog. BKL2 reads DAC input/output/control/PA5mode; actual visual validation remains pending.
