# PRO 0.7.2 tail compatibility candidate

Validated checkpoint: the owner confirmed successful audio/release on all
three deliberate presses. The separate held-PTT test also passed: one RF
event lasted3005ms while qualified PTT lasted3307ms, stopped for timeout,
and did not retrigger. No tail is sent at timeout and no faults were reported.
GPS had a live fix with zero reported UART errors in that capture. See
held_ptt_cutoff_report.json. Scope is462.650 MHz WIDE at factoryLow; actual
RF power/deviation/spectrum and other TX frequencies/powers remain unvalidated.
The notes below retain the earlier candidate/test sequence for context.

Latest hardware result: owner confirmed all three deliberate PTT presses.
Offline checks of the preserved capture pass with the confirmed count3;
original strict two-count failure remains unchanged as evidence. The separate
held-PTT3s hardware cutoff check is next.

Owner reports "perfect now" with TAIL ON and the
receiving PLUS. Last tail304ms, RF1303ms, control9045 verified, tone reads0
as previously observed; no reported setup/cutoff/start faults. Recorder saw
three PTT/TX/tail events versus requested two, so the strict after-test check
failed its exact-count requirement. Count confirmation and the separate
held-PTT3s cutoff check remain pending. See voice_tail_receiver_assessment.json
and preserved voice_tail_receiver_success_report.json (raw success=false).

Installed after owner requested flash; loader acknowledged all80 blocks and
the final checksum onCOM5. Normal startup and tail compatibility checks are
pending. See flash_receipts/20261207T004147_142908Z.json. The owner confirmed good voice returned on
0.7.1 with TAIL OFF. The retained baseline report is
../radio-0.7.1/tail_off_voice_restored_report.json: one 1287 ms transmission,
MIC E97F, PA77A0, deviation34D0, exact462.650 MHz PLL, release cutoff,
no start/stop faults. The receiving PLUS's release burst remains unresolved.

Package: UV-5RH_PRO_0.7.2_TAIL_COMPAT.dat
SHA256: d032b37d6b10b7c2d539c702f5a46b29e3877e8b2479fd1fb63571e4ea89d102
79,872 raw bytes; 80 loader blocks; 82,000 container bytes.

Release now follows the existing PLUS's two writes: REG51=9045 using this
unit's C4D8 factory gain45, then REG07=0471. There is no REG50 voice-mute write
on release or cutoff. ACK checks remain strict; REG51 must match exactly.
REG07's observed zero readback is accepted and recorded separately from an
exact tone readback. This does not prove the tone reached the receiver.
Other nonzero tone values, NACKs and read failures still abort RF. Cutoff
disables PA/state/switches before disabling the subaudio generator.

The original three-second RF deadline remains unchanged. A release tail can
use at most300 ms of the remaining budget; a held-PTT timeout cuts immediately.
TAIL OFF retains immediate release cutoff. Factory Low, mic31, 64 MHz clock,
main-screen startup, GPS and storage layout are unchanged. Transmission stays
restricted to physical PTT on462.650 MHz simplex FM with existing band locks
and TXINH respected. General app TX, VOX and other power/frequencies remain blocked.

TAL1/version2 byte7: bit0 active, bit1 exact tone readback, bit2 zero tone
readback, bit3 exact control readback. Raw words remain in the report. Host
tools validate these flags against raw observations; they never relabel a
zero tone readback as a verified tone. Version1 reports remain supported.

Validation:65 Rust tests,51 Python tests, hardware-core Clippy -D warnings,
release build/vector/RAM/source-hash checks pass. Nine tests run the actual
HAL lease source with a simulated RF bus, including hardware-observed zero
reads, no mute writes, strict control verification, NACK, timer wrap, late
release and held-PTT timeout. Inherited kernel warnings remain. All nine app
packages match installed0.7 byte-for-byte with ABI62d94a03 and arena20000800;
no app rewrite is needed. See validation.json and ../radio-0.7.2-apps/manifest.json.

Install only when the owner has entered update mode onCOM5, using the exact
SHA above. Restart normally. TAIL remains OFF from the recovered baseline;
read status with low_ptt_check.py --kernel radio-0.7.2. Confirm main screen,
462.650 WIDE, MIC31, normal PTT available,64 MHz and TAIL OFF. User settings
are TXINH OFF/FLOCK9 UNLOCK; preserve them, exact frequency guard still applies.

Then set only TAIL ON using set_pro_tail.py --kernel radio-0.7.2 --enabled on,
which backs up and verifies all168 settings bytes. With receiving PLUS on
normal squelch, unplug the PRO cable and try two voice presses under two
seconds, releasing between them. Reconnect without restart. FIRST capture
low_ptt_check.py --kernel radio-0.7.2 --after-test. Expect two TX/tails,
last tail around300 ms, no errors, control9045 and honest tone observation.
Ask about voice and the receiver's release burst. If voice regresses, set
TAIL OFF again. A separate held-PTT test must still confirm the3s cutoff on
hardware. Original PLUS firmware and calibration remain untouched.
