# PRO 0.6.1 display test

Addresses the owner's slow MENU opening and visible top-to-bottom redraw.
Built, not installed. Actual screen speed and new NOR read path require live
verification after flashing. No transmit arm has been sent.

Package: UV-5RH_PRO_0.6.1_DISPLAY_TEST.dat
SHA256: e7330114de3a447a8ba73db5ed7a0a5a396d663c02a6700f22932bb338572285
77,596 raw bytes; 76 loader blocks; 77,904 container bytes.
CPU remains8MHz; LCD and NOR clocks unchanged. Main-screen startup and GPS
retained. Dedicated manual TX test remains disarmed, with prior restrictions.

Changes:
- Adjacent horizontal pixels share an LCD address window/RAMWR transaction.
- NOR data reads use one paired TX/RX operation per byte, keeping transaction
  boundary waits outside the data loop. Existing bounds, software SPI fallback,
  protected write rules, timeouts and failure latch remain.
- Clipped contiguous images skip the source pixels outside the display.
- Read-only command0x56 reports DSP1 plus last/max MENU draw ms and open count.
  Capture with tools/display_check.py after opening MENU, before another reset.

Tests execute the actual LCD source with captured bus traffic and reconstruct
the resulting image. They check contiguous rows, sparse/reversed/duplicate
pixels, bounds and clipped source coordinates. A160pixel horizontal row uses
one window and331bus bytes, compared with the former160windows/2080bytes.
This does not establish a full-menu speedup on hardware.

48 Rust tests and40Python tests pass. Hardware-core Clippy with warnings denied
and kernel/app size/address checks pass. Inherited kernel warnings remain.
Arena0x20000800 and ABI0x62d94a03 unchanged. All nine app packages are exactly
identical to installed0.6 apps; see ../radio-0.6.1-apps/compatibility_report.json.
No app erase/write or commissioning is needed for this revision.

After owner enters update mode, install with tools/install_test_build.py0.6.1
and the exact SHA. Normal restart, then verify runtime channels/apps/settings
and factory calibration readback using the new NOR path. Have owner open MENU
and SETTINGS, report visual speed and leave powered on for display_check.py.
Do not arm RF until display/normal operation checks are complete.
