# PRO0.5.1 main-screen startup

Installed onCOM5; all72blocks and final checksum acknowledged. Normal restart
and main-screen confirmation are pending. Starts in Mode::Standby on the main radio screen.
GPS stays enabled in the background and remains available through MENU>GPS.
Saved data, installed apps and TX inhibition are preserved.

Package: UV-5RH_PRO_0.5.1_MAIN_SCREEN_TEST.dat
SHA256:39984a9b46cd2bbb4d71ef988355cdf5ddf492ffd02db6c3a59ea2244c92b3c2

Kernel vector/size/RAM checks passed:72,276 raw bytes,72 loader blocks,
6,432 bytes static-to-stack. All nine rebuilt apps are byte-identical to the
installed0.4/0.5 packages, with unchanged arena and ABI. No app rewrite or
storage migration is needed. Initial-screen behavior requires an on-radio check.

The0.5 calibration baseline passed against stock emulation. Its physical PTT
test is unconfirmed: the first readback timed out, and a recovery status read
reset the counter. Repeat that test after this update. The diagnostic host now
retries handshakes without issuing END/reset first; its retry test passes.

After manual update mode onCOM5:

```powershell
py tools/install_test_build.py 0.5.1 --expected-sha256 39984a9b46cd2bbb4d71ef988355cdf5ddf492ffd02db6c3a59ea2244c92b3c2 --port COM5
```

After normal startup confirms the main radio screen:

```powershell
py tools/verify_pro_ptt_calibration.py --phase baseline --kernel radio-0.5.1 --port COM5
```

Release COM5 and ask for one physical PTT press/release lasting about one second.
Then read the latch directly; do not perform a resetting status read first:

```powershell
py tools/verify_pro_ptt_calibration.py --phase after-press --kernel radio-0.5.1 --port COM5
```

All RF transmission remains disabled. The other0.5 limits and engineering
evidence remain in the preceding release README and PORT_STATUS.md.
