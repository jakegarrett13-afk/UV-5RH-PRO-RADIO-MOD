# PRO 0.8 selected-power test build

Completed scoped hardware checkpoint: Medium and High both passed voice and
release-tail tests with the receiving PLUS. High held-key cutoff passed at
3005ms while PTT remained held3599ms, with one transmission and no retrigger,
no tail at timeout and no reported faults. See high_cutoff_report.json.
Radio is restored to Low; the full VFO/settings bytes match the prebuild
backups exactly. Final status has a live GPS fix and zero reported UART errors.
Evidence: restored_low_status_report.json. Actual watts/deviation/spectrum
and other TX frequencies remain unmeasured. Historical test notes follow.

High functional voice test also passed: owner reports "same, good coms check".
Two PTT/TX/tails, actual PA F8BF, lastRF1863ms/tail303ms, no reported TX faults.
GPS had a live fix with3 reported UART errors. See high_voice_report.json.
High held-key cutoff and restoration to Low remain pending.

Medium functional test passed: owner reports "sounds good no issues".
Two physical PTT/TX/tail events, actual PA ABA0, last RF1725ms/tail303ms,
no reported faults; GPS had a live fix. See medium_voice_report.json.
High is now selected through a single VFO power-byte change and verified
idle. High voice and held-PTT cutoff checks remain pending. No new flash needed.

Installed after owner requested flash: COM5 loader acknowledged all80 blocks
and final checksum. Normal restart/status and Medium/High tests are pending.
No apps, settings or power records were written during installation.
Owner requested Medium and High testing
after0.7.2 passed Low voice, release-tail compatibility and held-key cutoff.
The existing0.7.2 remains installed with good voice and no release burst.

Package: UV-5RH_PRO_0.8_POWER_TEST.dat
SHA256:0fb88d6565ba1219b5e3c1f31b4d7633fe5e6671416ef282d57bf4f99bcdbad1
80,232 raw bytes;80 loader blocks;82,000 container bytes.

Physical PTT now honors the active VFO/channel power selector. Stock ordering
is0Low/1Medium/2High, distinct from PLUS stored ordering1Low/2Medium/0High.
Each selected stock target is paired with the matching stock driver gain.
At this unit's462.650 MHz: targets119/171/248 and PA words77A0/ABA0/F8BF.
Medium keeps gain20h; High uses factoryC4C3=3Fh. No PLUS power scaling is used
in the private physical-PTT path. Ordinary raw/overlay TX writes remain blocked.

The screen shows LOW/MID/HIGH TX and the actual selected power. TX remains
limited to462.650 MHz simplex FM, physical PTT, existing TXINH and band locks,
and the original three-second deadline. Working MIC31, WIDE voice, release
tail and zero-readback handling are retained. Factory/calibration is read-only.

Q54addr0 is now44bytes TXN1/version3. Existing36bytes remain in place except
version; appended fields36=selected stockpower,37=last successful start's
stockpower (255 before TX),38=max2,39=master side,40=channel mode,41=reserved0,
42..44=channel number. PA readbacks remain independent. Host checks both the
recorded power and actual PA word against the reviewed on-device factory
preview. PC arming remains rejected. No programming-app protocol changes.

set_pro_power.py changes ONLY the active test VFO power through normal CPS
W57/8000. It requires idle version3, VFO mode,462.650 simplex, matching live
and saved power, backs up64-byte VFO/settings, changes one power byte, and
checks full VFO readback and settings unchanged. It refuses channel mode;
channel power can use the existing SETTINGS RADIO selector. No RF is keyed
by the host. Tests verify stored-order mapping, other side preservation and
rejection of invalid frequencies/offsets/levels/diagnostic versions.

Validation:67 Rust tests,54 Python tests, hardware-core Clippy-Dwarnings,
release vector/RAM/source-hash checks pass. Factory PA interpolation still
matches4821 stock machine-code vectors. All three levels share the actual
HAL lease source in a simulated-bus release/held-cutoff test. Existing kernel
warnings remain. Nine apps are byte-identical to installed0.7 packages with
ABI62d94a03 and arena20000800/8KiB; no app rewrite is required.6144 bytes
remain between static/overlay allocation and stack top. See validation.json.

Prebuild normal-mode COM5 backup saved prebuild_vfo.bin/prebuild_settings.bin;
both saved VFO sides are Low(raw1). No new configuration write performed yet.
Install after physical update-mode readiness, exactSHA above. Normal restart
and status: low_ptt_check.py --kernel radio-0.8 --expected-power low. Then
set_pro_power.py --power medium and status --expected-power medium. Keep
TAIL ON, MIC31, WIDE, TXINH OFF, FLOCK9; exact firmware frequency guard persists.

Medium: unplug cable, two brief voice presses under2seconds, receiving PLUS
samefreq/WIDE/normalSQL. Reconnect without restart, FIRST capture:
low_ptt_check.py --kernel radio-0.8 --after-test --expected-power medium.
Save result before changing levels or later captures overwrite its filename.
Expect twoTX/tails, PA ABA0, exactPLL, MIC E97F, good voice/release and nofaults.

If Medium passes, set_pro_power.py --power high, verify status, repeat two
brief voice presses and capture --expected-power high. Expect F8BF. Afterwards
one held-key High cutoff test can confirm the retained3s deadline under load:
--after-test --expected-power high --expected-transmissions1 --expect-timeout.
Restore Low after tests. Second-radio reception confirms functional voice/
carrier behavior only; output watts, deviation and spectrum are unmeasured.
