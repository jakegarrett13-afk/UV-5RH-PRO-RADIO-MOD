# PRO 0.7 normal physical-Low PTT

Built, not installed. Owner reported the0.6.3 mic31 comparison was much better.
Its register/cutoff check passed: one2169ms Low TX, MIC E97F, PA77A0,
deviation34D0, proper release, no faults. Radio currently still runs0.6.3.

Package UV-5RH_PRO_0.7_LOW_PTT.dat
SHA2562dc17c13e1ca8e5473983084dd35e575f5fdf644a9ab7f37f1ca04ce0537b378
79,028rawbytes;80loaderblocks;82,000containerbytes. Clock64MHz/fallback8MHz,
arena20000800/8KiB, ABI62d94a03,6144bytes static-to-stack unchanged.

Physical PTT can now repeat without a PC arm. It still requires the exact tested
462.650MHz simplexFM frequency, TX INHIBIT off, a permitting frequency lock,
non-RX-only channel, unlocked main screen and the existing physical-PTT
qualification/release-at-boot guard. Busy lock remains effective. FactoryLow
and the three-second cutoff are forced; a held button cannot retrigger until
released and pressed again. VOX/apps/general raw TX remain blocked. This is
still a restricted bring-up build, not finished all-band/higher-power TX.

MIC GAIN now applies to physical TX. DEFAULT uses the voice-tested trim31;
the numeric menu choices are trims0..31 (stored as1..32). Only the low5MIC bits
change; factory upperbits, deviation and PA remain. Existing out-of-range
legacy settings select the same tested default. Standby shows LOW TX/Low power
when permitted or RX ONLY otherwise. Stored channel power labels are retained,
but this build always transmits Low regardless of the stored power choice.

The former M/PC-arm command now returns an error. Q54 reports TXN1/version2
with normal-PTT availability and no arming window; Q54addr1 reports MIC2 with
selected trim, bandwidth, stored menu value and TX-inhibit flag. Old one-shot
tools reject this capability. tools/low_ptt_check.py is read-only and never arms
or keys RF; --after-test checks two normal physical presses by default.

Explicit VFO/memory toggles now save channel-state metadata immediately.
This should preserve VFO selection after programming END/reset, while numeric
frequency entry continues to save the VFO record. Needs live verification.

55Rust and46Python tests pass, hardware-core Clippy-Dwarnings and build/RAM/
app bounds checks pass. Tests cover TXINH/band/RX-only guards, MIC default and
all trim bounds, diagnostic distinction and settings-only app-update scope.
Inherited kernel warnings remain. Normal-PTT/menu integration is not yet tested
on hardware; no RF power/deviation/spectrum measurements are available.

Only SETTINGS app slot0 changes. The other eight packages match installed0.6.3.
Update plan SHA256039a26d5ffb87a5b446debb0da74d8c39093bd735d1e55daf3e06382b91d7873.
Use tools/update_pro07_apps.py after flashing/restart, while TXINH remains on.
The reused journaled updater backs up/reads slots, writes only changed slot0,
compares the full32KiB slot, and checks channels/settings/factory calibration
unchanged. No commissioning or channel migration is needed.

After verification, configure SETTINGS > SYSTEM > F-LOCK to GMRS/FRS and
SETTINGS > ALL CHANNELS > TXINH to OFF, with MIC GAIN DEFAULT. Select VFO
explicitly, tune462.650MHz WIDE simplex, tones off; LOW TX should appear.
Then cable-free, two separate brief physical PTT voice tests should work without
PC arming. Reconnect without powercycling and capture low_ptt_check --after-test
before any other reset. Keep receiver normal squelch. All other TX remains
blocked. Validate menu gain and VFO restart persistence as well.
