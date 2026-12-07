# Clock evidence and scope

Measured connected radio on0.6.1: full MENU draw1676ms, maximum1676ms,
two menu openings. artifacts/radio-0.6.1/display_report.json. CPU is8MHz HSI,
LCD4MHz and NOR1MHz in that build. This is not a measured hardware maximum.

Owner's selected UV-5RM PLUS source explicitly sets120MHz in:
../base-uv5rm-plus/firmware-source/src/hal/clock.rs (pristine snapshot), also
the desktop original under UV-5RM PLUS/UV-5RM Custom Firmware/firmware-source.

Published PRO v1_0_92, SHA256
07ed427a05939132f6e0aa34a51301ad2627e19dd64ee2ead6b684e3315051df:
- 0x08025c2a enables HSE and waits; calls0x08001260 with r0=0x10000,
  r1=0x380000,r2=1. Then enables PLL, waits, and selects PLL as SYSCLK.
- 0x080245bc decodes HSE as8MHz, HSI/2 as4MHz; 0x380000 multiplier is16.
  HCLK divisor1 and APB1 divisor2 are set in0x08025c2a. Therefore this published
  software configures128MHz HCLK and64MHz APB1.
- LCD init0x080037a4 and NOR init0x08002ee4 use SPI prescaler field0x10 (/8),
  giving8MHz SPI clocks from64MHz APB1.
- 0x08001260 unlocks0x40016c00 with A7D93A86/AB12DFCD/CDED3526,
  temporarily writes0x200183ff to SYS+0x18, unlocks QSPI withA5A5A5A5,
  dispatches by chip word0x1ffff7e8 high byte1A/1B/1C through ROM table
  0x1fffd00c, restores the saved gate word, relocks and disables config gating.
  Revision1C sets the multiplier before a three-argument ROM call;1A/1B use
  the four-argument call. This detail comes from the published executable;
  the SDK version below has a simpler sequence.

Manufacturer SDK reference at pinned commit:
[AIR32 PLL setup](https://github.com/openLuat/luatos-soc-air32f103/blob/c10eaeb13dd133f35bc9d8ed1137072897339db2/Libraries/AIR32F10xLib/src/air32f10x_rcc_ex.c),
[PLL/bus definitions](https://github.com/openLuat/luatos-soc-air32f103/blob/c10eaeb13dd133f35bc9d8ed1137072897339db2/Libraries/AIR32F10xLib/inc/air32f10x_rcc.h),
[flash divider definitions](https://github.com/openLuat/luatos-soc-air32f103/blob/c10eaeb13dd133f35bc9d8ed1137072897339db2/Libraries/AIR32F10xLib/inc/air32f10x_rcc_ex.h).

0.6.2 candidate uses HSE8MHz*8=64MHz, APB1/2=32MHz, APB2=64MHz,
SPI2/3 prescaler/4=8MHz (same inferred stock bus rate), ADC/8=8MHz.
It uses the stock ROM flash-divider setting1 (FLASH_Div_2), revision guards,
odd ROM pointer range validation and bounded oscillator/PLL/switch waits.
Unsupported revision/pointer or failed clock setup selects8MHz HSI fallback.
UART1 BRR556, UART2 BRR3333, SysTick reload63999; fallback69/833/7999.
All delay/keypad/RF software timing scales from the selected clock.

The published image is not the exact connected unit's original v1_0_09 image.
The candidate's clock setup and actual chip revision have not been checked
on this hardware yet. Neither128MHz operation nor maximum processor speed
has been measured on the connected radio. No promise of UV-5RM UI speed.
