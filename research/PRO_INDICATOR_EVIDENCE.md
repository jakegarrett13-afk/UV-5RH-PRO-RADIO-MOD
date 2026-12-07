# PRO RX/TX indicator LEDs — offline evidence (December 7, 2026)

Up to 0.14.2, `board::set_tx_led`/`set_rx_led` were empty stubs: the PLUS RX LED
pin (PA14) is the RF bus clock on the PRO, and the PRO pins had not been mapped.
The mapping below comes from Capstone disassembly of the decoded published
packages (`BF_5RH_501_v2_0_9.dat`, cross-checked against `v1_0_92.dat`). No
firmware was executed and no serial command was sent.

## Method

1. Listed every inline GPIO BSRR/BRR write (port, pin, site). Runtime-toggled
   pins not used by the port: PA1, PA7, PB1, PB7, PB8, PB14.
2. Listed every call to the BK4829 REG 0x33 helper (`0x0800b630` in v2_0_9,
   `0x08005e54` in v1_0_92; `mask = 0x40 >> index`) with constant arguments.
3. Read the surrounding code of each candidate.

## Results

| Output | Evidence (v2_0_9) | Conclusion |
|---|---|---|
| PA1 | High right after `0x0800b24c(1,…)` writes REG 0x36 PA-enable (`0x080177de`) and in PTT start `0x080328fe` (followed by a 1 ms delay); low right after PA-off | **Not an indicator.** 0.14.3 drove it during TX and the owner saw no red LED. Purpose unconfirmed (TX-related switch?); left untouched as in validated builds. |
| **BK4829 GPIO2** (REG 0x33 bit 2, index 4) | TX indicator callback `0x08018418` (passed as function pointer `0x08018419`; shares state block `0x2000023d` with the TX state machine): "on" clears GPIO1 and sets GPIO2, "off" clears GPIO2. Alarm routine `0x08018f40` alternates GPIO1/GPIO2 every 100 ms | **TX indicator (red).** |
| **BK4829 GPIO1** (REG 0x33 bit 1, index 5) | Set in the squelch-open path `0x08014506` (followed by lamp-on `0x0800bd00`); cleared in squelch-close `0x08014b10` after speaker refcount release | **RX indicator (green)**. |
| PA7 | Toggled by a key handler flag at `0x080131f4` | Flashlight (not driven). |
| PB14 | Set by FM-radio entry `0x08013834` (65–108 MHz table), cleared on exit | FM path. |
| PB1 | Low only during MCU-generated data/tone TX together with GPIO0 | Audio routing. |
| PB7 / PB8 | Module power with USART3 init; mode-specific | Not indicators. |
| GPIO3–6 | Existing band switches (`0x78`) | Unchanged. |

v1_0_92 shows the same structure: PA1 set/reset at `0x080110e8`/`0x080261d2`/
`0x0802621a`, PA7 toggle at `0x0800d1ea`, and identical REG 0x33 index usage.
The stock REG 0x33 initial value is `0x0000`; the port's `0x9000` keeps the
GPIO1 driver enabled.

## Implementation (0.14.4)

0.14.3 put red on PA1, which was wrong; the owner confirmed green worked and red did not.
0.14.4 moves red to BK4829 GPIO2 and stops driving PA1.

* `hardware-core/src/indicators.rs`: bit constants, single-bit word builder,
  change-only cache (unit tested in `tests/indicators.rs`).
* `Fd6818::set_led` does a read-modify-write of only that bit and refuses an
  unreadable (0xFFFF) register.
* `Radio` drives green from squelch state (`rssi_open || audio_open`). Before
  keying it sets the stock TX state: green off, red on. The TX sequence keeps
  REG 0x33's non-band bits, so red stays lit through TX and the tail.
* The PA-cut snapshot written by `hal::manual_tx::stop` has the red bit cleared,
  so red goes out at the moment RF stops; `enter_rx` also rewrites both bits.
  The bus is never written by the indicator code during a TX lease.