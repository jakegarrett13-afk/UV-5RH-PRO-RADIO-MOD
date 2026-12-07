# PRO0.3 GPS / receiver / programming test

Installed and running. All42 channels and nine apps migrated and read back.
All protected factory data matches the original backup. Settings survive reset;
GPS has a fix. User confirms corrected keys, launcher and TEXT open correctly.
Package: UV-5RH_PRO_0.3_RX_CPS_TEST.dat
SHA256: f4b29482a0334c635c95b1ee28458cd6e6c3ea4a7a61537700d1425cf1cbd46c
Migration plan SHA256: 2cf95903d71cd02dc444cb168fc43f1e2b8156306a08b89c6a58abb378f39ccd

Adds measured front-key mapping, candidate separate CALL detection, protected
persistent channels/settings and nine Cortex-M3 app packages. TEXT uses kernel RF
calls instead of PLUS GPIO. GPS app UTC uses the2000 epoch. The original channel
programming page is copied to UV-5RH_PRO_Channels.html with only its title changed.

The prepared one-time migration copies42active stock channels and nine apps into
a separate custom area. No names need truncation; this snapshot is all FM/no tones.
The converter refuses unsupported data instead of silently dropping it.
Defaults: TX inhibited; CALL opens TEXT, longCALL monitors RX; flashlight disabled.

Physical NOR layout (ends excluded):
-000000..190000: preserved factory channels/calibration/voice/fonts.
-190000..1A0000: custom channels/settings.
-1A0000..1E8000: nine app slots.
-1E8000..1F2000: custom logo reservation.
-1F2000..1FA000: quick messages and other app data.
-1FA000..1FE000: TEXT message log.
-1FE000..200000: preserved metadata tail.

Flashing/booting alone does not initialize storage. Writes stay locked until an
explicit host token and a matching first64KiB CRC. The host requires the full
verified backup and exact plan SHA. Every programmed page and erased sector is
read back. All protected bytes are compared to backup before the commit marker
is written. An interrupted pre-commit migration returns to the stock read view
on reboot and can be retried.

This is not a complete operating-radio release: TX/PA remain blocked in both
high-level and raw register APIs. Actual receive audio and remaining app runtime require hardware checks.
Build0.3 misses automatic RX entry at boot;0.3.1 corrects that startup path. Battery/VOX and indicator/flashlight
outputs remain unmapped. GPS sharing and text interoperability are unfinished.

Offline build/preparation:
py tools/build_radio.py
py tools/build_pro_apps.py --kernel radio-0.3
py tools/commission_pro.py

Installation and migration require selecting this stage and manually entering
update mode. Use the exact package and plan hashes above. Installation and migration completed. See migration application_report.json
and persistence_report.json for device evidence. Do not rerun initialization
on this committed device.
