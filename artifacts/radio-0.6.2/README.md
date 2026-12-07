# PRO 0.6.2 clock test

Built, not installed. Addresses the measured1676ms MENU opening on0.6.1.
The prior LCD batching change did not resolve the owner's slow-menu complaint.

Package UV-5RH_PRO_0.6.2_CLOCK_TEST.dat
SHA256 01319de4af82ffb712a3745c007a711b5286151d4db8931527ade9770c45502e
79,040 raw bytes;80padded loader blocks;82,000 package bytes.
Arena0x20000800/8KiB and ABI0x62d94a03 unchanged;6144bytes static-to-stack.
All nine app packages match installed0.6.1 apps exactly, no app writes needed.

Uses the published PRO clock sequence at a64MHz target, below its inferred
128MHz setting. APB1=32MHz, APB2=64MHz; LCD and NOR8MHz. The vendor ROM
flash-divider setup is guarded by the published chip revisions1A/1B/1C and
a valid odd ROM entry in system ROM. Unsupported/failed setup uses8MHz HSI.
See ../../research/PRO_CLOCK_EVIDENCE.md for executable addresses and SDK links.
This clock setup has not run on the connected hardware yet.

UART1 uses APB2 and GPS UART2 uses APB1. SysTick, millisecond/microsecond
delays, RF bit timing, keypad settling and software SPI all follow the selected
clock. ADC remains2MHz in fallback or8MHz with PLL. The direct clock status
command0x48 reports CLK1, status/core/bus clocks, chip/ROM words, RCC registers,
UART divisors and SysTick reload. Its host verifier checks consistency.

52 Rust and42Python tests pass, plus hardware-core Clippy with warnings denied
and kernel/app size/address checks. Four new clock tests cover each published
revision, rejected revisions/pointers, failure fallback/relocking and timing
math. Kernel retains inherited build warnings. Hardware validation pending.

Install only after manual update-mode readiness, with the exact package SHA.
Then normal restart, open MENU, report speed and leave powered on. Run
tools/clock_check.py --require-menu FIRST to capture timings before END/reset.
Expect status0,64MHz, UART divisors556/3333 and SysTick63999. Fallback is useful
diagnostic evidence; do not treat it as a successful clock-speed test.

Then verify channels/apps/settings and factory calibration through the faster
NOR bus, GPS data/error counters, battery, controls and RX. No app rewrite is
needed; mark matching packages installed only after readback succeeds.
Transmission remains boot-disarmed. Do not arm the manual Low test until these
checks pass. The complete RF transmit port is still unfinished.
