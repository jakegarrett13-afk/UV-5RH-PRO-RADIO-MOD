# PRO 0.3.1 startup receiver fix

Installed on COM5. V2 loader acknowledged all72 blocks and the final checksum.
Owner confirms normal startup to the GPS page. Read-only runtime checks verify
all42 channels, original settings and all nine app packages. GPS acquired a fix;
21,899..42,727 received bytes with zero errors, including a30-second observation.
Owner confirms monitor hiss and RX at462.725MHz and150.000MHz.

Package: UV-5RH_PRO_0.3.1_RX_CPS_TEST.dat
SHA256: 3af76f6de89cc37c0b47320d9a127c880571afe7feff3c93285d7da2a1ec2d72

Starts the receiver after loading the selected frequency and finishing any boot
tune. Build 0.3 only cached the configuration at startup; changing channels or
closing TEXT subsequently entered RX. Main-loop boot/shutdown delays now service
the GPS parser once per millisecond.

Existing commissioned channels, settings and apps remain compatible. All nine
rebuilt app packages are byte-identical to those installed with 0.3. The arena
is still 0x200006e0 and ABI hash 0x7588dc5a. No app rewrite or storage migration
is needed. Factory data remains protected and transmission remains inhibited.

The kernel build passes vector, flash-size and RAM checks: 69,680 raw bytes,
72 loader blocks and 6,432 bytes between static allocations and stack top.
All 23 Python protocol/migration/loader tests passed for this build. Receive
audio is confirmed by the owner at the frequencies above. Battery/VOX, indicator outputs and transmit calibration
remain unfinished. Three GPS errors were observed shortly after one 0.3 software
reset; the0.3.1 runtime observation above recorded zero errors.

Install only after the owner has put the radio in update mode on COM5:

```powershell
py tools/install_test_build.py 0.3.1 --expected-sha256 3af76f6de89cc37c0b47320d9a127c880571afe7feff3c93285d7da2a1ec2d72 --port COM5
```
