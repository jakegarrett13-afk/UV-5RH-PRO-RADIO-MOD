# PRO 0.7.1 release-tail test

Built, not installed. Owner confirms0.7 has very good voice on two normal PTT
presses, but the receiving UV-5RM PLUS emits a loud burst at each carrier drop.
0.7 captured two transmissions, last1920ms, MIC E97F/PA77A0/deviation34D0,
proper release cutoff and no faults. Evidence: ../radio-0.7/two_voice_presses_report.json.

Package UV-5RH_PRO_0.7.1_TAIL_TEST.dat
SHA25673f6e0a717978253e3c74cf1bf963b2649dd7104911964fb7307a78bc9320d76
79,872rawbytes;80loaderblocks;82,000containerbytes. Clock64MHz, fallback8MHz,
arena20000800/8KiB,ABI62d94a03,6144bytes static-to-stack unchanged. All9apps
match installed0.7 exactly; no app update or channel/settings migration needed.

On ordinary PTT release with AUDIO>TAIL enabled, mute voice using REG50 bit15,
send the PLUS-compatible55.1Hz bank0tone(word0471) and switch RF off after up
to300ms. Factory TX CTCSS gain comes from physicalC4D8=45, so REG51=9045.
This address is supported by published PRO routine08004ddc: calibration
buffer2000EAD8 offset18h. C4C1 is not this setting. No calibration is written.

The original total3second RF deadline is never refreshed. A late release gets
only the remaining time; holding PTT to timeout cuts RF immediately without
a tail. Programming/error/poweroff stops also cut immediately. Tail setup uses
ACK checks and live readbacks of07/51/50; failure aborts RF. PA/state/switches
are cut before restoring voice mute and disabling the TX subaudio generator.
Re-press during the short tail cannot extend/restart it. TAIL off preserves
the previous immediate release behavior. Voice gain and factoryLow unchanged.

Q54addr2 returns32bytes TAL1/version1: enabledflag, savedfactorygain,active,
tailcount,lasttailduration,actual tone/control/mute readbacks,savedmute,
setup/cutofferrors,totalRF limit3000. tools/low_ptt_check.py now accepts
--kernelradio-0.7 orradio-0.7.1(default). Aftertest requires valid300ms tails;
--expect-timeout --expected-transmissions1 checks the original3s deadline.

62Rust and48Python tests pass, hardware-core Clippy-Dwarnings and build/RAM/
app checks pass. Six tests execute the actual HAL cutoff source against a
simulated RF bus, verifying release sequence, restoration, truncated late tail,
held-PTT timeout, disabled behavior, write failure and timer wrap. Inherited
kernel warnings remain. Whether the cue removes the receiving radio's burst
is not hardware-validated yet; its own squelch/tail behavior may still matter.

The existing PLUS source sends this55Hz tail for300ms in Radio::end_tx, and
its receive path checks tail_detected() before muting the speaker. Related
[BK4819 register documentation](https://alfaexploit.com/files/BK4819V3Registers_List_20201218.pdf)
describes the tail-tone banks and TX voice-mute bit. This unit is BK4829;
the candidate retains previously verified voice/power settings and needs a
live receiver compatibility check. The original PLUS project is untouched.

After update-mode readiness, install exactSHA and restart normally. Read
low_ptt_check status; confirm TAIL enabled,64MHz,462.650WIDE/MIC31 and normal
PTT ready. Existing TXINHoff and FLOCK9(UNLOCK) are user settings; exact firmware
frequency guard still limits RF to462.650 only. Do not claim FLOCK6 is selected.
Then two cable-free brief voice presses, receiver normal squelch, reconnect
without powercycle, --after-test --kernelradio-0.7.1 FIRST. Confirm readback
0471/9045,300ms tail/noerrors and ask about release-noise level. Afterwards a
separate held-PTT timeout test should confirm3s RF cutoff without a tail.
