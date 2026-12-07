# PRO 0.9 TEXT, live GPS and device ID

Installed and configured: kernel startup verified, all9 matching apps installed
and independently read back, Jake ID persisted, original TXINHoff/FLOCK9
restored. Final status confirms no development cutoff and a live GPS fix.
See installation_summary.json/installed_apps_jake_status_report.json and
../radio-0.9-apps/application_report.json. Actual0.9 air tests are pending;
the preparation/install instructions below are retained as history.

Kernel flashed after owner requested it: loader acknowledged all84 blocks and
the finalchecksum onCOM5. Normal startup, matching nine-app update and initial
Jake configuration are pending; the old apps remain installed until upgraded.
Owner requested removal of TX development restrictions,
removal of TEXT's T9 reference, first quick option Send location, and a System
device ID appended to every outgoing text. Initial requested ID is Jake.

Package UV-5RH_PRO_0.9_TEXT_GPS.dat
SHA256 e7f345a02fac175dee3add5414db10bed81bc85a18671bcb83c77f9f5a8ced6d
82,084 raw bytes;84 loader blocks;86,096 container bytes.64MHz/fallback8MHz,
8KiB overlay arena20000800,6144 bytes static/overlay-to-stack headroom.

General TX uses the PRO's measured factory-table interpolation and matching
stock Low/Medium/High gains, through the same sequence used for the successful
0.7/0.8 voice tests. The HARDWARE_TEST block, fixed462.650simplex guard and
development3s cutoff are removed from normal physical/VOX/app TX. The chip's
stock calibration bands are136–174,200–260,350–399 and400–520MHz. Normal user
TXINH, FLOCK, channel RX-only, busy lock, FM modulation and configured TOT remain
functional. These are user settings, not hidden test locks. VOX microphone
measurement remains unfinished; restoring TX permission does not validate it.
No PLUS PA scaling is used. Invalid/missing calibration still refuses TX.

Physical PTT uses the ordinary foreground state machine. Apps can key through
their existing opt-in API. The validated300ms release-tail sequence and factory
voice/mic settings are retained. Normal TX no longer requires a physical PTT
level during app transmission. A test of the actual lease source verifies an
app transmission remains active past30s until explicitly released, independent
of the physical button. The configured user TOT is still handled by the owner.

TEXT quick list now opens with Send location, followed by all ten existing
quick messages. Their storage records and numeric shortcuts are preserved;
the eleven-item list scrolls to show the final record. Selecting location
samples the fresh live GPS snapshot at send time. No fix yields NO GPS FIX
without keying RF; manual observer coordinates are never substituted.
Wire example: GPS 37.12345,-122.12345 -Jake. Existing two-packet/50-byte TEXT
protocol, checksum, retries and legacy acknowledgments are unchanged.
The T9 reference guide is removed; message history uses the freed display area.

System's first item is DEVICE ID. It accepts up to12 printable non-space
characters with case preserved. It is stored as a tagged16-byte value in the
existing boot-label1 field (settings40..56), preserving the168-byte CPS/settings
format. Untagged old boot labels do not become signatures. The boot text renderer
recognizes the tag. MIC at66 and all other controls remain separate. Editor:
digits multitap, # changes case for following input, * advances between
letters on the same key, EXIT deletes, holdEXIT cancels, MENU saves. Clear all
letters and save to disable the signature. Jake is to be set after app upgrade.

Every user text passes through one kernel formatter before the first send;
typed, quick, ping and location payloads append exactly one space/hyphen/ID.
ACK packets remain protocol ACKs. Retries reuse the prepared bytes; history
stores the actual signed payload. If a body plus suffix exceeds50 bytes, the
app asks SHORTEN MESSAGE FOR ID, preserves the draft and sends nothing.

New appended ABI callback prepare_text handles signed messages, live GPS and
the existing quick records. All9 app headers therefore need the matching ABI
A9B26CCA. TEXT is7777 packaged bytes; System's resident image/BSS is8104 bytes,
within the8192 arena. All apps built and bounds/hash checked. Same HTML CPS app
and channel/quick-message wire formats remain compatible.

Validation:72 Rust tests,56 Python tests,235 TEXT/System simulator checks,
hardware-core Clippy-Dwarnings and release/vector/RAM checks pass. Simulator
covers existing message/retry/receive/history behavior, legacy ACK of signed
two-packet GPS, no fix/no RF, signature only once across retries, length overflow,
all quick records, ID editing/cancel/clear and MIC preservation. Rendered
screens checked at screens/text_preview.png. See validation.json/simulator.log.
Inherited kernel warnings remain. Actual general TX and PRO-to-PLUS FSK/GPS
need hardware checks after install; existing Low/Medium/High voice was tested
on0.7.2/0.8. Actual watts/deviation/spectrum remain unmeasured.

Install after physical update-mode readiness onCOM5, exact packageSHA above.
Restart normally and leave cable connected. Read general_tx_check.py, which
expects TXG1/version4 and no development time limit. Old low_ptt_check.py is
for prior test kernels and must not be used for0.9.

Then apply the prepared nine-slot ABI upgrade:
py tools/update_pro09_apps.py --apply --expected-plan-sha256
5c890424153b9b35464fffda08b5dc792946d114176531500023694f26685fbd --port COM5
The wrapper saves settings, temporarily enables TXINH, runs the journaled
bounded app updater with full-slot readback, and restores original settings
in finally. It preserves channels/settings/factory calibration. App writes are
restricted to1A0000..1E8000; quick messages and TEXT log are outside this range.
Normal startup is safe with old app headers, but app launching waits for the
matching upgrade. Do not reinitialize custom storage or recommission channels.

Afterwards configure_device_id.py --name Jake and general_tx_check.py confirm
the persisted ID, normal TX settings, GPS and general capability. Settings
before/after are backed up and fully read back. Then hardware test voice release
and a brief transmission beyond3s, TEXT exchange with PLUS on the same frequency
and bandwidth, signed quick text, and Send location with a GPS fix. Capture
general status before other CPS sessions clear the retained transmit counters.
