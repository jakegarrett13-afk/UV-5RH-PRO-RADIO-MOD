# PRO 0.9.1 timing and System menu candidate

Installed: kernel and SETTINGSslot0 both verified; the8 other apps retained
and independently read back. Settings/Jake were preserved and TXINH restored
to OFF. Hardware self-check confirms old100-loop delay301ms versus new100ms
wait100ms (host roundtrip406.89ms), with intact stackguard and896bytes measured
free in startup/CPS path. GPS has a live fix. See settings_installed_timing_report.json.
Owner's System display and sound-pace checks remain pending; notes below retain
the earlier candidate description and installation procedure.

Kernel flashed after owner requested it: COM5 loader acknowledged all84 blocks
and finalchecksum. Normal restart, timing/stack check and SETTINGSslot0 update
are pending; old0.9 SETTINGS remains installed for now. Owner reports slow/long key beeps, TEXT receive and
delivery chimes, sluggish roger tones, and garbled/blacked-out System rows.
Owner confirmed System is corrupt as soon as it opens, before scrolling/editing.
The installed0.9 kernel/apps and saved Jake ID are unchanged by this work.

Package UV-5RH_PRO_0.9.1_TIMING_MENU.dat
SHA256 555a84989859def1df15b8fd00fed412316b1b456c6184f119018cef43bacc24
82,420 rawbytes;84 loaderblocks;86,096 containerbytes. ABI A9B26CCA unchanged.

Millisecond waits now use elapsed continuous SysTick time. The old code ran
one CPU-loop millisecond after GPS/RF servicing for each requested millisecond;
its work and instruction timing stretched waits. The main-loop delay had a
separate copy of the same approach; both paths now use the shared elapsed-time
implementation. The shared tick is never reset/reconfigured. GPS and RF are
serviced during waits, and the wait includes their work. Tests execute the
actual HAL source with expensive background work, tick wrap and zero delays.
Microsecond/RF-bus timing and tone-duration constants are preserved.

System's actual ARM image generates correct labels/values in offline Cortex-M3
execution (system_arm_rows.json). Stack use was tight: the compiled main frame
was3960 bytes and the combined System dispatcher704 bytes. Separating the CPS
session from the main frame and keeping Enter/Key/Draw separate reduces those
to1992 and16 bytes, restoring2656 bytes across the two paths. This addresses
display-time stack pressure; physical confirmation of the menu fix is pending.
See compiled_stack_frames.json. A painted boundary guard is now checked before
and after ordinary overlay calls to expose stack/arena overlap rather than
continue with damaged data. The existing boot stack-paint scheme is retained.

New read-only Q4B selector4 returns32-byte TMG1/version1: guardflag5,
requested100ms at8, elapsed old-loop delay at12, new timer delay at16, stackused
at20/free at24 and currentSP at28. CPS stops RF before the session. This self-
check runs the old100-loop reference once and the new100ms wait, never keys RF,
and reports both against SysTick. general_tx_check.py --kernel radio-0.9.1
--timing records it plus host round-trip time and raw bytes before validation.
Expected new delay100..105ms, guardintact and >=256 bytes measured free.
After System is exercised, capture this FIRST without a powercycle so the
painted high-water includes the menu path. The host END resets afterwards.

Only SETTINGS slot0 changes. All8 other packages, including TEXT, match
installed0.9 exactly. System residentimage/BSS8096/8192bytes fits the fixed
arena20000800. Jake, GPS location sharing, TEXT signatures, all10 stored quick
messages, channels, normal TX and removed development restrictions are retained.
No settings or RF operations were performed while preparing the candidate.

Validation:74 Rust tests,57 Python tests,237 TEXT/System simulator checks,
11 actual-ARM System draws, hardware-core Clippy-Dwarnings and release/vector/
RAM/hash checks pass. The simulator now routes the actual System app through
the kernel's real list/backdrop renderer and checks opening, scrolling and
edits against complete redraws. Screens/system_open.png inspected. Normal-mode
COM5 baseline probe timed out, so no new physical status/timing was obtained.
The failure report is ../radio-0.9/reported_timing_menu_baseline.json.

Install after owner connects COM5 and enters dark update mode, exactSHA above.
After normal restart, run general_tx_check.py --kernel radio-0.9.1 --timing.
Then py tools/update_pro091_apps.py --apply --expected-plan-sha256
04aef80683c02f5327a67a68bb75b8522fd07743b671b1a477742c552764a105 --port COM5.
The bounded journaled updater changes only SETTINGS, verifies all9 slots and
preserves/restores original settings around temporary TXINH. No storage reset,
no channel migration, no ID reconfiguration and no TEXT rewrite are needed.
Afterwards verify Jake/status and ask the owner to open System/scroll/edit,
compare beep/roger/TEXT cue pace, reconnect without restart, and capture the
timing/stack report again. New timing and menu behavior require hardware review.
