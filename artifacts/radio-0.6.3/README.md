# PRO 0.6.3 microphone comparison

Built, not installed. Owner heard very quiet voice on a UV-5RM PLUS in wideFM.
0.6.2 test02 retained one1914ms factoryLow transmission with proper release
cutoff, no RF faults, MIC E963 and deviation34D0. The programming cable was
removed, and owner confirms carrier began on PTT, not cable removal.

Package UV-5RH_PRO_0.6.3_MIC_TRIM_TEST.dat
SHA25639e8806895b192089215c9af5897a96cb78e69cf26a234838964d42b7ff31261
79,320rawbytes;80loaderblocks;82,000containerbytes. Same64MHz clock/fallback,
main-screen startup/GPS, arena20000800/ABI62d94a03 and6144byte static-to-stack
margin. All nine apps match installed0.6.2 exactly; no app writes needed.

Adds an optional volatile five-bit microphone trim to the manual test token.
No override uses factoryE963 (low5=3). Explicit --mic-step16 usesE970, changing
only those low5bits and keeping factory upperbits, PA77A0 and deviation34D0.
Values above31 are rejected by host and firmware. Existing one-shot frequency,
PTT, timeout and readback guards remain. No calibration/settings writes occur.

Read-only Q54 address1 returns8bytes MIC1, requestedstep(ff=factory),wideflag,
two reserved bytes. RFT1 diagnostics expand24->36bytes, appending reg19/43/47/
50/7E/29 snapshots to help identify muted/filter/AGC paths before more changes.
Host arm requires wideFM, then post-test checks the actual microphone word
against the successful arm report. No claim of calibrated RF deviation/power.

The normal MICGAIN menu remains separate from this restricted test path. This
build supplies a controlled comparison before selecting permanent gain behavior.
Related BK4819 register documentation describes the low5bit microphone trim:
[register list, page11](https://alfaexploit.com/files/BK4819V3Registers_List_20201218.pdf).
PRO stock code independently uses the same low5bit mask. Actual response on
this BK4829 still needs hardware checking; do not promise a numerical dB gain.

53Rust and43Python tests pass, coreClippy-Dwarnings and build/address checks
pass. New tests prove the trim preserves all other MIC bits, PA and deviation,
and malformed/out-of-range arm extensions are refused. Kernel warnings remain.

After update-mode readiness, install exact SHA. Normal restart, verify clock,
channels/apps/settings and factory calibration. Then retune simplex462.650MHz
and wideFM (END/reset restores previous144.925MHz). If bandwidth was narrow,
correct it and baseline-test factoryMIC before attributing quietness to gain.
Otherwise arm once with --mic-step16 and exactSHA; unplugradioend, one brief
PTTvoice test, releasewait5sec, reconnectwithoutpowercycle, --after-test first.
Only the first PTT can transmit; each arm expires60s and cuts RF after3s.
