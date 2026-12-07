# PRO 0.6 manual Low voice test

Built for the identified 5RH-501-NRF B / BK4829 unit on COM5. Not installed or
tested on hardware yet. Starts on the main radio screen, GPS remains enabled.

Package SHA256: `d40c5a7322e2db02778ca298022f622064da6d9fd232996b532dad36ffca77d3`.
75,724 binary bytes; 76 padded loader blocks; 77,904 container bytes.
Fixed 8KiB app arena at 0x20000800, ABI 0x62d94a03. Requires all nine rebuilt
apps in ../radio-0.6-apps; old apps are rejected by their ABI header.
App plan SHA256: `256aaf2507425636663f7273be5c191ddf79a8a00179ce6167bc442501d4f67d`.

The dedicated test requires a separate explicit volatile arm and a qualified
physical PTT press. Only simplex FM 462.650MHz and factory Low are permitted.
Expected factory PA word 0x77A0; mic/deviation use the unit's saved calibration.
One press consumes the arm. It expires after 60 seconds and cancels on a key,
programming session or reset. Physical release or the three-second deadline
stops RF; cutoff is serviced during normal main, display and delay work.
General, VOX, text/overlay and arbitrary-register TX remain blocked.

The manual start verifies PLL, microphone, deviation, switch, PA and state
register readbacks. Diagnostics retain fault stage, elapsed time and cutoff
write errors for the host to capture before END/reset. No PC command keys RF.

Changes also include the stock-derived PRO RX/TX switch mapping, separate GPS
UART error counters and higher GPS interrupt priority. Recheck RX and GPS
before arming. A second radio can establish carrier/voice reception; it cannot
validate RF power, deviation or spectral output. Those measurements and the
full transmit port remain unfinished.

Validation: 45 Rust tests, 39 Python tests, hardware-core Clippy with warnings
denied, kernel vector/flash/RAM checks and all app arena/package checks pass.
The kernel build retains inherited unused-code warnings (see build.log).

Use tools/install_test_build.py with the exact package SHA only after the owner
has entered update mode. After normal restart, apply the exact app update plan.
The app updater backs up all nine slots before writing, journals progress,
compares each full 32KiB slot and checks channels/settings/factory calibration
unchanged. It cannot write factory data or the protected metadata tail.

Then verify normal operation and selected simplex frequency before invoking
tools/manual_tx_test.py --arm. Ask for one approximately one-second physical
PTT press and voice test immediately after arming; capture --after-test next.
Any intervening programming handshake cancels the arm. Do not call a tool that
resets the radio before capturing the retained test evidence.
