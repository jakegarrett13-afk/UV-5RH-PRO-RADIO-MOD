# Current: 0.14.6 UV-5RM receive fixes built, NOT installed (both radios on 0.14.5)

2026-12-20. GitHub #1 ("Radio stuck in TX-Prohibited"): reporter's PRO is
hardware v1_0_4, stock v2_0_09, RF chip BK4819 (0x4819). validate_status
requires 0x4829, so commissioning refused and the radio stayed on the 0.14.2
commissioning kernel: settings uncommitted -> Settings::DEFAULT (tx_forbid,
CE band lock), NOR read-only. Working as designed; BK4819 TX with BK4829
PA/register values is unsafe. Verified path checked: commissioning's final
write sets tx_forbid=0 and band_lock=9 (UNLOCK) with readback, and
install_test_build leaves settings untouched. README now dated, with a
verified-hardware/TX-lock warning (v1_0_09, hw v1_0_0, BK4829 only).

Ported from the UV-5RM firmware's 2026-12-20 changes (UV-5RM-Radio-Mod edd6a58,
7b0a944). The PRO's fd6818b.rs driver is the same BK4829 (ID 0x4829) code, so
the RF values carry over unchanged.
- AM (UV-5RM #15): BK4829 AM demodulator via REG31 bit0 (read-modify-write),
  REG42=0x6F5C, REG2A=0x7434 (FM values saved/restored), REG43=0x345C,
  REG2B=0x0500, AGC REG14=0x0000/REG49=(50<<7)|32. AM no longer uses the
  BK4819 0x0600 route with volume fixed at 0xB3AA; it uses calibrated volume.
  enter_rx calls apply_modulation, so an AM channel at power-on is covered.
- AFC (REG73 bit4) off in all modes (UV-5RM #14: strong carrier 12.5 kHz below
  pulled in).
- Narrow REG43 0x4048 -> 0x2048 (RF filter step 2; was 4, wider than wide's 3).
- leave_app releases the fixed AGC (SPECTRUM/BAND SWEEP returning Exit never
  got Leave).
- read_mic_level returns 0 while RX audio is open (UV-5RM #5 earpiece drilling).
  The PRO kernel and apps don't call it today (VOX disabled); a guard for later.
Not ported, with reasons: TEXT-opens-and-sends loader fix (owner: TEXT was
fine on the PRO, and build_pro_apps.py already sets bss_len to the real end of
.bss); KEYS 9 skip (9 is GPS on the PRO, not NONE); boot RX
(already enter_rx since 0.3.1); TEXT device ID (already a kernel feature with
case-preserving IDs); flash savings (95 KB of 124 KB used); TXINH/FLOCK
defaults (commissioning requires a blank radio to report TX inhibited, and the
settings template already sets TXINH off and FLOCK UNLOCK).
ABI unchanged, so installed apps stay valid.
95,644raw/98,384container. SHA
fbac21777e4a93229fa72aea2cfe13f406d6e22c8322843e8bd0fe91942d4fc9.
116 Rust/Clippy/76 Python pass.
Needs owner approval+update mode: py tools/install_test_build.py 0.14.6
--expected-sha256 <SHA> --port COM5. Checks: airband AM level and strong-AM
distortion; two radios 12.5 kHz apart (TX on the lower) on wide and narrow;
same-frequency narrow audio and squelch; SPECTRUM then Exit, main-screen RX normal.

# Historical: 0.14.5 on BOTH radios, owner confirmed ("both radios are good")

RX/TX LEDs and channel/side memory across power cycles confirmed on both units.
Repository cleaned (build dirs/caches removed) and published to GitHub.

# Historical: 0.14.5 flashed on BOTH radios; await owner power-cycle channel checks

Owner then requested "flash second device" (presumably original radio01, was
0.14.1; loader cannot identify the unit). 0.14.2+ differs from 0.14.1 only by the
fresh-unit INITIALIZE token option, refused on committed units, so committed
radio01 storage/apps/jingle/APRS are used unchanged. 0.14.5 on COM5: V2 loader
ACKed all96blocks+final checksum, updater success. ReceiptUTC
2026-12-07T20:41:34.572153Z. Loader verification only. Ownerchecks pending on
this unit: normal startup/Reaper/jingle, LEDs, channel memory.

# Historical: 0.14.5 flashed on COM5 (first device); await owner power-cycle channel check

Owner approved flash. V2 loader ACKed all96blocks+final checksum, updater success.
ReceiptUTC2026-12-07T20:38:07.304335Z (artifacts/radio-0.14.5/flash_receipts).
Loader verification only. Channel/side memory not yet confirmed by owner.

# Historical: 0.14.5 channel/side memory built, NOT installed

Owner confirmed 0.14.4 LEDs good (red TX=BK4829 GPIO2, green RX=GPIO1).
New report: selected channel not kept across power cycle. Cause: PLUS saved the
channel-state record only from its soft power key (check_power_off); PRO
read_power_key is always false (volume knob cuts power), and channel UP/DOWN/
number entry/scan never saved it (only VFO/CH toggle did). A/B side (master) was
never persisted (always A at boot).
0.14.5: hardware-core channel_state.rs: same 8-byte record at SYSTEMRAN 0xE000,
byte6 bit7 = selected side (old records load as A). Saver writes once state is
stable 2s; deferred during TX/manual TX/scan; wear-leveled region also skips
identical. Boot restores side and tunes the selected side.
95,468raw/98,384container/96blocks.
SHA61f08c51db5dd89e8991e2825876c7635fb50d9aab0f61923ba5f3b5edc746a8.
116Rust/Clippy/73Python pass; warnings identical; source hashes match.
Needs owner approval+update mode: py tools/install_test_build.py 0.14.5
--expected-sha256 <SHA> --port COM5. Check: change channel (and side B), wait
>=2s, power cycle -> same channel/side.

# Historical: 0.14.4 flashed on COM5; owner confirmed red/green LEDs

Owner approved flash. V2 loader ACKed all96blocks+final checksum, updater success.
ReceiptUTC2026-12-07T20:28:32.423310Z (artifacts/radio-0.14.4/flash_receipts).
Loader verification only. Apps/settings untouched. Red TX LED not yet confirmed.

# Historical: 0.14.4 red TX LED correction built, NOT installed

Owner on0.14.3: green RX LED WORKS (BK4829 GPIO1 confirmed); red TX does NOT.
PA1 is therefore not the red LED. Stock TX indicator callback0x08018418 (func ptr,
state0x2000023d) sets GPIO1=0,GPIO2=1 for on, GPIO2=0 for off; alarm0x08018f40
alternates GPIO1/GPIO2 -> red=BK4829 GPIO2 (REG33 bit0x04). 0.14.4: red set
before keying (green cleared), PA-cut STOP_GPIO snapshot clears red, enter_rx
rewrites both. PA1 no longer driven (back to 0.14.2 validated TX state).
94,920raw/98,384container/96blocks.
SHAb328e8f62d5125644bf5c3c7d853f6d0517f80cce92c6472874cf85cbebfdbd9.
112Rust/Clippy/73Python pass; warnings identical; source hashes match.
Needs owner approval+update mode: py tools/install_test_build.py 0.14.4
--expected-sha256 <SHA> --port COM5. Check red during PTT/APRS, green still on RX.

# Historical: 0.14.3 flashed on COM5; await normal restart and owner LED check

Owner approved flash. V2 loader ACKed all96blocks+final checksum, updater success.
ReceiptUTC2026-12-07T20:21:54.858576Z (artifacts/radio-0.14.3/flash_receipts).
Loader verification only, no executable readback. Apps/settings untouched.
NEXT: normal restart, then optional read-only
py tools/general_tx_check.py --kernel radio-0.14.3 --timing --boot --screen --aprs --port COM5
Owner LED check: green on received carrier, red during PTT/APRS. Not yet confirmed.

# Historical: 0.14.3 RX/TX indicator LEDs built, NOT installed

Owner reported RX/TX LEDs never light. Cause: set_tx_led/set_rx_led were empty
stubs (PRO pins never mapped). Stock v2_0_9/v1_0_92 disassembly: TX red = PA1
active-high (set after REG36 PA enable, cleared after PA cut); RX green = BK4829
GPIO1, REG33 bit1 (stock squelch open0x08014506/close0x08014b10). Evidence:
research/PRO_INDICATOR_EVIDENCE.md. PA7=flashlight identified, still not driven.
Change: indicators.rs + RX LED change-only cache, never written during TX lease;
RX LED cleared before keying; TX LED on after manual_voice_start success (incl.
APRS), off in manual_tx::stop and enter_rx. Band bits 0x78 untouched.
0.14.3 = 0.14.2 + LEDs. 94,816raw/98,384container/96blocks.
SHA31cfa1a2e4891f793d439ff0ebbdba85661348c7563319e6075e124ca663729f.
112 Rust tests, Clippy, 73 Python tests pass; build warnings identical to 0.14.2.
ABI/arena unchanged: all9 installed apps remain compatible; kernel-only update.
NOT flashed. Needs owner approval + update mode (PTT + both side buttons at
power-on), then: py tools/install_test_build.py 0.14.3 --expected-sha256 <SHA> --port COM5
After startup, owner check: green on received carrier, red while PTT/APRS TX.

# Historical: NEW RADIO02 fully provisioned; startup/GPS checked; await owner visual/RX check

NEWradio02, confirmedUV-5RH PRO GPS onCOM5, nowruns0.14.2. Kernel96blocks+checksum
ACKed; completefreshinstallation finished successfully. All9apps full32KiBslot
readbackmatch, full40KiBReaper match, OWN42stockchannels converted/readbackmatch,
approvedsingle10note jingle installed withuserpreferences. Observercoords/band
state cleared forfreshunit. Factorycalibration/readtables usedinplace fromTHIS
radio; no otherunit's calibration copied. ALLprotected0..190000 and1FE000..200000
compared exactly with its ownfullbackup afterwrites; unchanged. Commitmarker
verified, thenTXINH cleared andfullsettingsreadbackverified. No host RF keying.

Ownstock48KiBbackup path backups/radio-02-stock/20261207T192739_886888Z/
stock_configuration.bin SHA ff5c74547059d463326a984d398d6dec5d9ca804dc9969638b06d0dc51cd409d.
FULL2MiB backup radios/radio-02/external_nor.bin
SHA816a0794281dcde19bdc7b102e77d30b959c5d773e074cc8899b1320829d8551;
ownfirst64KCRC8331f5c6. This is config/resourcebackup, not executable rollback.
Plan b679f047fff51a0ddb1050ece7d9856907be8ad509823166a58e9124e976a47b.
Allperunitproof inradios/radio-02/{backup_report,plan,commission_report,
startup_status_report,provision_state}.json. Setupscriptidentityverificationbefore
writes usesfirst64K+metadatafromfullbackup; protectedregion checkedFULLafterwrites
(avoid redundantfull2MiB rereadbeforewrites). Alreadycommitteddevices refused.

PostcommitENDreset booted newassets. Finalreadonly generalcheck0.14.2 PASSED:
64MHz/100ms realtime, boot3701ms/image763,target3500, guard5448used696free,
GPSfixTRUE393642bytes0errors, RF4829/NORc46015/CPUID412fc230, battery2185/4bars,
idleLCDDACinput/output0,keypadOFF,normalPTTavailabletrue/TXINHoff/FLOCK9,
144.925MHzNarrow/Low selected. JakeTEXT/GPScallkey/approvedjinglepreservedprofile.
APRS OFF/5m/Current/UV5RH-1/blankCallsign/Low/Direct/Person/300msdelay;noTXevents.
FinalENDresetdone/COM5free. Do not keep resetting or reinstall aftersuccess.

Originalradio01 remains0.14.1 andownerconfirmed soundgood; thissetupdidnot touchit.
Newradio02 owner visualjingle/display/keypad/RX/TX checks areNOTreported yet;
softwareinstallationandGPSfix verified. AskownerReaper/jingleappearsandRXaudio.
Do NOTclaimphysicalTXRFoutputvalidatedon02. No additionalflashnecessaryunlessissue.
Futurefreshunits canuse0.14.2+commission_new_radio.py withTHEIR ownstock/fullbackup
andnewunitfolder; no needrebuildCRCperradio. SharedUIpreferencesare notfactorycal.

# Historical: NEW RADIO02 kernel flashed; restart then full backup/provisioning required

0.14.2 on NEWradio02 COM5: all96blocks+checksumACK, updater success.
SHAa3fe0c66ff2baab3d3371a58ec55d2dfebc5bd7f7852c758c195d3a9fd985fec.
ReceiptUTC2026-12-07T19:37:04.346389+00:00. Loaderverificationonly/no executable
readback. COM5free. NO apps/artwork/customsettings installed onthisunityet.
Do notcallcomplete or merelycheckmainandstop: freshunitneedsfullprovisioning.
Originalradio01 unaffected, remainsapproved0.14.1 with jingleconfirmedgood.

NEXT owner normalrestart/no buttons, COM5connected, normalmain. Startup mayhave
noReaper/tune becausecustomstorage notcommissioned yet. DefaultsTXinhibited.
Then immediately run:
py tools/commission_new_radio.py backup --unit radio-02 --kernel radio-0.14.2 --stock backups/radio-02-stock/20261207T192739_886888Z/stock_configuration.bin --port COM5
This validates ownstockprefix, hardware, noexistingcommit andbacksfull2MiBNOR.
Itcan take a fewminutes; maintainprogressupdates<=60s. No writes inbackup stage.
After END/reset wait>=5s, offlineprepare --unitradio-02 --kernelradio-0.14.2,
getexactplanSHA and apply --unitradio-02 --kernelradio-0.14.2
--expected-plan-sha256 ACTUAL --portCOM5. Hostplan checksfullbackup+assets; verifies
wholefreshNORsnapshotbeforeinitialization,usesownCRC32token,installsown42channels,
all9apps/fullslotreadback andReaper40KiB,verifiesprotectedfactory+tail,commitslast,
thenenablesnormalTXcontrols. Approved10notejingle is includedinfinalsettings.
Nevercopyradio01factory/calibration. Stockbackupfor02 SHA
ff5c74547059d463326a984d398d6dec5d9ca804dc9969638b06d0dc51cd409d.
Perunitfiles radios/radio-02/. Globalkernelmanifestinstalledtrue meansonlykernel,
NOTfreshunitapps or data. Newunit fullsnapshot/provisioning NOTdone yet.

# Historical: NEW RADIO 02 stock backup saved; 0.14.2 ready, need update mode

Owner confirmed0.14.1 approvedjingle "sounds good"; originalradio01 iscomplete.
Thenrequested flash aNEWradio, explicitlyconfirmed anotherUV-5RH PRO GPS onCOM5.
COM5CH340adapter1-2. Newunit initiallyupdate mode: readonlyDOWNLOAD returnedV2_00_00.
Askednormalstartup;ownerdone. Stockreadonlybackup succeeded at115200, modelBF-5RH,
stockv1_0_09/hardwarev1_0_0/date2026.09.19 07:07,42activechannels/notones/AM.
backups/radio-02-stock/20261207T192739_886888Z/stock_configuration.bin 49152B
SHAff5c74547059d463326a984d398d6dec5d9ca804dc9969638b06d0dc51cd409d.
Different fromradio01: NEVERuseoriginalunit's factory/calibration backup for02.
Perunitstate radios/radio-02/provision_state.json. No flash orpersistentwrites yet.

Prepared0.14.2 ONLYchange:fresh-unitINITIALIZE may carry thisunit's CRC32ofown
independentlysavedfirst64KiB, instead ofhardcodingradio01's CRC. Exact19Btoken
PRO3-INITIALIZE+LECRC; legacy15Btoken keepsoldCRC behavior. Firmwarestillchecks
JEDEC/existingcommit/actual64KiBCRC BEFOREerasingonlycustom64KiB. Alreadycommitted
unitsrefused; factory/calibration0..190000 andmetadata1FE000..200000 protected.
No audio/APRS/RF/UI changes. 108Rust/73Python/Clippy pass; all9apps identical0.14.1.
FINALartifacts/radio-0.14.2/UV-5RH_PRO_0.14.2_FRESH_UNIT.dat
SHAa3fe0c66ff2baab3d3371a58ec55d2dfebc5bd7f7852c758c195d3a9fd985fec
94,568raw/98,384container/96blocks, verifiedsource/package, NOTinstalled.

Newtools/commission_new_radio.py supports backup/prepare/apply with perunitfolder.
Freshkernelbeforecommit defaultsTXinhibited andexternalreadonly. Must captureFULL
2MiBNORundernewkernel andmatchstock49152prefix BEFOREanycustomwrites. Thenhost
planbindsfullbackupSHA,allapp/logo/settingsassets,andexplicitfirst64KCRCtoken.
Applyrefusesalreadycommitted/wrongCPU/RF/NOR/uninhibited. Itverifiesentire2MiB
stillmatchesbackup BEFOREwrites; convertsOWN42channels; installsall9apps/fullslot
readback; logo40KiB/readback; verifiesALLfactory0..190000+tail unchanged; commits
markerlast; onlythenclearsglobalTXINH infinalsettings. Complete backupnotexecutable.

NEXT physicalUPDATE MODE COM5needed (currentlynormalafterstockbackup). No extra
permissionneeded, useralreadyrequested newunitflash. OnceReady:
py tools/install_test_build.py0.14.2 --expected-sha256
a3fe0c66ff2baab3d3371a58ec55d2dfebc5bd7f7852c758c195d3a9fd985fec --portCOM5.
Normalrestart/main (appsnotinstalledyet, noReaper/tune untilprovision).
py tools/commission_new_radio.py backup --unit radio-02 --kernel radio-0.14.2 --stock backups/radio-02-stock/20261207T192739_886888Z/stock_configuration.bin --port COM5
This readsfull2MiB with10sprogress, savesradios/radio-02/external_nor.bin/report.
Then prepare --unitradio-02 --kernelradio-0.14.2 (offline). ReadplanSHAoutput.
Then apply --unitradio-02 --kernelradio-0.14.2 --expected-plan-sha256 ACTUAL --portCOM5.
Wait>=5s aftereachENDreset before nextsession. Fullread/protectedverify take time;
maintain progress commentary<=60s; shellsessionpolls<=30s. No PC RF keying.

Settingsprofile source islatestverifiedradio01 USERPREFERENCES168B (includesapproved
10notes,Reaper,GPScallbutton,Jake,FLOCKunlocked); observercoords andbandmode cleared.
This isNOTfactorycalibration. Newunitcalibrationreadinplace atoriginalC000 etc.
DuringsetupTXINHtrue; afterverifiedcommitfalse. APRSdefaultOFF/UV5RH-1/callsignblank;
newusercaneditDeviceID/Callsign. Ownchannels preserved; noUI bandassignmentscopied.
AfterprovisionENDbootsReaperandcorrecttune. Verifygeneralstatus --kernelradio-0.14.2
--timing --boot --screen --aprs. NeedownerRX/audio/GPS/buttonchecks fornewunit.
Use perunit reports rather than overwrite radio01 devicevalidation facts.

# Historical: approved single melody installed and startup checked; await owner sound confirmation

0.14.1 flashed earlier, owner main. Initialreadonlystartup passed: target3500,
main3697ms/image762,64MHz,guard5392used752free,oldAPRScfgpreserved. First tune
configurationhandshake missed reboot; no writes occurred. Wait6s thenconfigure
succeeded. Current168Bsettings read in same session, approved96Btune exactNOR
readback verified. Only melodybytes changed; all other settings/Jake/TZ/bootflags
preserved. APRScustomstore untouched. New10-note score now saved, NOT old20note.

Approved C#6 F#5 F#5 C#6 F#5 F#5 C#6 F#5 D6 F#5 ONCE; 250ms slots/8msgaps,
1100/740/1180Hz exactly aspreview. Newplayer usesabsolutetiming; no RF keyed.
Post-tunereboot readonlycheck PASSED (startup_after_tune_report.json): main3693ms,
image762,target3500,64MHz/actual100ms,guard5400used744free,LCDquietDAC0/keypadoff.
GPSpowered10873bytes/4aggregateerrors/nofix inthissnapshot (also nofixbeforetune;
no errorrate/growingissue measured). Do not claimGPSfix. RFidle/PTTreleased/TX0.
462.5625WIDE/Medium,TXINHoff,FLOCK9,Jake unchanged. APRS OFF/30s/Current/UV5RH-1,
CallsignemptyfallbackID,Low/Direct/Person,300msTXdelay unchanged; sent0,pendingfalse.
All9apps retainedcompatibleinstalled from0.14; no new app/artworkwrites/readback.
FinalENDresetdone/COM5free. User toldcheckrestartsandmayplayoneadditionalstartup;
replays causedbyCPSresets, not phrase repeat. Avoid more automaticresets now.

NEXT owner listeningconfirmation: Does ONE2.5s phrase matchapprovedpreview in
pitch/tempo andfinishbeforemain~3.7s? Do not reflash/rewrite aftersuccess. Ifuser
confirms, mark audible_preview_match_owner_confirmed true. No newsourcechanges
needed. Newmelody107Rust/68Python/Clippy passed beforeflash. Source/packageSHA
still ef6e4a2a146ddcf55b86afb2e8bbaa8c0a33a85de2193682d4c0dbefee05e22a.

# Historical: 0.14.1 flashed; restart/main then apply approved single melody

Owner retriedflash. COM5 V2loader ACKed all96blocks andfinalchecksum; success.
Exact SHAef6e4a2a146ddcf55b86afb2e8bbaa8c0a33a85de2193682d4c0dbefee05e22a.
Receipt UTC 2026-12-07T19:13:11.726077+00:00. Loader verification, not independent executable
readback. COM5free. No external app/artwork/settingswrites; approvedscore NOT
applied yet, storedold0.14melody still20notes. Don't assume newaudio untilnextstep.

NEXT owner normalrestart/no buttons, main andCOM5connected. Capture:
py tools/general_tx_check.py --kernel radio-0.14.1 --timing --boot --screen --aprs --port COM5
Expectedtarget3500 (main~3.7s), guardintact/healthyclock; preserve actualAPRScfg.
Then REQUIRED, alreadyauthorized by approvedpreview andflashrequest:
py tools/configure_boot_tune.py --kernel radio-0.14.1 --port COM5 --apply
This readscurrent168Bsettings, updatesonlybootcontrols+melody, verifiesreadback,
ENDreset playscorrectonepass10notes. Exactscore41,34,34,41,34,34,41,34,42,34 with
8unitmarkers thenzeros; newnativeplayer recognizes it and clocks250ms slots,
8msgaps, exactapproved1100/740/1180Hz. Legacycustomscores keepold30msplayer.
DoNOTforgettoneconfig: firststartupafterflash maystillplayoldfasttwo-passscore.
Afterapply haveownerconfirmone2.5sphrase matchespreview whileReaperfades; verify
postboot timing/guard once. No app/artworkuploadsneeded; all9binaryidentical0.14.

# Historical: 0.14.1 ready; flash handshake timed out; need update mode

Owner approved mixed-octave2.5s preview and explicitly said flash. Built0.14.1,
verifiedsource/package,107Rust/68Python/Clippy pass, all9apps byteidentical0.14.
Attempted COM5 flash: port opened, but NO loader response. Updater stopped
BEFORE erase/program; no flash/NOR/settings changes. Radio should remain0.14.
FailedreceiptUTC2026-12-07T19:09:39.029819Z; COM5free. Need physical update mode,
not newpermission. Ask poweroff, holdPTT+bothsidebuttons,poweron,dark screen.

FINAL artifacts/radio-0.14.1/UV-5RH_PRO_0.14.1_APPROVED_JINGLE.dat
SHAef6e4a2a146ddcf55b86afb2e8bbaa8c0a33a85de2193682d4c0dbefee05e22a
94,528raw/98,384container/96blocks. NOT installed. Exact approvednotes once:
C#6 F#5 F#5 C#6 F#5 F#5 C#6 F#5 D6 F#5. Fixed250ms slots,8msgap,2500mstotal.
Indices41/34/42; localplayer uses explicit1100/740/1180Hz to match preview
exactly (generic oldtable would1110/740/1170). Table itself unchanged.
STARTUP_TUNE96B hash a8fc942044de8cec259776b0600730f18b2b34427a5fd5b6b154113a6dfc95ab.
Serialized10notes marker8units, zeroendpadding76B. New speaker-only exactplayer
recognizes this exactscore, uses absolutetime (not30msquantization). Other saved
scores retain legacyplayer. Tone register overhead absorbed;coremock verifies
250ms starts/full2.5s acrossclockwrap and cancellation alwaysmutes. No RF path.
Bootfade TOTAL_MS3500 (main~3.7s) giveslogo~0.76s+fullmelody room before3400msabort.
Host general check accepts3500target for0.14.1; oldversions retain3000checks.
APRS/callsign/voice/settings ABI/apps/art unchanged. Both approved changesauthorized.

NEXT onceownerready: install_test_build.py0.14.1 --expected-sha256
 ef6e4a2a146ddcf55b86afb2e8bbaa8c0a33a85de2193682d4c0dbefee05e22a --port COM5.
After successfulflash need normalrestart/main. FIRSTcapture general_tx_check
--kernelradio-0.14.1 --timing --boot --screen --aprs (3500budget). Then REQUIRED:
py tools/configure_boot_tune.py --kernel radio-0.14.1 --port COM5 --apply
Reads current168Bsettings, changesonlybootcontrols+melody, verifiesreadback,
ENDreset startsapprovedtune. Kernel flash alone retains old20note score, so don't
skipthisstep. Script supports old0.14tune ifexplicitlyselected but defaultsnew.
Haveowner confirmexact10notesonce matchpreview/tempo/octaves andno cutoff.
Thenreadonlypostboot measures~3.7s andguard. No extra app/artworkwrites needed.
Do not repeatbuild (resets installedflag) ormodify sourceafterpackageverification.

# Historical: revised mixed-octave startup PREVIEW only; radio unchanged

Owner clarified exact pitches: C#6 F#5 F#5 C#6 F#5 F#5 C#6 F#5 D6 F#5,
played ONCE with same timing as previous shorter eighth-note preview.
Created artifacts/startup-preview-120bpm-mixed-octaves/
sequence_once_Csharp6_Fsharp5_D6_120bpm_eighths.wav and preview_manifest.json.
10notes x250ms=2.5s,120BPM eighthnotes. Same8ms note separation,3msattack/6msrelease,
mono48kHz16bit, same radio-table pitches1100/740/1180Hz (C#6/F#5/D6).
Only F# octave changed relative to previous shorter preview. Duration, note count,
format and clipping checks passed. No firmware/source/settings/COM/RF changes.
Await user feedback; do not flash from this preview-only request. Installed0.14
still plays prior20notes90ms. Later implementation must update approved melody,
30ms duration rounding, bootdeadline (2.5s plus~0.76slogo exceeds3s), and tune
installer validator. These mixed octaves use indices41/34/42, all already within
existing A2..F6 table, so no F#6/table extension is needed for THIS revised tune.

# Historical: preview only for slower, higher startup tune; radio unchanged

Owner confirms APRS good on0.14. Tune too fast and low; requests ONE repeat,
about120BPM, one octave higher. Then explicitly requested a PREVIEW BEFORE FLASH.
No firmware/source/settings/radio changes this turn, no COM sessions or RF.
Prepared artifacts/startup-preview-120bpm/ with WAV and manifest:
- sequence_once_octave_up_120bpm.wav:10notes,one/beat,500ms,5.0s.
- sequence_once_octave_up_120bpm_eighth_notes.wav:10notes,two/beat,250ms,2.5s.
Both use owner-supplied C# F# F# C# F# F# C# F# D F# exactlyonce, octave6.
Frequencies exactlydouble installed550/740/590 ->1100/1480/1180Hz. Brief8ms
separation between notes, mono48kHz16bit, duration/clipping checks pass.
These are synthetic previews, not physical radio audio. Await user tempo choice
before implementing/applying changes. Do not reflash from preview request.

Implementation notes for later: current pitch table supports onlyA2..F6
(45entries); F#6 needs46th entry148 so must extend table and bounds validators.
Current duration units30ms cannot encode500/250ms exactly; can distribute16/17
or8/9 unitdurations to approximate120BPM. Current boot deadline3s including~0.76s
logo load: a5s phrase requires extending startup; even2.5s phrase plusload exceeds
3s. Preserve whole chosen phrase; user requestedtempo/one repeat overridesprior
speed. Explain startup duration when implementing. Oldconfigure_boot_tune.py
still validates20notes90ms; must revise expected approvedsequence for newbuild.
Radio remains0.14 with20notes90ms (2repeats); currentAPRScallsignfeature confirmed
working byowner. No furtheraction until user steers after listening topreview.

# Historical: 0.14 startup and tune installed; awaiting audible confirmation

Owner main after0.14 flash. Read-only startup check PASSED:64MHz, actual100ms,
main3193ms, guardintact5392used/752free. Current462.5625WIDE/Medium, TXINHoff,
FLOCK9,JakeTEXT; APRS ownerinterval30s preserved, OFF/Current/UV5RH-1/Low/Direct,
newCallsign empty (IDfallback), pendingfalse/sent0. No host TX.

REQUIRED tune install COMPLETED: configure_boot_tune.py --kernelradio-0.14
--portCOM5 --apply. Saved current168B settings before/after, onlybyte31(soundON)
and melody72..163 changed; logo modealready2 andothermelodytailalreadyzeros.
Exactfullreadbackverified; all other legacysettings inclJake/GPSoffset unchanged.
20user-supplied notes, indices29/34/30 octave5,90ms each, twoidentical10notephrases.
CPS ENDreset started jingle; no APRS/app/artwork writes or RF keying by tools.

Post-reset readonly check PASSED, savedstartup_after_tune_report.json:
main3198ms/image763ms (3sbudgetretained), guardintact5400used/744free,
GPSfixtrue26077bytes0errors, timeoutquiet/DACinput0/output0/keypadlampsOFF,
PA5analog0/DACenabled. APRS config andvoicefrequency/power unchanged, callsign
blankfallbackUV5RH-1. Final ENDreset done COM5free; tune playsoneachreset now.
All9apps retainedmatchingbinaryABI, markedinstalled with no new appreadbackclaim.
manifest+software_validation startup/tuneAppliedtrue; audibleconfirmationfalse.

NEXT askowner whether both10-note repeats audiblycomplete duringReaperfade and
whetherpitch/tempo acceptable. NativeAPRSmenu includesCallsign afterDeviceID.
No initialcallprovided; doNOTinstall K7ABC-7 (testfixtureonly). Theycaneditrealcall
onradio. Source becomesCallsign and ID:<device-label> remains inAPRScomment.
Prior ownerreportedAPRSworks on0.13.1; newcallsignRFinterop notindependently
recorded/decoded. Don't reflash, rewrite tune, or keep resetting aftersuccess.
Ifuserreports truncated/incorrectsound, use capturedtune andactualbootdeadline;
sourcealreadycontains20notes butphysicalaudibilitynotyetconfirmed.

# Historical: 0.14 flashed; restart/main then enable supplied startup tune

Owner requested flash; COM5 V2 loader acknowledged all92blocks and finalchecksum.
Exact SHA261cf362d2dc5ef326579797dac5741ef8f2b95f9c70316b6b46b17575d58447.
Receipt UTC 2026-12-07T18:44:45.826305+00:00. Updater success; no independent executable
readback. COM5 free. No settings/app/artwork/NOR writes yet. Tune NOT enabled.

NEXT owner restart normally/no buttons, keep COM5, report main. Readonly:
py tools/general_tx_check.py --kernel radio-0.14 --timing --boot --screen --aprs --port COM5
Preserve their current APRS config (owner reports APRS works; may be enabled or
custom interval/frequency now). Separate Callsign initiallyempty, fallback ID.
New embedded config tag APR2 within APR1 diagnostic wrapper; legacyAPR1 records
loaded without write or loss. Do not force APRSdefaults or example testcallsign.

THEN REQUIRED, already authorized by supplied notes:
py tools/configure_boot_tune.py --kernel radio-0.14 --port COM5 --apply
Reads actual current168Bsettings, backs up, changes only boot mode/sound30/31
and melody72..167, exactreadback, END resets and plays20-note sequence.
Kernel flash ALONE retains previous sound flag/melody; don't forget this step.
User supplied C# F# F# C# F# F# C# F# D F#, repeatedtwice; octave5,90mspernote.
Have owner confirm bothrepeats finish during Reaperfade/main~3s and newCallsigneditor.
Further readonly --boot can measure actualjingle startup. All9apps identical
installed0.13.1; no app/artworkuploads needed. Hardware stack check pending.

# Historical: 0.14 callsign + supplied startup notes ready; NOT flashed

Owner reports "APRS works now" on installed 0.13.1. This is owner confirmation,
not an independently recorded/decoded RF test. Requested a separate Callsign
in APRS plus startup music. Initially declined supplying a copyrighted theme;
owner then supplied this exact sequence: C# F# F# C# F# F# C# F# D F#, twice.
Implemented only that user-supplied pitch sequence (no original-song lookup).
Octave 5, 90 ms each, 20 notes, nominal1.8s; same 3s total Reaper fade/deadline.
No initial callsign supplied; field starts empty / "Use ID", editable on radio.

0.14 adds Callsign immediately after Device ID. Valid nonempty Callsign is the
AX.25 source, with the independent Device ID appended as ID:<label> in the APRS
comment. Empty Callsign keeps existing Device-ID source behavior. Device label
can be9characters (spaces/hyphens/letters/digits); Callsign max6alnum+SSID0..15.
Clearing device label does not disable beacons if Callsign valid; no valid
source disables them. Same editor controls as existing ID. Jake TEXT unchanged.

APRS record remains32bytes, same sector/wear-level layout. New APR2 uses old
reserved bytes23..31 for9char Callsign; APR1 reads migrate to blank Callsign
without changing frequency, interval, enabled, power, path, ID or symbol. No
write at boot. Next explicit edit appends APR2. Real wear-level/NOR model proves
no erase during migration; mixed/unknown data protections retained.
Read-only Q4B7 wrapper still APR1, embedded config APR1 or APR2; host parser
supports both. No API/arena/app changes; all9 packages identical0.13.1.

Startup notes live in hardware-core boot_tune.rs and default settings melody.
Existing stored BOOTSND/melody are preserved until installation step below.
Prepared startup_tune.bin96B SHA5951db6a660304ce34388d2673ef29a198dd032de046fb96200d41a279a81ef0.
20 notes (indices29,34,34,29,34,34,29,34,30,34 repeated; each3x30ms).
Synthetic tone preview startup_tune_preview.wav; actual-radio listening pending.
The existing speaker-only play_boot_tune runs inside show_boot and never keys
RF. configure_boot_tune.py reads CURRENT settings in same write session,
changes only30/31 and72..167, verifies exact readback, ENDreset playsjingle.
Existing settings menu BOOTSND can still disable. No setting/NOR writes now.

COM5 absent this turn (could not open port); no radio sessions/flash/writes/TX.
An attempted readonly general status saved a failure report; original successful
0.13.1 startup_status_report.json remains intact. Do not infer radio failure
from unplugged COM. Work completed offline and original radio remains0.13.1.

FINAL artifacts/radio-0.14/UV-5RH_PRO_0.14_CALLSIGN_BOOT.dat
SHA261cf362d2dc5ef326579797dac5741ef8f2b95f9c70316b6b46b17575d58447
94,056raw/94,288container/92blocks. Source/package verified, NOT installed.
106Rust/67Python/ClippyDwarnings pass; all8 production APRS vectors (4legacy,
4callsign with device label) decoded by DireWolf1.8.1 synthetic WAV. UI preview
screens/callsign_preview.png inspected. Actual ARM main frame2128 vs2112(+16),
8KiB arena20000800 unchanged. Physical stack and tune completion pending.

NEXT owner reconnectCOM5 and update mode. Authorized firmware work; no new
permission needed, only physical mode. Flash install_test_build.py 0.14
--expected-sha256 261cf362d2dc5ef326579797dac5741ef8f2b95f9c70316b6b46b17575d58447
--port COM5. Ask normal restart/main. Capture general_tx_check --kernelradio-0.14
--timing --boot --screen --aprs before changing settings. Legacy owner APRS
configuration may have changed since0.13.1 initial snapshots: preserve actual
current values; don't force defaults or turn beacons off unnecessarily.
THEN REQUIRED: py tools/configure_boot_tune.py --kernel radio-0.14 --port COM5 --apply
This enables logo/sound and supplied notes, verifies readback, END resets and
plays tune. Don't forget: kernel flash alone retains old sound OFF/old melody.
Have owner confirm both10-note repeats finish while logo fades and main appears
~3s, and check new Callsign editor. Calling general status again after restart
can measure boot timing. New Callsign defaults empty; don't assign example
K7ABC-7 from tests to the actual user. User can supply their initial call or edit
on radio. Confirm source/comment on actual decoder if available; only previous
owner general APRS "works" is confirmed. No external app/artwork uploads needed.

# Historical: 0.13.1 startup checked; waiting for owner APRS interval save

Owner main. Readonly general check --kernel radio-0.13.1 --timing --boot --screen
--aprs PASSED. Boot3193ms/image762,64MHz/actual100ms, guardintact5376used768free.
APRS OFF/UV5RH-1/5m/Current/Low/Direct,sent0,pendingfalse, GPS enabled3549bytes0errors
but not fixed in startup snapshot. Current RX-onlyweatherchannel0 WX LV explains
blankTXfreq/normalTXfalse; VFO A462.650/B144.925 retained. No RF keyed by tools.

Additional readonly before-first-save session captured full4096B physical1F8000,
1F9000,1FA000 (reservedsector and neighbors), settings168B,VFO64B,first512Bchannels
under artifacts/radio-0.13.1/before_first_save*. ReservedAPRS sector still original
4096 zero filler: boot performed no initialization writes. Legacysettings+VFO
exactly match snapshots before0.13.1. CPS ENDreset done COM5free. All9apps retained
compatible/installed with sameABI/packages; no appwriter/newappreadback claimed.

NEXT owner MENU->APRS->Interval, MENUcycle5m->10m->30s, leaveBeaconsOFF,
EXITbackto main and tell done. ThenFIRSTcapture status+APRSsector, verifyAPR1
record CRC andconfig interval30s/OFF/UV5RH-1 plus legacysettings/VFO/channels and
adjacentguards unchanged. ENDreset, reconnectreadstatusagain toproveinterval
persists. No PC TX. Ifactualsave fails capturestatuserror/sector beforeanywrite.
Afterpersistence confirmed, decideownerbeaconinterval andreportchannel; current
WXreceive-only channel cannot beacon, must select462.650VFO orcustomtestfrequency.
StillneedphysicalAPRSAFSKtiming/deviation+independentdecoder fromactualRXaudio;
hearingstatic alone doesnotproveAPRScorrect. EarliermenuRX/PTT checks pending.

# Historical: 0.13.1 flashed; normal restart and first APRS save pending

Owner ready in update mode. COM5 V2 loader acknowledged all 92 blocks and final
checksum; updater success. Exact package SHA256
205fbb5d39817e2144676da20dab959b4aa6c61b9d39769a3d8b27954072fb20.
Receipt UTC 2026-12-07T16:36:27.871356+00:00. Loader verification only, no independent
executable readback. COM5 free; no external NOR/app/artwork/settings writes.

NEXT owner restart normally/no buttons, confirm main with COM5 connected.
Run general_tx_check --kernel radio-0.13.1 --timing --boot --screen --aprs.
Then ask owner APRS -> Interval -> 30s, leaving Beacons OFF, EXIT back to main.
Read APR1 status and saved sector to verify first-save of original zero filler;
CPS END/reset then reread settings once to prove restart persistence. Preserve
legacy168Bsettings/VFO/channels and guards around physical1F9000. No host TX.
RX-only WX channel0 is selected, VFO A462.650/B144.925 intact, not TX corruption.
APRS defaults UV5RH-1/5m/Current/Low/Direct/OFF until owner changes. Physical
APRS RF timing/decoder and older menuRX/PTT owner checks remain pending.

# Historical: 0.13.1 APRS persistence fix ready; awaiting update mode

0.13 installed and owner confirmed main. Read-only COM5 status now succeeds:
64MHz, real100ms delay, 3.194s boot, stack guard intact/5376used/768free;
GPS fix true (2 aggregate errors over15902bytes, not growing rate measured).
APRS OFF/UV5RH-1/5m/Current/Low/Direct, sent0/pendingfalse. Host pro_readback
allowlist had omitted new readonlyQ4Bselector7; narrowly added7, reject8+,
64Python tests pass. No firmware reflash needed for that host correction.

Reported TXfreq1666666650 is the blank FF TX field of selected RX-only weather
channel0 WX LV (162.550MHz RX). NOT corrupt selected RX frequency or a TX bug.
VFO A462.650MHz, B144.925MHz intact; normalTXunavailable is expected on weather.
No savedchannel/settings were changed. Startup_settings.bin andstartup_vfo.bin
saved. General check ENDreset done andCOM5free. All9 apps retained compatible,
no new appwrites/readback. Physical APRS transmission/decoder still pending.

Read-only persistence preflight found reserved physical1F9000 entirely ZERO,
not FF. It EXACTLY matches original fullbackupsector. Prior0.13 saveguard would
refuse it, making all APRS settings edits fail. No on-radio save attempted and
no NOR writes performed. Complete sector backed upstartup_aprs_sector.bin.

0.13.1 fix permits claiming ONLY a uniform 4096B zero-filled or FF-filled sector,
or updating a valid existingAPR1. Entiresector inspectedbeforewrites; mixed,
unknown or corruptdata is still refused. Writes only whenowner saves anAPRS
setting. Tests execute realwear-level writer withNOR1->0semantics: both initial
fillpatterns, unchanged-save no-op,150record rollover, unknown/mixed untouched.
All102Rust,64Python,Clippy pass. All9packages identical0.13 (no appupload).
No changes to voice, AFSkcodec/timing, menu, GPS, display, existingsettings ABI.

FINAL artifacts/radio-0.13.1/UV-5RH_PRO_0.13.1_APRS_STORAGE.dat
SHA256205fbb5d39817e2144676da20dab959b4aa6c61b9d39769a3d8b27954072fb20
93,504raw/94,288container/92blocks. Source/package verified; NOT installed.
Next owner update mode COM5, then install_test_build.py 0.13.1 --expected-sha256
205fbb5d39817e2144676da20dab959b4aa6c61b9d39769a3d8b27954072fb20 --port COM5.
After normalrestart/main: general_tx_check --kernel radio-0.13.1 --timing --boot
--screen --aprs; defaults should remainOFF. Haveowner edit interval to30s while
beaconsOFF, returnmain/reconnect, inspect readonlystatus+sectorAPR1 toprove first
save/persistence. Can restore5m aftertest throughmenu; preserve all legacy168B
settings, channels, VFO, adjacentsectors. Don'tkeyTX onPC. Owner mustselectvalid
reportfrequency (or leaveWXchannel to462.650VFO) beforeSendnow. Need realdecoder
not just hearingstatic tovalidateoverair. PreviousoriginalmenuRX/PTT ownerchecks
remainunreported. Do not erase reservedsector fromhost; fixedfirmware initializes
it whenowner saves. No new buttons/skill/approval requirement: needphysicalmode.

# Historical: 0.13 flashed; normal startup and APRS status pending

Owner requested flash. Exact 2f7a607a14f5c90cb8fe82b5e37cc76a8bf732d2ff135940bdb9dd76cfd16a8a
installed on COM5. V2 loader acknowledged all 92 blocks and final checksum;
updater returned success. Receipt UTC 2026-12-07T16:29:37.441514+00:00.
This is loader verification, not independent executable readback. COM5 is free.
No external app, artwork or settings writes were performed; all nine existing
apps retain their slots and ABI. Beacons default OFF, station UV5RH-1.

NEXT owner power off/on normally without buttons, confirm main screen. Then:
py tools/general_tx_check.py --kernel radio-0.13 --timing --boot --screen --aprs --port COM5
Save startup report before another session. Check guard/stack, LCD DAC/boot,
APRS beacons OFF, UV5RH-1, Current, 5m, Low, Direct. Mark apps retained installed
after healthy startup, based on the exact matching package hashes. Test the new
launcher and APRS editors; physical APRS interoperability still pending.
Do not repeat firmware or asset writes after successful startup.

# Historical: 0.13 APRS/menu build ready; NOT flashed

Owner confirmed the 0.12.2 LCD polarity fix: "that was it". Current installed
kernel remains 0.12.2; no COM5 session, flash, settings or external-NOR writes
were performed while building 0.13. Programming page was renamed UV Channels.html
and both its document title and visible h1 now say UV Channels.

Owner requested the launcher order Settings / Channel Manager / Apps / Text /
GPS / APRS. Apps holds Search/QT, Spectrum, Band Sweep, Fox Hunt, Rpt Finder, FM.
Added native APRS beacon TX with standard Bell 202 1200/2200Hz at1200baud,
AX.25 UI, CRC16/X25, HDLC flags/stuffing/NRZI. Owner APRS station ID UV5RH-1;
separate from existing Jake TEXT signature. Beacons default OFF,5m,Current
(displayed main RX frequency, simplex),Low,Direct,Person,300ms TXdelay.
Intervals exactly30s/1m/2m/5m/10m. MENU cycles settings; customfrequency7digits
1443900->144.3900MHz; empty->Current. ID UP/DN chars,#right,*left,digitsdirect,
MENU save/EXITcancel/holdEXITclear. ClearingID disablesbeacons. Otherrows Path,
Power,Symbol,TXdelay,Sendnow,GPSpresence,Status; Sentcount onSendnow row.

APRS gets fresh navigation only, waits for no PTT/voiceRX/nativeeligiblemenus/Settings/ChannelManager,
defersRFoverlays/scanners/editors, listens150ms onreportfrequency with tone
squelch removed and restores actualwatchingside/config afterward. Busyretry5s.
ExistingTXINH/FLOCK/hardwarecalibration apply. Packet path disablesMICbeforePA,
usescalibratedPA, noANI/subaudio/scramble/roger/tail, cutsPA BEFOREgenerator
cleanup onallstreamoutcomes. Physical PTT closes menus/cancels pendingbeacon,
GPScurrenteditor shortcuts cancel so autobeacons cannot be permanentlypaused.
Nativepackettransmit bounded2400symbols; NACK/missingDWT/lateness>10%/PTT/lease
abort. DWT fractionaldeadlines for8/64MHz; dedicated samepins2-wire writer uses
true2us holds (oldbus intended2us loopactually~6us). OnlyshortRFword masksIRQs;
boundedGPS8bytes/8symbols maintainsqueue. MustVERIFYphysicalDWT/BK4829tones,
deviation/amplitude andactualonairdecoder; softwarepasses doNOTproveRFinterop.

APRSconfig32B APR1 savedwearlevel independentlylogical19B000->physical1F9000,
4KiB. Newsector onlyclaimedifentirelyerased orvalidexistingAPR1. Unknown/corrupt
nonemptysector returnsSavefailed/off without erase. Overlaywriters cannot touch
this reservedsector. Existing168Bsettings/ABI9B26CCA/8KiBarena/nineflashslots,
Reaper/orangetheme,LCDoff0/fade,andfactorydataunchanged. No flashwritesatboot
orperbeacon. APRS RXdecoder/digi/IGate NOT implemented (beaconTX scope).

FINAL artifacts/radio-0.13/UV-5RH_PRO_0.13_APRS.dat
SHA256 2f7a607a14f5c90cb8fe82b5e37cc76a8bf732d2ff135940bdb9dd76cfd16a8a
93,424raw/94,288container/92blocks. Manifest installedfalse/hardwarevalidatedfalse.
All100Rusttests,ClippyDwarnings,63Python testsPASS. ActualnativeAPRScontroller,
editors,incrementalrenderer andsymbolwriter exercised onhostGPIO/cycle/RF model;
allfour productionencoderpathvariants decodedindependentlybyDireWolf1.8.1
fromSYNTHETIC48000HzWAV. See aprs_vectors/direwolf_report.json. ActualARMmain
prologue2112B vs2008(+104), reportmain_stack_report.json; physicalhighwaterpending.
Allnine 0.13-apps packages byteidentical0.12.2/installedABI; see retained_apps_report.
No app/artwork/settings upload needed for0.13. Screenspreview in0.13/screens/.

NEXT whenownerrequestsflash: update-modeCOM5, use install_test_build.py 0.13
--expected-sha256 2f7a607a14f5c90cb8fe82b5e37cc76a8bf732d2ff135940bdb9dd76cfd16a8a
--portCOM5. Need normalrestart/main, readonly general_tx_check --kernelradio-0.13
--timing --boot --screen --aprs. APR1 Q4Bselector7 is64B config+TXcount,lastsent,
lastfreq,symbols,maxlatecycles,CPUHz/pending/fix. Host--aprsparses it. Must see
beaconsOFF,UV5RH-1,current,5m/Low/Direct andhealthyoldscreen/guard. Testlauncher
andAPRSeditors,save/restartONLYdesiredAPRSchanges; checkoriginalsettingsuntouched.
Thenmanual Sendnow withrealGPS andmatchingseconddecoderfrequency (ownerhassecond
UV5RMPLUS only; hearingAFSKalone is NOT successfulAPRSdecode). A recordedsecond
radio audio file can be decodedwithlocalDireWolfatest tovalidateRF. Add RXdecoder
onlyiflaterrequested. Earlier0.12 ordinarymenuRX/PTTphysical ownerchecks remain
unreported, although priorvoice andnewLCDbehavior areownerconfirmed.

# Historical: 0.12.2 flashed; normal restart/LCD-zero diagnostics pending

Owner requestedflash. Exact6051ac774848509321b95bf669a52d3a39b28dc4c639e43dd98ebc91d8987cf9
installed onCOM5; ALL84blocks/finalchecksum acknowledged, updater success.
ReceiptUTC2026-12-07T04:05:34.546280Z; no independent executable readback.
COM5free. No externalapp/logo/settingswrites. Need ownernormalrestart/main and
COM5connected. Then general_tx_check --kernelradio-0.12.2 --timing --boot --screen;
markall9appsretainedinstalled ifhealthy. Ifnotalreadyquiet, wait16sfromENDreset
then --screen; needLCDDACinput0/output0, PA5mode0, DACEN2bitset, remaining0/onfalse,
keypad_lamps_offtrue. Actualowner screenDARK+visiblefade+whiteflashabsencerequired;
don'tclaimphysicalsuccessfromregisters. EarliermenuRX/PTTownerchecksstillpending.
Don'trepeatkernel/artwork/appwrites aftersuccess.

# Historical: 0.12.2 LCD polarity correction ready, NOT installed

Owner explicitly reportsstillWHITEatidle on0.12.1. Furtherobservation: KEYPAD
lights turnOFF, Reaper DOESNOTfadein. This separatesPD2keypadlamps fromLCD.
PriorpositivePD2ODRhighwasNOT LCDoff proof. RootcauseinverseLCDDACpolarity copied
frompublishedV1_0_92. ActualpublishedV2_0_9 on0x0800BD00/off0x0800620C emulation:
LCD DAC2 OFF=0; onlevels1800/2000/2200/2400/4095 (positivepolarity). PD2 still
keypadactive-low. Evidence research/pro_lcd_keypad_polarity.json includessha/trace.
No arbitrary GPIOprobing, no otherhardwarewrites thisturn; onlyofflineresearch/build.

FINAL artifacts/radio-0.12.2/UV-5RH_PRO_0.12.2_LCD_POLARITY.dat
SHA2566051ac774848509321b95bf669a52d3a39b28dc4c639e43dd98ebc91d8987cf9
84,108raw/84blocks/86,096container. NOT installed. 88Rust/60Python/Clippy pass.
All9 apps byteidentical0.12.1/0.11, ABI/arena unchanged, mainframe2008 unchanged.
Source/packageverified. ActualcompiledARMpre_init emulation confirmsLCD0 and
keypadoffbeforestackpaint. NewpositiveDACcurve0..2400 withsamefinalnormalbrightness.
Earlyinit enablesGPIOA/DandDACclock, presetsPD2high, setsDAC2data0, enablesDAC2,
selectsPA5analog onlyafter0 prepared. boardinitialDAC2valuealso0 (was4095).
Retainpanelblank-untilGRM/timeout/menuRX/PTT/full3sboot andallassets/settings.
BKL2selector6 now32B includesDACinput/output/control/PA5mode. Host --screen
labelsPD2keypad_lamps_off andlcd_brightness_zero; no misleadingbacklight_gate_off.
Currentradio0.12.1stillwhite; artwork/settingsneverrewritten.

NEXT physicalupdate then py tools/install_test_build.py 0.12.2 --expected-sha256
6051ac774848509321b95bf669a52d3a39b28dc4c639e43dd98ebc91d8987cf9 --port COM5.
Ask normalrestart/main. Run general_tx_check --kernelradio-0.12.2 --timing
--boot --screen; markall9appsretainedinstalled afterstartup. Quiet16sfromENDreset
ifnotalreadyidle, --screen: remaining0/onfalse/keypadofftrue/DAC0 plusDACoutput0,
controlEN2set/PA5mode0. NeedOWNERphysicaldark/wake andwhitebootabsence/actualfade.
Do NOTcallregisters proofvisualsuccess; previous2attempts failedduetofamilypolarity.
PendingearliermenuRX/PTTownerchecks afterdisplayconfirmed. Noapps/logowrites.

# Historical: 0.12.1 startup and PD2 keypad-off verified; owner LCD-off disproven

Owner "min" interpretedmain. general_tx_check --kernelradio-0.12.1 --timing
--boot --screen SUCCESS, savedstartup_idle_gate_verified_report.json. Main3189ms,
image761ms,64MHz,timer100ms/old300, guardintact5328used/816free.
First snapshot ALREADYquiet>10s: lastRuntime14692ms, remaining0, requested_onfalse,
RXaudiofalse/TXfalse/appholdfalse,ABR2(10s),DAC4095 AND backlight_gate_offTRUE
(actualGPIODODR2high). No additionalquietwait/repeat needed. This provesgate
outputoff, but owner mustconfirmphysicaldarkness/bootappearance.
Normalavailabletrue/PTTreleased,462.650WIDE/Low/MIC31/TAIL ON/TXINHoff/FLOCK9/Jake,
battery2061/3bars,GPS4545bytes/errors0/nofixyet. ENDresetdone COM5free.
All9 apps markedretainedinstalled, identical0.12/0.11verifiedslots; no assets or
settingswrites. Kernelmanifest startup/gatevalidation updated, appearancepending.

NEXT owner powercycle: whiteflashgone? quiet10sidledark? keypadwakecorrect?
Then stillpendingoriginal0.12RXinMENU/Settings andphysicalPTTfromSettings/GPS/
TEXT->main+voice. Haveownerunplugcablefortalktest462.650WIDE/Low, reconnectWITHOUT
restart. FIRST capturegeneral --kernelradio-0.12.1 --timing --boot --screen
and saveowner_exercised_report.json before anyotherCPS/reset. No reflash or
re-upload needed unlessownerreportsissue. Don'tclaimownerconfirmationbeforeit.

# Historical: 0.12.1 flashed; normal restart/actual-gate verification pending

Owner requestedflash. Exactbeea2f1733852007d71a39179c2f2cb946c2c2d5768c4549e31f2333b638490f
installed onCOM5, V2 ALL84blocks/finalchecksum acknowledged, updater success.
ReceiptUTC2026-12-07T03:53:23.494389Z; no independent executable readback.
COM5free. No externalapps/artwork/settingswrites. Reaper/orange assets retained.
NEXT owner normalrestart/main/cableconnected. general_tx_check --kernelradio-0.12.1
--timing --boot --screen; markall9apps retainedinstalled afterhealthy startup.
Quiet16s afterENDreset then --screen; requireactual backlight_gate_offtrue along
withremaining0/requestedoff/DAC4095. Ownerphysicaldarkness/no whiteboot/wake tests
needed; never callDAC4095alone proofphysicaloff. Prior0.12menuRX/PTTownerchecks
stillpending. Do not reflash/rewriteassets aftersuccessfulstartup.

# Historical: 0.12.1 physical backlight gate correction ready, NOT installed

Owner reports0.12 stillwhiteflashbeforeReaper AND idlebecomesbrightwhite rather
than dark. Earlierrequested_off/DAC4095 status didNOTprovephysicaloff; correct
previousclaim. Foundmissing PD2 active-low hardwareenable, leftLOW continuously
sinceboardport. NOT simply DAC polarity inversion. Actual stock0x08006524ON
writesBRR40011414 bit2low thenDAC2=2400; OFF0x080026f8 writesBSRR40011410
bit2high thenDAC2=4095. IndependentactualARMstockemulation recorded
research/pro_backlight_gate_verification.json. DAC1 isaudio, don'tswitchchannels.

FINAL artifacts/radio-0.12.1/UV-5RH_PRO_0.12.1_BACKLIGHT_GATE.dat
SHA256beea2f1733852007d71a39179c2f2cb946c2c2d5768c4549e31f2333b638490f
84,068raw/84blocks/86,096container. NOT installed; no hardwarewrites thisturn.
Changes: level0 closesPD2gateHIGH beforeDAC4095, level>0 setsDACbrightness
beforegateLOW. InitpresetsPD2high beforeoutputmode. Earliest __pre_init closes
gatebeforestackpainting andRAMinit so panelresetcan'tlightwhiteframe. Runtime
idle disableslight BEFOREsendingDISPOFF; wakeDISPONwhilegatedoff thenbrightness
andgateon. NewBKL1flagsbit16reads actualGPIODODR2; general --screen reports
backlight_gate_off for0.12.1. ExistingDACfade/3sstartup/menuRX/PTT/timeoutretained.
All9 apps exact0.12/0.11; noexternalapp/logo/settingswrites needed. Mainframe2008
unchanged.88Rust/60Python/Clippy pass; actualkernelARM__pre_init emulation confirms
RCCGPIODclock->PD2highlatch->outputmode beforepaint. Source/packageverified.
Actualphysicalboot/idle MUSTbeownerchecked; don'tclaimfixedbeforetest.

NEXT enterupdate then py tools/install_test_build.py 0.12.1 --expected-sha256
beea2f1733852007d71a39179c2f2cb946c2c2d5768c4549e31f2333b638490f --port COM5.
Ask normalrestart/main. Run general_tx_check --kernelradio-0.12.1 --timing
--boot --screen. Markmatchingappsretainedinstalled. Quiet16s afterENDreset then
--screen: needremaining0/requested_onfalse/DAC4095 AND backlight_gate_offtrue.
Owner verifyphysicaldarkness andno powercyclewhiteflash/wake. Prior0.12menuRX/PTT
checks not yetreported; preserveoriginaltaskpending. Do not re-uploadReaper/apps.

# Historical: 0.12 installed/startup and requested idle-off verified; physical off disproven

Owner confirmed main. general_tx_check --kernelradio-0.12 --timing --boot --screen
SUCCESS. Savedstartup_timing_screen_report.json: bootimage763ms/main3191ms,
64MHz,delay100ms/old300, guardintact5272used/872free, ABR2/10s,
firstscreenreport276msremaining/ontrue/DAC2400 (normalbeforeexpiry).
Waitedquiet16splusorchestrationafterENDreset. Subsequent --screen SUCCESS,
savedidle_timeout_report.json: remaining0, requested_onfalse, RXaudiofalse,
TXfalse/appholdfalse,ABR2,DAC4095 (actualbacklightoffword). No RX keyed bytools.
GPSresponsive, last2aggregateerrors/no fix, battery2064/3bars,
462.650WIDE/Low/MIC31/TAIL ON/TXINHoff/FLOCK9/Jake. Settingsreadbacksaved
settings_after_startup.bin/report. No settingswrites. FinalENDresetdone COM5free.
0.12-apps markedretainedinstalled basedon all9packages identical0.11 fullslot
readbacks; noextraappwrites/readbacksclaimed. Art/Reaperunchanged.

NEXT owner fullpowercycle checkwhiteflash/snowgone/fade, wait10sidleoff+wakekey,
receiveother462.650radio whileMENU/Settings open; unplugPROcablebriefPTTfrom
Settings/GPS/TEXT ->main+voiceTX, reconnectWITHOUTrestart. FIRSTcapturegeneral
--kernelradio-0.12 --timing --boot --screen and saveowner_exercised_report.json
beforeotherCPS/reset. No reflash/assets/settingsupdates needed. Don'tclaimmenu
RX/PTT/visualboot physicallyvalidated untilownerreport; softwaretests passed.

# Historical: 0.12 flashed; normal restart and startup/timeout verification pending

Owner requested flash. Exact638412260d0b004d36c90631a0acdb503f2c1f9ed7670e711309823a6eba556f
installed onCOM5; V2 ALL84blocks/finalchecksum acknowledged, updater success.
ReceiptUTC2026-12-07T03:43:34.678144Z. No independent executable readback.
COM5free. No external apps/artwork/settings writes; retain0.11all9/Reaper.
NEXT owner normalrestart/main/cableconnected, then general_tx_check.py --kernel
radio-0.12 --timing --boot --screen --port COM5. ReadstatussettingsABR via screen
timeout_setting (previous2/10s); if0 ownerexplicitwantstimeout so boundedbyte16=2
patch allowed ifneeded, preserveotherbytes. Afterhealthy mark0.12-apps retained
installed referencingidentical0.11slotreceipts. Then quietmain16s fromENDreset
(boot3s+10stimeout), run --screen andverify remaining0/onfalse/DAC4095 whenquiet.
Owner bootflash/snow appearance, RXSettings/native menus, PTTmenu->mainvoice,
idleoff/wake andTEXTcheck pending. Don'tclaim fixes hardwarevalidated yet.

# Historical: 0.12 menu RX/PTT/timeout/blank startup ready, NOT installed

Owner says Reaper fine, but WHITEFLASH then quickSNOW atboot; wants RX in any
ordinary menu except interfering RFapps, physical PTT frommenu toMAIN+TX,
and inactivity displayoff restored. Newkernel0.12 prepared; no hardwarewrites.
Optional0.11baselineCOM5probe timedout (likelycableunplugged), portclosed. Asked
owner reconnectnormal toinspectcurrentBLsetting, no reply yet; independentwork
completed. Lastverifiedsettings_after_artwork.bin has ABR2=10s,SQL3,BOOT2.
No new settings changes needed/assumed. Prior goodreport retainedfully_installed.

FINAL artifacts/radio-0.12/UV-5RH_PRO_0.12_MENU_RX_PTT_SLEEP.dat
SHA256638412260d0b004d36c90631a0acdb503f2c1f9ed7670e711309823a6eba556f
83,948raw/84blocks/86,096container. Source/package verified.86Rust/60Python,
Clippy and11actualARMSystemdraws pass. Actual physicalPTTdispatcher tested with
mockownership: appLeave/scanexit restoremain BEFOREkeying, heldDTMFmain preserved,
keylockpressblocked/releaseallowed. ActualLCDinit tested: DISPOFF, noDISPON until
full160x128GRM populated. Mainframe2008 vs2000 (+8), stackbudget6144unchanged.
All9 apps byteidentical0.11; ABI/arenaunchanged. KeepexistingReaperlogo/apps.

Changes: panelresetheldlowinitially; LCDinit noDISPON; fullReaperloadswhilepanel
blank thenvisible+existing3sfade. Display cache onlysends28/29whenon/offchanges.
ABRdeadline in elapsedmilliseconds withwrap handling, resetsafterboot/onactivity;
main timeout nowactuallyblanksLCD aswellasDACoff. ABR0 continuousillumination
stilluseroption; ifliveABR0 butownerwantstimeout, boundedpatchbyte16to2authorized.
TEXT permanentbacklightrequest becomes timedactivity; chimeapi_set_speaker(true)
wakesdisplay. Measurementappholds unchanged. Overlay0Settings/1ChanMgr keepRF
running onenter/segmentchain; mainpollsSQLforthose andallnative menus. OtherRFapps
retainAPP_HOLDS_RX control. PhysicalPTT closesanyoverlay/scan/native menu,
restoresmain, clearspartialmenuinput, thennormalTX. App-generatedTEXT PTT unchanged.
New readonlyQ4B6 BKL1 captures runtime remainingms, on/RX/TX/holdflags, ABR,
lastupdatetime,DAC word. general_tx_check.py supports --screen. Bootdiag5retained.

NEXT physicalupdatereadiness then py tools/install_test_build.py 0.12
--expected-sha256 638412260d0b004d36c90631a0acdb503f2c1f9ed7670e711309823a6eba556f --port COM5.
Ask normalrestart/main. Run general_tx_check.py --kernel radio-0.12 --timing
--boot --screen. No apps/logo/settings rewrite. Mark0.12-apps retainedinstalled
afterstartup referencing0.11fullslotverification. Then quietmain16s afterENDreset
(boot~3s+10stimeout), read --screen toverifyremaining0/requestedoff/DAC4095 ifnoRX
oractivity; don'tqueryCOM5whileanotherprocessowns. Owner appearance/powercycle,
10sidleoff/wake, RXinSettings/MENU, physicalPTTfromSettings/GPS/TEXTvoicechecks.
CaptureTX diagnostics beforefurtherCPS/reset whenownerreconnects.

# Historical: 0.11 fully installed and verified; owner visual check pending

Owner confirmed main. Startup status/timing passed. update_pro011_assets.py exact
efe329d73b3400e656ec7203a39e19c41e62530252948aa4a943512b5c3fb29e completed
SUCCESS:6orange appslots[3..8] fullreadbackverified,0/1/2 retained/fullverified;
channels/settings/factory unchanged during appupdate. Reaper40960bytes fullreadback
SHA48a6ac230196738f6eaeb82536720207856ad27c10259a4b89c8775bc734ef10 matched,
factory/neighbor guards unchanged. Oldlogo savedlogo_before_reaper.bin.
Final settings changedONLYbyte30 from0 to2; GPSkey9/TZ1e0(-8h)/Jake/MIC/default31/
TXINHoff/FLOCK9/other settings preserved. All apps/kernel manifest installedtrue.

Final general --kernelradio-0.11 --timing --boot SUCCESS, saved
fully_installed_boot_timing_report.json. MEASURED image ready781ms, fade2019ms
to2800ms, target3000ms, actualmain screen3198ms (3.20s total). 64MHz,
timer100ms/old301, stackguardintact5264used/880free, GPSfixtrue/3869bytes/3errors,
PC0raw2066/4bars,462.650WIDE/Low/MIC31/TAIL ON, PTTreleased/noTX.
ENDresetcompleted COM5free. Reaper/boot/orange installation COMPLETE; don't
reflash/rewrite/rebuild. Hardware appearance not yet owner-confirmed.

NEXT owner full powercycle to see fade and open MENU/SETTINGS/TEXT to assess
orange accents/readable Reaper backdrop. If owner confirmsdone, record result.
If appearance/fade issue, diagnose specifics; do not infer image upload failure
(fullreadbackmatched). RF/voice behavior unchanged fromvalidated0.10.1.

# Historical: 0.11 kernel flashed; normal restart and Reaper/assets install pending

Owner requested flash. Exact a054eabf9356e07d05b3721ac2ef4923296ccf4184abbce14d2b8726072705c6
installed onCOM5, V2 ALL84blocks/finalchecksum acknowledged, updater success.
ReceiptUTC2026-12-07T03:10:15.264442Z. No independent executable readback.
COM5free. Reaper image and6orange app packages NOT installed yet; bootmode still0.
NEXT owner normalrestart/main/cableconnected. Run general_tx_check.py --kernel
radio-0.11 --timing --portCOM5. Then update_pro011_assets.py --apply
--expected-plan-sha256 efe329d73b3400e656ec7203a39e19c41e62530252948aa4a943512b5c3fb29e --port COM5.
This writes6apps/logo, enablesBOOTSCR2, preservesallother settings. Aftercomplete
run general_tx_check.py --kernel radio-0.11 --timing --boot to MEASURE fade/main
startup, inspectassets/slot/settings receipts. Owner thenpowercycleandreview.
Do not claim fully installed before assets complete. Do not reflash kernel.

# Historical: 0.11 Reaper/orange/fade ready, NOT installed; update-mode readiness needed

Owner explicitly confirms ALL0.10.1 fixes work well (voice/TEXT/audio, lowerGPS,
front9, battery). New request Reaper.png boot+menus, replace red with matching
orange, remove startup static, slow fade/about3s total. No newRF changes.
Normal readonly0.10.1 report saved owner_all_working_report.json: healthy,
timing100ms,guardintact880free,txcounter0 (not captured TX proof; owner validated).
Current settings read saved radio-0.11/settings_pre_artwork.bin: BOOTSCR0,
BOOTSND0, lower9, TZ1e0(-8h), Jake/TXINHoff/FLOCK9. ENDresetdone COM5free.

FINAL kernel artifacts/radio-0.11/UV-5RH_PRO_0.11_REAPER.dat
SHA256 a054eabf9356e07d05b3721ac2ef4923296ccf4184abbce14d2b8726072705c6
83,308raw/84blocks/86,096container; main frame2000 unchanged; ABI A9B26CCA.
Source/package verified,81Rust/60Python/253 actual UI/TEXT simulator checks,
Clippy and11actualARMSystemdraws pass. Orange constants only in appdisplaycode;
RF tables untouched. Newnative theme rgb565FC00 (#ff8000), dimbrown menu bands.
Reaper source original unchanged SHA2deafb3e86436c105026a0a85bf0fe52be031084d82be921c34d1526b122e08d.
Image fitcontain128x128 centered160x128black, complete scythe retained. Raw40KiB
SHA48a6ac230196738f6eaeb82536720207856ad27c10259a4b89c8775bc734ef10.
Boot clears panel whilelightoff, loads oneframe then DAC ramp4095->2400 smoothstep;
deadline3000ms fromuptimeinit; final200mshold. Tune ifenabled concurrent/bounded.
Oldsnow/flickercode removed. ReadonlyQ4B5 BTF1 reports target/image/main timestamps.
Need measure hardware with general_tx_check.py --kernel radio-0.11 --timing --boot.

PREPARED assets plan radio-0.11/reaper_update_plan.json SHA
efe329d73b3400e656ec7203a39e19c41e62530252948aa4a943512b5c3fb29e.
Includes appplanba2d73410016d6af9ffcd8b84cd252ef7573bccf076feb65eff6720a3c39208d,
changedslots[3,4,5,6,7,8], others0/1/2exact0.10.1; Reaperlogo logicalC0000
physical1E8000..1F2000 full40KiBreadback, factory/adjacent guards/settings checks.
Wrapper update_pro011_assets.py temporarily inhibitsTX, restoresall settings
except explicitlyenables BOOTSCR byte30=2 (was0, mustenablefornewboot request).
No other changes toJake/UTC/mic/FLOCK/TXINH. Backups retainedbefore writes.
Visual previews inspected: reaper_preview.png and screens/menu_3_apps.png.

NEXT physicalreadiness then py tools/install_test_build.py 0.11 --expected-sha256
a054eabf9356e07d05b3721ac2ef4923296ccf4184abbce14d2b8726072705c6 --port COM5.
Ask normalrestart/main. Run startup general --kernelradio-0.11 --timing (BOOTSCR
still0 so nofade expectedyet). Then py tools/update_pro011_assets.py --apply
--expected-plan-sha256 efe329d73b3400e656ec7203a39e19c41e62530252948aa4a943512b5c3fb29e --port COM5.
Update maytake minutes; don'tshareCOM5. Aftercomplete final general --timing --boot,
verify imageappsreceipts/settingsbyte30onlydelta. Owner reviewfullpowercyclefade
andmenuorange/readability. Do notclaim artworkinstalled until assets complete.

# Historical: 0.10.1 startup verified; owner button/voltage/TX checks pending

Owner confirmed main. Read-only startup status/timing SUCCESS, saved
radio-0.10.1/startup_timing_report.json: 64MHz, 100ms timer, guard intact,
5264used/880free, raw2068/4bars => stock7.70V. GPSreceiving/errors0/nofix
atinitialcheck. 462.650WIDE/Low/MIC31/TAIL ON, TXINHoff/FLOCK9/Jake,
noTXyet/PTTreleased. Follow-up canonical settings readonly verifies byte25=9,
Jake, TXINHoff/FLOCK9, saved timezone record. No settings writes. ENDresetdone.
Apps manifest marked retained installed: all9packages identical0.10 whose full
slots were verified before; NO new app writes/readbacks claimed. Kernel startup
verified, hardware_validatedfalse pending owner actual physical behavior.

NEXT owner tap lower side->GPS, EXIT main, front9 muststill9 thenEXITclear,
report voltage (should7.70V atpresentraw). For TX: both462.650WIDE/PROLow,
unplug cable, brief voice/PTT release, note start/end audio; test TEXT too;
reconnect WITHOUTrestart. FIRST capture general_tx_check.py --kernelradio-0.10.1
--timing and save owner_exercised_report.json before any other CPS/reset.
Do NOT reflash/rewrite apps/settings. Ready for owner checks, not claimed fixed.

# Historical: 0.10.1 flashed; normal restart/startup verification pending

Owner ready; installed exact da1f4a6d5974cb9bfcbb0ef675d53a0c16b3ed5f15b93029d42c0564d02a81e5
onCOM5, ALL84 blocks/finalchecksum acknowledged, updater success. ReceiptUTC
2026-12-07T02:52:55.902586Z; no independent executable readback. COM5free.
NEXT owner normalrestart/main/cableconnected, then general_tx_check.py
--kernel radio-0.10.1 --timing --port COM5. No apps/settings writes needed.
If startup healthy mark0.10.1-apps retained installed based on byte-identical
0.10 packages already physically verified; preserve savedUTC/Jake/GPSkey9.
Then owner lowerbutton->GPS/front9->9/stockvoltage; unplugged brief voiceTX
462.650WIDE/Low and TEXT checks. Capturediagnostics before otherCPS or reset.
Do not claim TX recovered or button hardware validated until actual tests.

# Historical: 0.10.1 ready, NOT installed; update-mode readiness pending

FINAL artifacts/radio-0.10.1/UV-5RH_PRO_0.10.1_TX_KEY_BATTERY.dat
SHA256 da1f4a6d5974cb9bfcbb0ef675d53a0c16b3ed5f15b93029d42c0564d02a81e5
83,548raw/84blocks/86,096container. Source/package hashes verified.
80 Rust /57 Python tests pass; hardware-core Clippy passes. New regression
test executes clear_generators through same voice_write_allowed used by actual
driver, covering bug not previously tested. All4096 voltage inputs independently
match actual stock ARM0x08008380 execution (research/pro_voltage_emulation.json).
MAIN frame unchanged2000 bytes (subsp0x7c8 plus8push), same6144stackbudget.
All9 app packages byte-identical to installed0.10, ABI/arena unchanged.
NO app rewrite or settings patch needed after this kernel flash. GPSfunc9,
saved timezone/Jake/MIC31/TXINHoff/FLOCK9 all preserved automatically.
Hardware TX failure retained radio-0.10/reproduced_tx_cleanup_failure.json.
COM5free following readonlyEND/reset; current radio still0.10 and blocked.

NEXT physical updater ready: py tools/install_test_build.py 0.10.1
--expected-sha256 da1f4a6d5974cb9bfcbb0ef675d53a0c16b3ed5f15b93029d42c0564d02a81e5 --port COM5.
Then ask normalrestart, general_tx_check.py --kernel radio-0.10.1 --timing.
Do NOT repeat0.10 app updater or change settings. Mark0.10.1-apps retained
installed only after successful kernel startup, referencing0.10 slot readbacks.
Owner check lower key->GPS, front9->9, voltage now stock formula(currentraw2068
=>7.70V), unplugged brief462.650WIDE/Low voice and TEXT. CaptureRFT/TX counters
before otherCPS/reset; audio fixes from0.10 still await successful TX listening.

# Historical: 0.10.1 corrections in progress, NOT installed

Owner confirms GPS works, but lower side enters digit9, voltage6.21 incorrect,
TX PROHIBITED on main and TEXT with TXINHoff/FLOCKunlocked. Reproduced physical
PTT while cable connected: presscount1/duration2247, zero successfulTX,
RFT1 faultstage2/lastreg0, normalTXavailabletrue, band/FLOCK/settings valid.
This identifies0.10 regression: clear_generators(Self::manual_write) rejected
REG70/71/72 because driver allowlist lacked those zero writes. Fix adds only
those cleanup writes and tests actual shared policy + cleanup integration;
no normal TX restrictions added/removed, REG50 remains untouched. Add faultstage14
with failed register diagnostics for cleanup so future failures identify path.
Baseline saved radio-0.10/general_tx_status_report.json; preserve before moreCPS.
END reset done COM5free. Prior serial timeout was cable unplugged, resolved.

Lower key is direct PC7/column1, appearing as row0 Digit9 if not distinguished
with all rows idle. Fix board read_side_key2 to use idlecolumn1 rather than
incorrect PA9 programming-line input. Keep front Digit9 and upperPC8/CALL.
Persisted lower short9 GPS already valid; do NOT reconfigure settings.

Found exact PRO stock voltage routine0x08008380 and caller0x08014fc4 formats
quotient/remainder /10 plus 'v'. Input rawRAM20000056; decivolts=
58+max(raw-1552,0)/26 integer, if>82 =>84; resolution0.1V. Replace PLUS2537
scale; no guessed battery reference. Currentraw2068 becomes7.70V, matchesstock.
Offline all4096raw verification utility prepared; voltage not meter measured.
Build0.10.1 and tests underway. GPS/UTC/ID/tail retained. Only kernel should
change; build apps and prove all9 match0.10, avoiding unnecessary slot rewrite.

# Historical: 0.10 fully installed; owner UI and unplugged TX audio checks pending

Owner confirmed main. Startup general status/timing passed. SETTINGS updater
completed successfully: slot0 independently read back, other8 fullslots already
current, channels/settings/factory unchanged during app update. Wrapper then
set only canonical settings byte25 from0 to9, verified full168-byte readback;
gps_key_settings_report.json records exact delta. Jake/TXINHoff preserved.
Final general status saved settings_installed_timing_report.json: 64MHz,
timer100ms vsold301, guard intact5264used/880free; GPSfix true/6234bytes/5errors
after updater session; PC0raw2070/4bars; 462.650WIDE/Low/MIC31/TAIL ON/FLOCK9,
PTTreleased, noTX yet. END reset done, COM5free. Kernel/apps manifests installedtrue.
Do NOT rebuild or repeat flash/update/config; installation complete.

NEXT owner verify battery voltage header, lower small button GPS, UP/DOWN UTC
offset15min and EXIT mainclock whenGPSfix; GPS default UTC0. Owner hearingtest:
PLUS462.650WIDE normalSQ, PROsame/Low, unplug cable, brief voice/PTT release,
wait5s,reconnect WITHOUTrestart. Ask start squeal/post-roger distortion status.
FIRST capture general_tx_check.py --kernel radio-0.10 --timing before otherCPS
(save owner_exercised_report.json) to preserve TX/stack evidence. Do not claim
audio or appearance hardware validated until owner reports. Voltage PLUSformula
requested but absolute PRO ADC voltage not meter-verified; no calibrations changed.

# Historical: 0.10 kernel flashed; normal restart and SETTINGS/GPS shortcut update pending

Owner requested flash. Installed exact 5db4f77bf568ae5947425718adaeeff3f7064999e79d4e8f97ce66ca99bf63a5
on COM5, V2 loader ALL84 blocks and final checksum acknowledged, updater success.
Receipt 2026-12-07T02:39:06.097184Z; no independent executable readback.
COM5 free. Need owner power off/on normally without buttons and main screen.
Then run general_tx_check.py --kernel radio-0.10 --timing. If healthy,
update_pro010_apps.py --apply --expected-plan-sha256
6c2bbd9307a9123aaea12f6ee437af2494b474218c601c6ef4baedb0edf32892 --port COM5.
SETTINGS currently still0.9.1; persistent lower-short is still0 until wrapper
changes only byte25 to9 and verifies slots/settings. Don't claim fully installed.
Then final status/timing and owner UI/voice/roger/tail checks. Keep Jake/settings.

# Historical: 0.10 ready, NOT installed; physical update-mode readiness pending

FINAL candidate: artifacts/radio-0.10/UV-5RH_PRO_0.10_GPS_TX_AUDIO.dat
SHA256 5db4f77bf568ae5947425718adaeeff3f7064999e79d4e8f97ce66ca99bf63a5
83,468 raw /84 blocks/86,096 container; ABI A9B26CCA unchanged, arena unchanged.
Working source and package hashes verified. 78 Rust/57 Python/241 simulator
checks pass; hardware-core Clippy passes; actual ARM System11 draws pass.
GPS actual renderer preview visually inspected: gps_minus_8.png, clear layout.
Main fixed stack2000 vs1992 previous (8-byte cache increase), same6144 budget.
No flash/writes performed; normal COM5 readonly settings saved settings_preflash.bin,
ANI OFF, roger5 CHIRP, TAIL ON, MIC setting0/default31, raw calibration2537,
lower short0, FLOCK9, Jake. END reset done. Voltage accuracy unverified.

NEXT after physical update readiness: py tools/install_test_build.py 0.10
--expected-sha256 5db4f77bf568ae5947425718adaeeff3f7064999e79d4e8f97ce66ca99bf63a5 --port COM5.
Then ask normal restart. Run general_tx_check.py --kernel radio-0.10 --timing.
If healthy: py tools/update_pro010_apps.py --apply --expected-plan-sha256
6c2bbd9307a9123aaea12f6ee437af2494b474218c601c6ef4baedb0edf32892 --port COM5.
This journals/readbackverifies SETTINGSslot0/all9 and changes only persistent
settings byte25 to9 (GPS). Inhibits TX temporarily, restores all other settings.
Then final read-only general status/timing and owner hardware/UI/TX checks.
No need reconfigure Jake or recommission storage. Do not rebuild installed artifacts.

Owner confirms 0.9.1 fixes beep/chime/roger pace and System menu corruption.
Remaining issue: on receiving UV-5RM PLUS only, faint high-pitch at TX start,
good roger then blown-out distortion. Prior quiet-tail/voice settings retained.
Read-only baseline captured before other CPS: radio-0.9.1/
menu_exercised_tx_noise_report.json, success, 13 TX, no stop/tail errors,
stack guard intact, 5256 used/888 free after menu exercise, timer100ms.
Normal COM5; END reset completed. No new hardware writes this turn.

0.10 source adds generator cleanup before PA, no RF-state cycling around keyed
roger, and MIC-disabled silent TX-tone state during release tail. REG50 untouched.
Needs actual unplugged voice/roger/tail listening check; not yet hardware validated.
Header yellow power/TX replaced by existing PLUS voltage calculation at owner's
explicit request (same battery); absolute PRO voltage not meter verified.
Top-left HH:MM only with live GPS position and UTC set. GPS UP/DOWN adjusts saved
15-minute offset (-12h..+14h), default UTC0; internal UTC/satellite time unchanged.
Storage TZ1 at bootline2[11..15], preserving band[0..10], MIC[10], ID and byte15.
GPS displays date explicitly labelled UTC DATE, avoiding incorrect local date.
Key function9 is GPS; lower side default short9. EXISTING persistent byte25 must
be set9 after installation with bounded168-byte read/write/readback, other bytes
unchanged. Native KEYS label GPS requires new SETTINGS slot0; other8 apps retained.
Build/tests underway; do not flash until final hashes/plan and physical readiness.

# Historical: 0.9.1 firmware + SETTINGS installed; owner menu/sound check pending

SETTINGS update SUCCESS: slot0 changed/readbackverified, all8other appslots
independently verified alreadycurrent, channels/settings/factorycal unchanged,
wrapperrestoredoriginalsettings. 0.9.1-appsmanifestinstalledtrue; no further
flash/appwrites needed. Jake/deviceconfig preserved; do notreconfigureID.

Final general_tx_check.py --kernelradio-0.9.1 --timing SUCCESS, saved
settings_installed_timing_report.json. Requested100ms: oldloop301ms,newtimer
100ms,hostroundtrip406.89ms. Stackboundaryguardintact,5248used/896free inCPS
path,currentSP20003020. No0.9.1 TXyet, PTTreleased/normalavailabletrue,
generalTXavailable/no artificialcutoff,462.650WIDE/Low/MIC31/TAIL ON/Jake/
TXINHoff/FLOCK9/64MHz. GPSfixtrue/errors0,battery2075RAW/4bars. ENDresetdone,
COM5free. NewkernelandSettingsfullyinstalled; nativeSystemphysicalappearance
andownerassessmentofsoundpace notyetvalidated. Timercorrection IS measured.

NEXT owner openSystemandscrollrows, checkinitialdisplayclean/optionalIDedit
thenholdEXITcancel; comparekeybeeps/TEXTreceive-deliverychimes/rogertonepace.
Leavepowered/reconnectCOM5WITHOUTrestartwhenfinished. FIRSTcapturegeneral_tx_check
--kernelradio-0.9.1 --timing so paintedstackhighwaterincludesSystemexercise;
save menu_exercised_timing_report.json. Ask/reportwhetherbothissuesresolved.
Ifgarblingstillpresent, do notassumestackdiagnosisconfirmed; inspectguard,
highwaterandactualrowrendering further. Ifsoundstilllong,timer100mscorrect
alreadyproven, investigateI/O/toneenvelopes without blindlyhalvingdurations.

# Historical: 0.9.1 timing confirmed on hardware; SETTINGS update running

Owner confirmed main screen. general_tx_check.py --kernelradio-0.9.1 --timing
SUCCESS, saved startup_timing_report.json. HardwareMEASURED old100-loop=300ms,
newtimer100ms=100ms; hostroundtrip405.46ms corroborates400ms tests+serial.
Stackguardintact,5248used/896free,currentSP20003020 (CPS/selfcheck path).
TXG1noartificialcutoff/generalavailabletrue,462.650WIDE/Low/MIC31/TAIL ON,
Jakepersisted,TXINHoff/FLOCK9,64MHz,NORhealthy/PTTreleased/noTX,bat2078RAW/4bars.
GPSreceiving2465bytes/errors0/nofixyet. ENDresetdone beforeappupdate.
update_pro091_apps exactplan nowRUNNING; COM5owned untilcompletion. Needwait
andverifySettingsslot0/full9slotreadbacks/originalsettingsrestore. Thenfinal
generalstatus+timing, askownerSystemopening/scroll/edit and beep/chime/rogerpace.
Systemphysicalfixnotyetvalidated. Don'tqueryCOM5duringappupdate.

# Historical: 0.9.1 flashed; normal restart and SETTINGS update pending

Owner requested flash. Exact555a84989859def1df15b8fd00fed412316b1b456c6184f119018cef43bacc24
kernel installed onCOM5: ALL84blocks/finalchecksum acknowledged, updatertrue,
receipt timestamp2026-12-07T02:12:03.501046Z. No independentexecutablereadback.
COM5free. SETTINGSslot0 isSTILL0.9; do notclaimSystemfixfullyinstalledyet.
NEXT owner normalrestart/main/PTTreleased/cableconnected. Then
general_tx_check.py --kernel radio-0.9.1 --timing (readonlyQ4B4selftest/stack);
ifhealthy update_pro091_apps.py --apply --expected-plan-sha256
04aef80683c02f5327a67a68bb75b8522fd07743b671b1a477742c552764a105 --port COM5.
OnlySettingsslot0changes; preserveJake/allsettings/other8apps. Thenfinalstatus
andownerSystem/beep/TEXT/rogerpace test, followedtimingcapturewithoutrestart.

# Historical: 0.9.1 timing/menu candidate ready; physical update readiness needed

OWNERISSUES oninstalled0.9: keybeeps/TEXT RX+deliverychimes/rogertones about2x
long/sluggish vsPLUS; Systemrowsblack/garbled"???t'". Ownerclarified corruption
isAS SOON AS SYSTEM OPENS, notjustscroll/edit. Do notaskreproquestionagain.
Existing0.9 +9matchingapps/Jake remain installed. No hardwarewrites/flash this
turn. OptionalnormalCOM5baselineprobe timedoutafter3handshakes; processclosed,
failure saved0.9/reported_timing_menu_baseline.json. Do notclaimnewbaseline
captured. Couldbeunplugged orstuckapp; nextphysicalupdate resetsanyoldstate.

Built0.9.1 NOTINSTALLED: artifacts/radio-0.9.1/UV-5RH_PRO_0.9.1_TIMING_MENU.dat
SHA256555a84989859def1df15b8fd00fed412316b1b456c6184f119018cef43bacc24.
82,420raw/84loaderblocks/86,096containerbytes. Package/workingRusthashes match.
74Rust/57Python tests,237TEXT/Systemsimchecks,11actualARMSystemdraws,ClippyPASS.
Read README/validation/compiled_stack_frames/system_arm_rows/simulator.log.

Fix1 HALms andmainhelper nowshareelapsedSysTick waits, noCPU-loop millisecond
addedafterGPS/RFwork. Serviceoncepertickwhilewaiting, do notresetSysTick.
Testsincludeexpensivebackgroundwork,tickwrap,zero. Toneconstants/us/RFbus
unchanged. Readonly Q4Baddr4 TMG1v1 diagnostic comparesold100-loop vsnew100ms,
reportsstackhighwater/free/currentSP andboundaryguard. NoRF; CPSalreadyoff.
general_tx_check.py now--kernel radio-0.9|radio-0.9.1(default.1),--timing option.
Recordsrawtiming+hostroundtrip beforevalidatingnew100..105ms/guardtrue/free>=256.
Old0.9doesNOTsupportselector4, don'trun--timinguntilnewkernelinstalled.

Fix2 compiledmainfixedstack3960->1992 bynoinlineCPSrun_session; Systementry
704->16 byseparateenter/key/draw. Restored2656bytes acrosspaths. Appconstructor
alsoexplicitnoinline. Thiscorrectsverytightstackpressure butactualmenuroot
cause/fixneedhardwareconfirmation. ActualARM0.9rowswerevalid; newARM11draws
alsoallvalid. SimulatorpreviouslystubbedlistAPI; NOWroutesSystemactualapp
throughactualkernel list/backdrop andchecksopening/scroll/edit vsfullredraw.
screens/system_open.png inspectedclean. Overlaycallscheckexistingpainted
stackfloorfirst4wordsbefore/afterordinaryapps; kernel__sheap20002800 correct.

ABI A9B26CCA UNCHANGED. OnlySettingsslot0changes, other8(includingTEXT)identical.
NewSettings22504bytes, Systemimage+BSS8096/8192, fixedarena20000800 unchanged.
Preparedappplan04aef80683c02f5327a67a68bb75b8522fd07743b671b1a477742c552764a105.
tools/update_pro091_apps.py:OLD0.9-apps,OUT0.9.1-apps,KERNEL0.9.1; requires
changedslots[0], temporaryTXINH/journal/full9slotreadbacks/restoresoriginalsettings.
Jake/GPS/TEXTquick/signatures/generalTXanduserTXcontrols preserved. Don't
reconfigureID/recommissionstorage/rewriteTEXT. Currenthardwarelatestsettings
notreadthisturnbecauseCOM5timeout; preservecurrentactualvalueswhenupgrading.

NEXT request reconnectprogrammingcable COM5 +darkupdatemode readiness. Flash
exactSHAabove, normalrestart/main, then--kernelradio-0.9.1 --timing status
(savesnewruntimecomparisonandstackguard). Applyupdate_pro091_apps exactplan,
finalstatus+Jakecheck, askownerSystemopen/scroll/edit andbeep/TEXT/rogerpace.
Reconnectwithoutrestart; FIRSTgeneral_tx_check --timing capturespaintedstack
highwateraftermenu. Physicaltiming/menuvalidationstillpending; don'tclaimdone.

# Historical: 0.9 + all9 apps installed, Jake saved; TEXT/GPS air test pending

Matchingappupdate RETRY SUCCESS: all9 fullslots readbackverified, channels/
settings/factorycal unchanged. WrapperrestoredoriginalsettingsTXINHoffafter
temporaryinhibit. NewABI A9B26CCA installed;0.9-appsmanifestinstalledtrue and
application_report.jsonsuccess. No needanotherflashorappupdate. Firstattempt
handshaketimeout wasbeforeappwrites andfixedhostreconnect, no useractionneeded.

configure_device_id.py --name Jake SUCCESS: onlysettings40..47 changed to
tag/len/Jake, allotherbytesunchanged/fullreadbackexact. Settingsbackups/report
savedin0.9. Finalgeneral_tx_check.py SUCCESS andsavedas
artifacts/radio-0.9/installed_apps_jake_status_report.json: TXG1v4/no testcutoff,
generalTXavailabletrue/normalPTTavailabletrue,462.650WIDE/Low/MIC31/TAIL ON,
deviceIDJake,TXINHoff/FLOCK9 UNLOCK,64MHz,PTTreleased/count0,no TXyeton0.9.
GPSfixtrue/errors0/2071bytes,battery2090RAW/4bars. ENDresetdone,COM5free,
normalstartupexpected. installation_summary.json recordscompletedinstall.
Kernelmanifesthardware_validated stillfalse: physical0.9TX/TEXT/GPSsendpending.

NEXT ownerunplugPROcable,bothradios462.650WIDE/PLUSinTEXTapp. OpenPROTEXT.
V/Mquick opensfirstSendlocation; DOWNonceCOPYTHAT thenMENU. PLUSshouldread
COPY THAT -Jake; waitPRODELIVERED. ThenV/MquickagainfirstSendlocation/MENU,
PLUSshouldreadGPSdecimalcoords -Jake, waitDELIVERED. Reconnectwithoutrestart
andreportbothreception/delivery. FIRST general_tx_check.py capture beforeother
CPS resets; preserveseparatetext_gps_air_report.json andownerfeedback. If
TXblocked orappfaultinvestigateactualnewgenRFdebug/settings, do notassumefix.
Laternormalvoicepast3s/releaseshouldconfirmnewgeneralpath. Sameappwireprotocol
unchanged, oldPLUSprojectuntouched. DeviceIDSystemeditoralsoavailable/testedin
simulator; usermaycheckJakevisually. No furtherIDpermissionneeded.

# Historical: 0.9 startup verified; matching app update in progress

Ownerready/main. general_tx_check.py startupPASS:TXG1v4/no devcutoff,
generalavailabletrue,normalavailabletrue,462.650WIDE/Low/MIC31/TAIL ON,
TXINHoff/FLOCK9,64MHz,NORhealthy,GPSreceiving/errors0/nofix yet,bat2094/4bars.
InitialdeviceIDempty as expected. First appupdate attempt timedout onhandshake
aftertemporaryTXINHsetting restart, BEFORE appslotread/write; originalsettings
restored byfinally. Fixedhost reconnect to useconnect_diagnostic with3stimeout
then15s data timeout, and0.5s restartsettle. Kernel/app hashesunchanged.
Retry currentlyrunning (COM5owned bytool); outputbackedupslots0,1,2 so far.
No other COM5access untilcompleted. Needfinishall9/fullreadbacks/settingsrestore,
then configure_device_id.py --name Jake andfinal generalstatus. See logs/tool
session foractual completion; do notclaimfeaturesinstalleduntilappsuccess.

# Historical: 0.9 kernel flashed; normal restart then matching apps/ID pending

Owner requestedflash. Exacte7f345a02fac175dee3add5414db10bed81bc85a18671bcb83c77f9f5a8ced6d
0.9kernel installed onCOM5: ALL84loaderblocks/finalchecksum acknowledged,
updater success, receipt timestamp2026-12-07T01:39:26.398211Z. No independent
executable readback. COM5free; nootherprocess. Apps are STILL OLD0.7/0.8 ABI,
so do NOT tellownerTEXTfeaturesreadyyet. Jake IDnotconfiguredyet.
NEXT asknormalrestart/main/PTTreleased/cableconnected; avoidopeningapps until
matchingappupdate. Then general_tx_check.py status, update_pro09_apps.py --apply
--expected-plan-sha256 5c890424153b9b35464fffda08b5dc792946d114176531500023694f26685fbd,
then configure_device_id.py --name Jake, finalstatus. Alreadyauthorized byuser's
featuretask/flash; no extrascopeapprovalneeded. See fullcandidate details below.

# Historical: 0.9 TEXT/GPS/ID candidate ready, not installed

NEW OWNER REQUEST: unlock allTX development restrictions because TEXT says
TXblocked despiteTXINHoff/FLOCKunlock; removeT9guide; firstquick Sendlocation;
SystemDEVICEID appended to outgoingtexts e.gHi -Kyle. Owner clarified initial
ID MUST BE Jake: append " -Jake" to each text. Do not ask ID again.

Implemented and tested0.9, NOT installed. Radio stillruns0.8; no hardware writes
or flash this turn. Candidate artifacts/radio-0.9/UV-5RH_PRO_0.9_TEXT_GPS.dat
SHA256 e7f345a02fac175dee3add5414db10bed81bc85a18671bcb83c77f9f5a8ced6d.
82,084 rawbytes/84loaderblocks/86,096containerbytes;source/package hashes match.
72Rust/56Python tests,235TEXT/System simulatorchecks andhardwarecoreClippy PASS.
Screens rendered/visuallychecked atartifacts/radio-0.9/screens/text_preview.png.
Detailed README/validation.json/simulator.log in0.9dir. Initial Jake notsavedyet.

HARDWARE_TEST=false. General voice/VOX/app TX now usesPRO factorycalibration,
matching stockpower gain and provenvoice-start sequence. Removed operational
fixed462.650simplex and3s guards, appTX block andrawRF testlock. Nativecalibrated
bands/FM andnormal userTXINH/FLOCK/TOT/RXonly/busylock controls stillapply; user's
OFF/UNLOCK states preserved. VOXmeasurement unfinished, don'tclaimfullytestedVOX.
PhysicalPTT routednormal tx::set_ptt, apps don'trequirephysicalbutton. General
lease hasno3sdeadline andownerreleases it; validatedtail300ms preserved. Old
legacy3stest helpers remain forhistoricaltests but normalTX usesbegin_general.
Q54addr0 nowTXG1/version4/44bytes, limit0/generalavailable; hardwarestatusbit0
reflectsactualglobal/userinhibit. Usegeneral_tx_check.py, NOTlow_ptt_check.py.

TEXT:firstquickGPS thenall10oldrecords, numericshortcuts preserved, scrolling11.
No stale/manualGPS fallback; NO GPS FIX meansnoRF. T9guide removed/morehistory.
Kernelprepare_text ABI callback formats GPS coords andID; typed/quick/ping/GPS
appendone" -Jake", cachedretriesdon'tduplicate, logstoresactualsignedpayload.
50bytewire limit unchanged; overflowpreservesdraft/refusesRF, GPSfitswith12charID.
Signature/GPSpackets+legacyACKtestedinsimulator. SystemDeviceIDfirstitem,12chars,
multitap/#case/*advance/EXITdelete/holdEXITcancel/MENUsave, clearIDdisablessuffix.
TaggedID usesexistingbootlabel1 settings40..56,168byteCPSformatunchanged; MIC66
andallothercontrols preserved. Bootrendererrecognizestag, oldplainlabelsnotID.

ABI changed toA9B26CCA; ALL9 appheaders needupgrade. Built matching0.9-apps
manifest. Systemresident8104/8192bytes, TEXTpackage7777;arena20000800/8KiB and
static-to-stack6144unchanged. Preparedjournaled appplan5c890424153b9b35464fffda08b5dc792946d114176531500023694f26685fbd.
tools/update_pro09_apps.py wraps existingboundednine-slot updater withtemporary
TXINHon, originalsettingsbackup/restore; oldslotsareinstalled0.7 packages
(retainedthrough0.8). It validatesnewTXG1idle/MICinhibitguard. Slotbackups/journal
andfullreadbacks protectupdate; channels/settings/factorycal unchanged; no
quick/log writes. No reinitialization/recommissioning. configure_device_id.py
--name Jake changesonlytagged16bytes afterappsupdate, fullsettingsreadback.

NEXT request update-mode readiness onCOM5. User alreadyauthorized featurework;
physicalreadiness needed, no extra scopeapproval. Flash exact0.9SHA, ask normal
restart/main screen/PTTreleased/cableconnected. Then general_tx_check.py;
update_pro09_apps.py --apply --expected-plan-sha256 (above); then
configure_device_id.py --name Jake; finalgeneralstatus, preserveevidence.
WrappertemporarilyinhibitsTXandrestores originalsettings in finally; markapp
manifestinstalledtrueonlyafterverified. Afterhardwarestartup testnormalvoice
past3s/release, TEXTwithPLUSsamefreq/WIDE, signedmessage andliveGPS. Actual0.9
RF/FSK/GPSsendunvalidated; radio0.8 hasonlyvoicevalidated. No newradioTX issued.

# Historical: 0.8 Medium/High tests passed; radio restored to Low

Owner confirms High stopped automatically. FIRST capture aftertest high/count1/
--expect-timeout SUCCESS; saved artifacts/radio-0.8/high_cutoff_report.json.
OnePTT3599ms,oneRF3005ms,timeoutreason2,actualPAF8BF,no held-key retrigger,
no tail at timeout as intended,no reportedstart/setup/stop/cutoff faults.
GPSfixtrue/errors0,battery2100RAW/4bars. Medium and High voice/release both
previously passed withtwoTX/tails and303ms lasttails; owner goodcomms feedback.

Restored Low using set_pro_power.py --power low: onlyVFOA byte16 changed0->1,
full64byteVFO readback exact/settings unchanged. Postreset statusLow PASS,
saved restored_low_status_report.json. Restored VFO and settings backup match
prebuild_vfo.bin/prebuild_settings.bin EXACTLY (allbytes, notjustpower).
Current mainnormal,COM5free,462.650WIDE/Low/MIC31(default0)/TAIL ON/TXINHoff/
FLOCK9 UNLOCK,PTTreleased/count0,64MHz,GPSfixtrue/errors0,battery2101RAW/4bars.
ENDresetdone. No serial tasks running. Build0.8 remains installed.

0.8 scoped hardware checkpoint complete: Medium/High functionalvoice/tail,
High3005ms cutoff/no retrigger,normalstartup,GPS maintained. Manifest and
validation updated with explicit scope; RF watts/deviation/spectrum remain
unmeasured (onlysecondradioavailable). Retain medium_voice_report.json,
high_voice_report.json,high_cutoff_report.json,restored_low_status_report.json.
Full firmware still unfinished: exact462.650simplex FM test guard and3s
deadline remain; otherTXfrequencies/generalVOX/appTX/indicators/actualvoltage
unvalidated orblocked. Preserve this workingbaseline; no newflashneeded now.

# Historical: 0.8 Medium and High voice passed; High cutoff test pending

Owner High feedback: "same, good coms check". Captured aftertest FIRST:
SUCCESS, saved artifacts/radio-0.8/high_voice_report.json.2TX/PTT/tails,
selected/lastpowerHigh,actual PA F8BF,lastRF1863ms/PTT1610ms,tail303ms,
release1,MIC E97F/DEV34D0/PLLexact,setup/start/stop/cutofferrors0.
GPSfixtrue/errors3,battery2102RAW/4bars. ENDresetdone,COM5free,Highstillselected,
462.650WIDE/MIC31/TAIL ON/TXINHoff/FLOCK9 unchanged. Medium also passed earlier.

NEXT one physical PTT press held~4s, cableunplugged, same462.650WIDE and
receivingPLUSnormalSQL. Expect carrier off around3s whilePTTstillheld, no
retrigger. Release, wait5s/reconnectWITHOUTrestart. FIRST capture
low_ptt_check.py --kernel radio-0.8 --after-test --expected-power high
--expected-transmissions1 --expect-timeout. Save high_cutoff_report.json,
verify timeoutreason2/count1/~3000ms/noerrors and no tail at timeout. Then
set_pro_power.py --power low and verify status --expected-power low,
preserving otherVFO/settings. No newflashneeded, no RFwattageclaims.

# Historical: 0.8 Medium passed; High selected and verified for voice test

Owner Medium feedback: "sounds good no issues". Captured aftertest FIRST:
SUCCESS, saved artifacts/radio-0.8/medium_voice_report.json.2TX/PTT/tails,
selected/lastpower medium, PA ABA0 actualreadback, lastRF1725ms/PTT1473ms,
tail303ms,release1,MIC E97F/DEV34D0/PLLexact,no reportedsetup/start/stop faults.
GPSfixtrue/errors0,battery2101RAW/4bars. ENDresetdone.

Then set_pro_power.py --power high succeeded: onlyactiveVFOA byte16 changed
2->0; allother63 VFO bytes and fullsettings unchanged/readback exact. Status
--expected-power high SUCCESS, saved high_ready_report.json: Highselected,
noTXyet/PTTreleased/normalavailabletrue,462.650WIDE/MIC31/TAIL ON/TXINHoff,
FLOCK9/64MHz. GPSfixtrue/errors2,battery2103/4bars. ENDresetdone,COM5free.
Current active power is HIGH. No High RF test yet. No new flash needed.

NEXT user unplugPROcable, TWO briefvoicepresses under2s with2spause on
462.650WIDE receivingPLUSnormalSQL, wait5s/reconnectwithoutrestart.
FIRST low_ptt_check.py --kernel radio-0.8 --after-test --expected-power high;
save high_voice_report.json before nextcapture overwrites. Expect2TX/tails,
PA F8BF,goodaudio/release,no faults. Then separate HighheldPTT cutoff count1
--expect-timeout --expected-power high, restoreLow afterwards. No wattageclaim.

# Historical: 0.8 Medium selected and verified; first voice test pending

Owner confirmed main screen. Startup Low statusPASS, TXN1v3/64MHz,
462.650WIDE/MIC31/TAIL ON/PTTreleased/normalavailabletrue; saved
artifacts/radio-0.8/startup_low_report.json. Factory preview targets119/171/248,
PAwords77A0/ABA0/F8BF,gain3F exactly match reviewedvalues.
set_pro_power.py --power medium succeeded: activeVFOA byte16 changed1->2,
allother63 VFO bytes and fullsettings unchanged, fullreadback exact. Backups
andpower_setting_medium_report.json saved. Postresetstatus with
--expected-power medium PASS: selectedmedium,noTXyet,normalavailabletrue,
TAIL ON,MIC31,WIDE,TXINHoff,FLOCK9. GPS2548bytes/errors4/nofix yet; bat2104/4bars.
ENDresetdone,COM5free. No RF on0.8 yet. Current active power is MEDIUM.

NEXT user cablefree TWO brief voicepresses under2s at462.650WIDE, receiving
PLUS normalSQL; pause2s between, wait5s/reconnectWITHOUTrestart. FIRST capture
low_ptt_check.py --kernel radio-0.8 --after-test --expected-power medium.
Save medium_voice_report.json before future captures overwrite filename.
Ask audio/release quality. If successful selectHigh via set_pro_power and
verify status before nexttwo presses. AfterHighvoice, separate heldPTT cutoff
count1/--expect-timeout --expected-power high, thenrestoreLow as planned.

# Historical: 0.8 flashed successfully; normal restart pending

Owner requested flash. Exact0fb88d6565ba1219b5e3c1f31b4d7633fe5e6671416ef282d57bf4f99bcdbad1
package installed onCOM5; all80 loaderblocks/finalchecksum acknowledged,
updater success at2026-12-07T01:05:41.850606Z receipt timestamp. No independent
executable readback. No app/settings/power write performed; saved VFOs Low.
COM5 free. NEXT owner normalrestart/main screen, PTTreleased/cableconnected.
Then low_ptt_check.py --kernel radio-0.8 --expected-power low. Expect TXN1v3,
64MHz,462.650WIDE,MIC31,TAIL ON,Lowselected. Select Medium using
set_pro_power.py --power medium and verify status --expected-power medium.
Only after that ask two cablefree brief voicepresses; capture aftertest FIRST
with --expected-power medium, preserve result, then High tests as below.

# Historical: 0.8 Medium/High candidate ready; update-mode readiness needed

Owner requested Medium and High testing. Prepared0.8 selected-power build,
NOT installed. Radio still runs0.7.2 onCOM5, normalmode/main, TAIL ON/MIC31,
462.650WIDE/TXINHoff/FLOCK9. Prebuild read-only VFO/settings backup saved to
artifacts/radio-0.8/prebuild_vfo.bin andprebuild_settings.bin. Both saved VFO
powers raw1=Low. END reset done, COM5free. No configuration write this turn.

0.8 honors selected Power Low/Mid/High with matching stock target AND gain.
At462.650 PA77A0/ABA0/F8BF (targets119/171/248, High gainfactoryC4C3=3F).
Private manual PA write now accepts stock6-bitgain withenablebit; general
raw/overlayTX blocks unchanged. UI shows selectedpower andLOW/MID/HIGH TX.
Same exactfrequency/physicalPTT/bandlocks/TXINH, MIC31, tail and3s lease.
TXN1 version3/44bytes adds selected/laststockpower/master/mode/channel fields;
hostparser supports oldversions and requires --expected-power on0.8 aftertest.
New set_pro_power.py backs up and changes onlyactive testVFO powerbyte via
normalW57/8000, allother VFO/settings bytes readback unchanged. Refuses
non-testfreq,offsets,channelmode,badpower,activePTT/otherdiagversions.
Only use it on0.8 AFTER successful normalstartup; existing0.7.2 won't pass.

67Rust/54Python tests, hardwarecoreClippy and release/vector/RAM checksPASS.
All9 apps identicaltoinstalled0.7, sameABI62d94a03/arena20000800, noappwrite.
Package artifacts/radio-0.8/UV-5RH_PRO_0.8_POWER_TEST.dat SHA256
0fb88d6565ba1219b5e3c1f31b4d7633fe5e6671416ef282d57bf4f99bcdbad1.
80,232 rawbytes/80loaderblocks/82,000containerbytes. Working source/package
hashes match; no serial operation running. See0.8 README andvalidation.json.

NEXT request physical update-mode onCOM5; user has authorized this testing,
no extra permission needed. Flash exactSHA and ask normalrestart/main.
low_ptt_check.py --kernel radio-0.8 --expected-power low startup, then
set_pro_power.py --power medium and status --expected-power medium.
Request two cablefree voicepresses under2s, wait5s/reconnectwithoutrestart,
FIRST --after-test --kernel radio-0.8 --expected-power medium. Save distinct
medium report. If clean, samebuild selectHigh and repeat --expected-power high;
save highreport, then High heldPTT timeout withcount1 and--expect-timeout.
RestoreLow afterwards. User has secondradio only: functionalcarrier/audio
checks, no outputwatts/deviation/spectrum claims. Medium/High untested yet.

# Historical: 0.7.2 voice, tail and held-PTT cutoff validated

Owner completed held-PTT test and reports radio stopped TX itself. Captured
FIRST low_ptt_check.py --kernel radio-0.7.2 --after-test
--expected-transmissions1 --expect-timeout: SUCCESS. Saved dedicated
artifacts/radio-0.7.2/held_ptt_cutoff_report.json. One physical press3307ms,
one RF event3005ms,timeout reason2,no retrigger,no tail as intended at timeout,
no reported setup/start/stop/cutoff faults. MIC E97F/PA77A0/DEV34D0/PLLexact.
GPS fix true,345322bytes/errors0,battery2105RAW/4bars. ENDresetdone,COM5free,
normalmain,TAIL ON,MIC31/default0,TXINHoff,FLOCK9,462.650WIDE unchanged.

This completes0.7.2's scoped hardware checkpoint: good repeated voice,
receivingPLUS release burst resolved perowner,304ms release tail, three
deliberate presses confirmed,3.005s timeout and no held-key retrigger.
manifest hardware_validated=true WITH explicit limitedscope. No RF output
watts/deviation/spectrum measured; cannot infer those from registerreadbacks.
GPS remains functional. Current binary is working baseline; retain package,
voice_tail_receiver_success_report.json (original strictcount2 failure),
voice_tail_receiver_assessment.json (owner-confirmedcount3 pass), andcutoffreport.

Full firmware objective remains unfinished: TX restricted to462.650simplex
FM factoryLow and3s testdeadline; VOX/appTX/otherfreq/higherpower remainblocked,
indicator outputs and actualbatteryvoltage unvalidated. No newflashneeded
for this checkpoint. Preserve originalPLUS project and factorycalibration.

# Historical: 0.7.2 voice/tail successful; held-PTT cutoff test pending

Owner confirmed YES, three deliberate PTT presses. Offline checks against
owner-confirmed count3 passed on preserved rawcapture:3TX/PTT/tails,
tail304ms,release1,MIC31,LowPA77A0,no reportedfaults. Original strict script
success=false(expected2) retained unchanged; assessment records count3 pass.
No serial query or write this turn; prior END reset left fresh counters.
TAIL ON,462.650WIDE,TXINHoff,FLOCK9,MIC31,COM5free,main screen.
NEXT one deliberate PTT press held~4s, cable unplugged, receivingPLUSsamefreq
normalSQL. Expect carrier to stop around3s while PTTstillheld and stayoff
untilrelease. Reconnectwithoutrestart after5s and FIRST capture
low_ptt_check.py --kernel radio-0.7.2 --after-test --expected-transmissions1
--expect-timeout. Need actual hardware timing/timeoutreason2, count1/no
retrigger. Do not request another flash. Otherfrequency/power/fullTX unfinished.

# Historical: 0.7.2 receiver sounds perfect; confirm three recorded presses

Owner: "perfect now. reconnected" after TAIL ON cable-free voice test.
Captured after-test FIRST. Strict script success=false ONLY because expected2
TX but recorded3; do not overwrite raw evidence or claim strict pass. Saved
voice_tail_receiver_success_report.json and voice_tail_receiver_assessment.json.
Observed TXcount3, PTTcount3, tails3, lastRF1303ms/PTT1049ms/tail304ms,
release reason1, startfault0/stopwriteerrors0/tailsetup0/cutofferrors0,
MIC E97F/PA77A0/DEV34D0/PLLexact. TALv2 tone0/zero flag true (not verified
tone), control9045 exact. Owner confirms successful receiving audio/release.
GPS receiving26600bytes/errors0/nofix yet; battery2115RAW/4bars. ENDresetdone,
COM5free, TAIL ON, normal screen. All working settings preserved.

NEXT ask whether owner actually made3 presses (requested2) before more RF
testing. If yes, count discrepancy explained; validate preserved report for
that count without overwriting original strictfailure. If only2, investigate
extra qualified event before another TX test. Then final separate held-PTT
test (one press held~4s at462.650 WIDE/factoryLow) should confirm RF cuts at
3s and cannot retrigger untilrelease. Cable unplugged, receiver observing,
reconnectwithoutrestart, FIRST low_ptt_check.py --kernel radio-0.7.2
--after-test --expected-transmissions1 --expect-timeout. Tail compatibility
is user-validated on this pair; full firmware/otherfreq/power unfinished.

# Historical: 0.7.2 normal startup verified; TAIL ON voice test pending

Owner confirmed main screen. Startup status passed with TAL1/version2,
64MHz,462.650WIDE,MIC31/default0,TXINH OFF,FLOCK9 UNLOCK,PTT released,
normal_ptt_available true,TAIL OFF. Saved startup_tail_off_report.json.
set_pro_tail.py --kernel radio-0.7.2 --enabled on succeeded: only byte1
changed, all168 settings bytes readback exact; backup/report in artifact dir.
Post-reset status passed with TAIL ON, no TX/events/errors yet; GPS receiving
bytes/errors0/no fix yet, battery2117RAW/4bars. END reset done, COM5 free.
No actual RF/tail test on0.7.2 yet. Next user unplug PRO cable, two voice
presses each under2s at462.650 WIDE/Low, receiving PLUS normal squelch;
release and pause2s between, wait5s after, reconnect WITHOUT restart.
FIRST capture low_ptt_check.py --kernel radio-0.7.2 --after-test, preserving
latches before another CPS reset. Ask whether voice stays good and release
burst is gone/reduced/unchanged. If regression restore TAIL OFF. Separate
held-PTT original3s hardware cutoff test still pending.

# Historical: 0.7.2 flashed; normal restart pending

Owner requested flash. Exact d032b37d6b10b7c2d539c702f5a46b29e3877e8b2479fd1fb63571e4ea89d102
package installed onCOM5: loader acknowledged all80 blocks and finalchecksum.
Receipt artifacts/radio-0.7.2/flash_receipts/20261207T004147_142908Z.json;
updater success true. No independent executable readback claimed. COM5 free.
No app/settings writes performed; TAIL should remain OFF from voice recovery.
NEXT: owner restart normally, confirm main screen and leave COM5 connected.
Then low_ptt_check.py --kernel radio-0.7.2 status; validate version2/clock,
462.650WIDE/MIC31/PTTreleased/TAILoff. Afterwards enable onlyTAIL for two
cable-free brief voice tests as documented below. Tail fix not hardware-proven.

# Historical: 0.7.2 candidate ready; 0.7.1 voice restored with TAIL OFF

Owner confirmed good voice returned. Captured and retained
artifacts/radio-0.7.1/tail_off_voice_restored_report.json: one1287ms RF event,
PTT1373ms, release reason1, MIC E97F/PA77A0/DEV34D0/PLLexact, no faults/errors.
GPS fix true, cumulative GPS errors3, battery2141RAW/4bars. END reset completed;
COM5 free, radio normal, TAIL OFF, MIC31/default0, TXINH OFF, FLOCK9 UNLOCK,
462.650 WIDE. No firmware flash since0.7.1. Keep the working voice settings.

0.7.2 is built, NOT installed. It follows PLUS's REG51/07 release sequence,
removes extra REG50 mute mutation, accepts observed zero REG07 readback with
explicit diagnostic flag (not verified tone), keeps strict ACK/exact REG51
checks and original3s deadline. TAL1 now version2. Host parser/tests/tools
support both versions; set_pro_tail now takes --kernel (default radio-0.7.2).
65 Rust/51 Python tests and hardware-core Clippy pass. Nine apps byte-identical
to installed0.7, no app write needed. Source/package hashes verified. Package
artifacts/radio-0.7.2/UV-5RH_PRO_0.7.2_TAIL_COMPAT.dat SHA256
d032b37d6b10b7c2d539c702f5a46b29e3877e8b2479fd1fb63571e4ea89d102.
79,872 raw bytes,80 loader blocks,82,000 container bytes. See candidate README
and validation.json. Hardware tail compatibility is NOT proven.

NEXT: request physical update-mode readiness onCOM5, flash exact candidate,
normal restart and status via low_ptt_check.py --kernel radio-0.7.2. TAIL stays
OFF across flash. Then enable ONLY TAIL using set_pro_tail.py --enabled on
--kernel radio-0.7.2, preserving every other setting. Cable-free two brief
voice presses under2s with PLUS normal squelch/462.650 WIDE, reconnect without
restart and FIRST capture low_ptt_check.py --after-test --kernel radio-0.7.2.
Ask about voice and release noise. If regression turn TAIL OFF again. Separate
held-PTT cutoff test still required later. Full firmware goal unfinished.

# Historical: 0.7.1 tail readback fault; TAIL disabled for voice baseline retest

Ownercompleted/reconnected: nothingreceivedonPLUSthistime. after-testFAILED
(reportretained):3recordedTXstarts/PTTcount3,lastRF2037ms/PTT2123ms,
stopreason4,stopwriteerrors0,startfault0,MIC E97F/PA77A0/DEV34D0/PLLexact.
TAILgain69,enabledtrue,tailcount0,lasttail6ms,setup_errors1, actualtoneword0,
actualmute0,controlword9045 matched. Thusnewreadbackrequirementfailsat
release andaborts. Cannotclaimwrite-onlyregistersconfirmed orfailurealone
explainsnoreceivedvoice; voiceprecededtail. Userinformednewhandlingfailed.
Savedfailed_tail_readback_report.json beforefuturetests overwrite. ENDresetdone.

TemporarilydisabledTAILthroughnormalCPSW57settingsAPI usingnewset_pro_tail.py
--enabled off. Preflightidle/TXN1/TAL1,full168bytesettingsbefore/afterbackedup,
onlybyte1changed1->0,fullreadbackexact; allother settingsunchanged. Reports
tail_setting_off_report.json andsettings_before/after_tail_off.bin. NewPython
testprovesonlytailbytechanges andinvalidrecordsrefused (1testpassed).
No firmwarechangeorflashsince0.7.1. low_ptt_checkstatusafterresetPASS:
TAILfalse,normalavailabletrue,462.650WIDE,MIC31/default0,TXINHfalse/FLOCK9,
64MHz,PTTreleased/count0,GPSfixtrue/errors0,bat2140RAW/4bars. COM5free.

Hostlow_ptt_check.py added --expected-tail on|off(defaulton). Baselineafter:
--after-test --expected-tail off --expected-transmissions1 --kernelradio-0.7.1
capturesonevoicepress,requiresTAILdisabled/noevents/noerrors plusnormalTXchecks.
Do notuseolddefaultonvalidatorforthisbaseline. NoPCarmingneeded.

Nextinstructunplugradioend,onebriefvoicepressat462.650WIDE,receivingPLUSsame
freq/WIDE/normalSQL,releasewait5s,reconnectwithoutrestart,reportvoicebackornot.
CaptureabovecommandFIRST. Ifvoicebackthenfixunsupportedtailreadbackassumption
carefully: stockwrites07/50buthereactualread0,51read9045. Do notsimplyassume
successfulwritesproducecue; validateusingactualcompatibility. Ifvoicestill
missing, isolatevoice/RF/receiversettings before another tailfirmwarechange.
Normal0.7previouslyconfirmedverygoodvoicebutloudreceiverburst. Goalunfinished.

# Historical: 0.7.1 first tail test pending

Owner mainscreen. low_ptt_checkstatusSUCCESS: normalavailabletrue,462.650WIDE,
MIC31/default0,TXINHfalse,FLOCK9,64MHz,PTTreleased/count0,TAILenabledtrue,
no tailssentyet/nullgain/readbacks0(expectedbeforefirstTX),totalRF limit3000.
GPSbytes7401/errors0/nofixyet,bat2153RAW/4bars(ownerbatteryapparentlycharged;
do notassumevoltagecal). ENDresetnormal,COM5free. Existing0.7appscarried
forward,allcandidatepackagesbyteidentical; appmanifestinstalledtrue withaccurate
carried-forwardverification wording (noindependentfreshappreadclaim).

Instruct two cable-freebriefvoicepresses(<2sec each) at462.650WIDE, receiver
normalSQL; release2secbetween. Up to300ms postreleasecarrier isintentionaltail
but original3sRFdeadlineunchanged. Reconnectwithoutpowercycle andreportburst
gone/reduced/same. Capturelow_ptt_check --after-test --kernelradio-0.7.1 FIRST;
expect2TX/2tails/lasttail~300ms/readbacks0471/9045/mute8000/noerrors.
Do notCPSquerybeforetestdone. Needhardwaretailcompatibilityresult, notjust
registerproof. LaterheldPTT>3scheck separatelyverify immediatecutoff/no tail.

# Historical: 0.7.1 flash complete; restart pending

Ownerreadyinupdatemode. COM5loaderacknowledgedall80blocks/finalchecksum,
receiptUTC2026-12-06T23:55:50.887960+00:00,exact73f6e0a7...packagebelow.
No serialprocessrunning. Noappupdate needed; existing0.7ninepackagesretained.
Ask normalrestart/PTTreleased/COM5connected. Thenlow_ptt_check.py(default
radio-0.7.1) statusverifyTAILenabled,64MHz,normalavailable462.650WIDE/MIC31.
Do notuse--after-testuntilactualphysicaltests; noRFoccurredonnewbuildyet.
IfTAILdisabled, userSETTINGS>AUDIO>TAIL=ON. Then twobriefPTTvoicepresses
(under2sec) withnormalreceiversquelch, reconnectwithoutrestart,after-testFIRST.
NeeduserfeedbackonburstplusTAL1actual0471/9045/~300ms/noerrors.

# Historical: 0.7.1 candidate ready

Owner two0.7presses: "very good voice" buttooloudstaticatendofeachTX.
Owner explicitly identifies receivingUV5RMPLUS speaker, notPRO. AftertestPASS:
2TX/PTTcount2,lastRF1920ms/PTT2004ms,PA77A0/MIC E97F/DEV34D0/PLL46265000,
release1,0stoperrors,fault0,WIDEtrue,GPSfixtrue/errors0,bat1844RAW/2bars.
Savedtwo_voice_presses_report.json with userfeedback. ENDresetnormal,
actualradio0.7,CPSfree,TXINHoff/FLOCK9(UNLOCK),462.650WIDE/MICdefault31.

FoundprivateHALreleasecutoff bypassesPLUSnormal300ms55Hz send_tail ending.
ReceiverPLUSsourcechecks tail_detected andmutes speaker; receiverholdbehavior
couldstillmatter, so don'tpromise thisfix untiltest. OriginalPLUS untouched.
PublishedPRO calibration TXCTCSSgain isC4D8 (bufferEAD8+18h), actual45=69,
NOTC4C1=0. Offlineoriginalbackuphashverified. Tailword0471/REG51=9045.

Built0.7.1: onnormalrelease, ifTAILsettingon, mutevoice(REG50|8000), send
55.1Hztail formin(300ms,remainingoriginal3slease). Deadline neverrefreshed;
heldPTTtimeout/emergency/programming/error cutRFimmediately. Repressduringtail
ignored. ACK+readbackchecks07/51/50; failurestop4. CutPA/state/bandsfirst,
restoreoriginalmute/disableCTCSSafter. Normalmic31/power/otherguardsunchanged.
Radio.rf_off alsoforcesleaseimmediateabort. NewQ54addr2 TAL1/32B gives
enabled/gain/phase/tailcount/duration/readbackwords/errorcounts/limit3000.

Candidate artifacts/radio-0.7.1/UV-5RH_PRO_0.7.1_TAIL_TEST.dat
SHA73f6e0a717978253e3c74cf1bf963b2649dd7104911964fb7307a78bc9320d76.
79,872raw/80blocks/82,000packagebytes. Same64MHz,arena20000800/ABI62d94a03,
6144static-to-stack. All9appsexactlymatchinstalled0.7; noappwritesneeded.
62Rust/48Python tests+coreClippy-Dwarnings pass. Sixhosttests execute actual
HALlease againstsimulatedRF bus (tail/restore/deadline/NACK/disabled/wrap).
CandidateNOTinstalled, actualtailcompatibility stillunverified.

low_ptt_check.py nowdefaults --kernelradio-0.7.1 (specify0.7forcurrentradio),
parsesTAL1 andaftertestrequires2tails/readback0471,9045/300ms/noerrors.
--expect-timeout --expected-transmissions1 checks heldPTT3scutoff. Hostread
Q54addr2 allowed; oldmanualtestreadselector test updated torejectaddr3.
Package/source/app hashes verified. No further serial reads aftercaptured0.7.

Nextmanualupdate-mode readiness, flash0.7.1 exactSHA. Normalrestart, lowptt
status(newkernel) confirmTAILenabled,64MHz,normalavailable462.650WIDE/MIC31.
If TAILoff userSETTINGS>AUDIO>TAIL=ON. Noappupdate/recommission. Then two
cable-freebriefvoicepresses(<2sec each so full300msfits),receivernormalSQL,
reconnectwithoutrestart, --after-test FIRST. Ask specificallywhetherburstgone
or reduced. LaterheldPTT>3scheck mustprove cutofforiginal3s withouttail.
Fullotherfreq/highpowerTX/GPSsharing stillunfinished; noRFpower/spectrumgear.

Older checkpoints belowhistorical:

# Historical: normal-Low PTT repeat test pending

Ownerready aftersettings. low_ptt_checkstatusPASS beforeandafterENDreset:
normal_ptt_available=true,462.650MHz,WIDEtrue,MIC31/default0,TXINHfalse,
TXcount0,PTTreleased/releaseSeen,64MHz. ActualBandLock=9(UNLOCK), NOT6
GMRS/FRSaspreviouslyinstructed; don'tclaim6configured. Exactfirmwarefrequency
guardstillpermitsonly462.650. Preserveownerselectedsetting; nohostsettingswrites.
Before/afterresetreportsandpersistence_report.json archived. Freq/bandwidth/
MIC/locks survivedprogrammingreset. LatestGPSfixtrue,4aggregateerrorsafter
reset (previouscapture2),bat1850RAW/2bars. ENDresetnormal,COM5free.

Instruct ownerunplugradioend,keep462.650WIDE andreceivernormalSQL,twoseparate
~1sPTTvoicepresses,saytestone/testtwo,release2sbetween. NoPCarmingwindow,
3scutoffeachpress. Wait5s,reconnectwithoutpowercycle,reportbothvoice/PTT.
Then low_ptt_check.py --after-test FIRST expects2TX. Don'trunotherCPSbefore
capture. If countdiffers inspectactualPTT/fault/lastdurationbeforeassumingfail.
General/VOX/apps/otherfreqs/highpower remainblocked. NextvalidateuserMICGAIN
menucontrolandongoingport afterrepeatPTTconfirmed.

# Historical: TX lock setup pending

Owner normalrestartready. update_pro07_apps.py SUCCESS exactplan039a...:
onlySETTINGSslot0 installed(full32KiBreadback),eightothersalreadycurrent;
channels/settings/factorycalunchanged. Appmanifestinstalled=true recorded.
No extrarepeatedfullruntime needed: updateralreadyverifiedappslots and data.
low_ptt_check.py statusSUCCESS:64MHz/BRR556,3333/SysTick63999,GPSfixtrue,
0errors,bat1856RAW/2bars, selectedTX462.650MHz,WIDEtrue,MIC31/default0,
TXcount0/PTTreleased/releaseSeen,true; normal_ptt_available=false because
TXINHtrue andFLOCK0(CEHAM). Statusarchivedbefore_enabling_locks_report.json.
ENDresetnormal,CPSfree. NoPTTtransmissionon0.7yet.

NextownerSETTINGS>SYSTEM>F-LOCK=GMRS/FRS, SETTINGS>ALLCHANNELS>TXINH=OFF,
MICGAINalreadyDEFAULT31; keep462.650WIDE. MainshouldshowLOWTX. Leavecable
connected/PTTreleased,tellready. Runlow_ptt_check(status) toverifyavailabletrue
andlocks, thenENDreset; confirmVFO/freqpersist (newexplicitmode-save handles
VMtoggles). Afterownerreadiness, noPCarmingneeded: unplugradioend,twoseparate
~1sPTTvoicepresses withreleasebetween,wait5s,reconnectwithoutpowercycle,
low_ptt_check --after-test FIRST expects2transmissions. NOmanualarmtoolon0.7.
If headerRXONLY checklock/keylock/mastermode/activefreq beforeRF. No otherTX.

# Historical: 0.7 flashed; restart pending

Owner ready inupdate mode. COM5 loader acknowledged all80blocks/finalchecksum,
receipt UTC2026-12-06T21:47:58.757639+00:00, exact2dc17c13...packagebelow.
No serialprocess running. Ask normalrestart, leaveCOM5connected/PTTreleased.
SETTINGS app update NOT yet applied. Afterrestart:
py tools/update_pro07_apps.py --apply --expected-plan-sha256
039a26d5ffb87a5b446debb0da74d8c39093bd735d1e55daf3e06382b91d7873 --portCOM5
RequiresTXINHon(MIC2byte7=1), writesonlyslot0. Then clock/status via
low_ptt_check.py (notoldclock_check/default0.6.3), runtime--kernelradio-0.7,
factoryreadback andappmanifestverification. Do notrequestPTTbeforethis.
UserstillneedsFLOCKGMRS/FRS/TXINHOFF/defaultMIC31/462.650WIDE afterwards.

# Historical: 0.7 candidate ready

Owner saysMIC31 test "much better". AftertestSUCCESS: actualE97F/request31,
oneTX2169ms,PTT2253ms,count1,PA77A0/DEV34D0/PLL46265000,WIDEtrue,
release1,0stoperrors,fault0. Sameaudio regs19=1041/43=3028/47=6040/50=0/
7E=303E/29=AA00. GPSfixtrue,2framingerrors unchanged/0queue,bat1880RAW.
Archivedwide_mic31_* on0.6.3. User didnot separatelyconfirmstaticeliminated;
do notclaim that. ENDresetnormal,CPSfree,noarmactive. Savedpreferredgain31.

Built0.7 normalrepeat physical PTT, exacttested462.650simplexFM only,
factoryLow77A0/3scutoff, release/repress needed aftertimeout. NoPCarming;
Mcommand nowrefused. RespectsTXINH,frequencyBandLock,RXonly,keylock,mainmode,
busylock. General/VOX/overlay/rawTXstillblocked. Default MICtrim31; menu0..31
works via stored1..32/default0, factoryupperMICbits preserved. LOW TX/LowHUD
whenpermitted elseRXONLY. ExplicitVFO/MRtoggle persistschannelstate metadata
so ENDreset shouldrestoreVFO choice +savedfreq. Needhardwarecheck.

Candidate artifacts/radio-0.7/UV-5RH_PRO_0.7_LOW_PTT.dat
SHA2dc17c13e1ca8e5473983084dd35e575f5fdf644a9ab7f37f1ca04ce0537b378.
79,028raw/80blocks/82,000packagebytes. Same64MHz,fallback8,arena20000800,
ABI62d94a03,6144static-to-stack.55Rust/46Python tests andcoreClippy pass.
Notinstalled. OnlySETTINGSslot0changed; other8apps byteidentical toinstalled.
AppplanSHA039a26d5ffb87a5b446debb0da74d8c39093bd735d1e55daf3e06382b91d7873.
tools/update_pro07_apps.py reusesjournaled updater, enforceschangedslots[0],
normal0.7mustTXINHon forappwrites. No channelmigration/recommission.

Q54nowTXN1/version2/normalavailableflag/armingwindow0. Q54addr1MIC2 step,
wide,storedMICvalue,TXINH. tools/low_ptt_check.py readsclock/status/info/MIC2/
PTT/RF/lock, neverarmsRF; --after-test expects2TX(default), propercutoff and
E960|selectedtrim. Oldmanual_tx_test.py remains0.6.xonly andrejectsTXN1.
Currentactual0.6.3 settingsTXINH=true,FLOCKdefault0(CEHAM); preservedonflash.

Next askupdate-mode readiness toinstall0.7 exactSHA. Normalrestart, apply
SETTINGSupdate exactplan whileTXINHstillON, clock/runtime/factoryreadback.
Then ownerSETTINGS>SYSTEM>F-LOCK=GMRS/FRS, ALLCHANNELS>TXINH=OFF,
MICGAIN=DEFAULT; chooseVFOexplicitly (toggleout/back ifalreadyVFO), tune
462.650WIDE simplex/tonesoff, LOWTX shouldshow. Readlow_ptt_check(status)
toverifylocks/readiness thenENDreset andconfirmVFO/freqpersist. Then cablefree
two~1sphysicalPTTvoicepresses withoutPCarming, reconnectwithoutpowercycle,
low_ptt_check --after-test FIRST beforeotherreset. Validatenormalmicmenu and
VFOpersistence. Otherfreq/highpowerRF andfullGPSsharingstillunfinished.

Older checkpoints below historical:

# Historical: MIC31 comparison armed

Owner ready with receiver normalSQL restored. Hostarm --mic-step31 PASSED,
462.650WIDE,expectedMIC E97F,PA77A0,64MHz,PTTreleased/count0,
GPSfixtrue,2framingerrors/0queue,bat1880RAW/2bars. Armtrue/activefalse.
COM5closedWITHOUT END. Asked immediateunplugradioend,one~1sPTTvoice,
releasewait5s,reconnectwithoutrestart and reportvoice/staticwithnormalSQL.
Do notopenCPSuntiltestdone. Capture --after-test --kernelradio-0.6.3 FIRST,
archivewide_mic31_* reports before nextarm. Factory/MIC16 archives preserved.
NoRFpower/deviationchange. UserreportsvoiceatMIC16butquiet; needrealresult31.

# Historical: preparing MIC31

Owner heard voice, quiet, followedbyloudstatic. AftertestSUCCESS: requestedstep16
andactualMIC E970 match;PA77A0/DEV34D0 unchanged,WIDEtrue,oneTX2299ms,
release1,0stoperrors,fault0. PTTcount2 (firstexpiredattempt+successfultest),
last2383ms. Audio19=1041/43=3028/47=6040/50=0/7E=303E/29=AA00.
GPSfixtrue,0UARTerrors/0queue,bat1886RAW/2bars. ENDresetnormal,CPSclosed.
Archivedwide_mic16_*.json before anynextarm. Startupfrequency144.925again.

Receiver was deliberatelyMONITOR/SQL0. Explainloudhissreturnatcarrierlossmay
accountforrelease static, not provenRFshutdownfault; returnnormalSQL fornext
comparison. Voicepathnowuser-confirmed butlevelstilllow, notfinishedTXport.
Nexttestmicstep31 ->E97F (samebasePLUSdefault), onlylower5bitschange from
E970,PA/deviationfixed. No newbuildneeded; existingbounds/testscover0..31.
AskownerretunePRO462.650WIDE/main/PTTreleased/cableconnected, receivernormal
squelch462.650WIDE. Afterready arm --mic-step31 --kernelradio-0.6.3 exactSHA
39e8806895b192089215c9af5897a96cb78e69cf26a234838964d42b7ff31261.
Thenunplugradioend,one~1sPTTvoice,releasewait5s,reconnectwithoutrestart,
--after-testFIRST, archivewide_mic31_* beforelaterarms. NoRFpowerincrease.

# Historical: mic16 comparison armed

Owner reports first60swindowtimedout, requestedretry. Re-armPASSED withoutEND
at same462.650WIDE/mic16. PreflightTXcount0/fault0 confirms noRF on expired
attempt despitePTTcount1/1724ms. Currentnewarmtrue/activefalse,count0,
GPSfixtrue/errors0,bat1887RAW. Prompted immediateunplug/PTTvoice/reconnect.
Awaitresult then --after-test FIRST. No interveningCPS or reset whilewaiting.

Owner ready with receiver squelchopen. Host arm --mic-step16 passed on0.6.3,
selected462.650MHz/WIDE, expectedMIC E970,PA77A0,64MHz,PTTreleased/count0,
GPSfixtrue/0UARTerrors/0queue,bat1887RAW/2bars. Armtrue/activefalse.
COM5closedWITHOUT END. Asked unplugradioend,onePTTvoice~1swithin60s,
releasewait5s,reconnectwithoutrestart,reportvoice. Do NOT openCPSuntiltestdone.
Capture manual_tx_test.py --after-test --kernelradio-0.6.3 FIRST. It uses
successfulmanual_arm_report.json expectedMIC E970 and step16; archiveboth
reports as wide_mic16_* before anylaterarm. Factorybaseline preservedwide_factory_*.
NoRFpower/deviationchange. AftercaptureENDreset returnsstartupfrequency.

# Historical: mid-trim preparation

Owner reconnected: heardnothing but loudstaticatendofTX. Capturedfirst0.6.3
baseline SUCCESS forregister/cutoff checks ONLY, not end-to-end voice:
PTTcount1,last2207ms; TXcount1,duration2163ms,release1,0stoperrors,fault0,
MIC E963,DEV34D0,PA77A0,PLLexact46265000, MIC1wide=true/stepNone.
Audio regs:19=1041,43=3028,47=6040,50=0000,7E=303E,29=AA00.
TXmute bit15 ofreg50 isoff, AFfilterbypassbit0of47off. No obviousmute bit.
GPSfixtrue,3framingerrors unchanged/0queue,bat1891RAW/2bars. ENDresetnormal,
COM5free,noarmactive; startupfreq144.925again. Archivedwide_factory_*.json
before nextarm canoverwrite live reports. WIDE correction didnotrestorevoice.

Next owner retunes462.650WIDE(main/PTTreleased/cableconnected), receiverUV5RM
PLUS462.650WIDE tonesoff,squelchopen/MONITOR orSQL0. Explainmidrange trim16
(E970 vsfactoryE963) whilePA77A0/deviation34D0 remainfixed. Afterready:
manual_tx_test.py --arm --mic-step16 --kernelradio-0.6.3 exactSHA39e880... .
Hostcheckswide/freq/cal/clock. Then unplugradioend,one~1sPTTvoice,releasewait5s,
reconnectwithoutreset, --after-test FIRST. Archive step16 evidence separately.
If novictedvoice, inspect microphone power/routing and actual audio amplitude
before any further gain/deviation changes. No RF power/deviation instruments.

# Historical: wide/factory baseline armed

Owner ready after settingWIDE. Host arm PASSED: selected462.650MHz,
MIC1wide=true/mic_stepNone, expectedE963, factoryLow77A0,clock64MHz,
PTTreleased/count0,GPSfixtrue,3framingerrors/0queue,bat1892RAW/2bars.
Armtrue/activefalse; COM5closedWITHOUT END. No mic increase applied.
Asked unplugradioend,one~1sPTTvoicewithin60s,releasewait5s,reconnectwithout
restart, report voicelevel. Onlyfirstpress transmits. Capture --after-test
--kernelradio-0.6.3 FIRST before otherreset. Archive this baseline as test03
(or wide_factory) before any subsequent--arm overwrites manual_arm_report.
If stillquiet, inspect new audio regs and then considerstep16 after retune.
No serialprocess running; don't queryuntiltestdone/reconnected.

# Historical: bandwidth mismatch found

Owner main screen. Clockreport success64MHz/BRR556,3333/SysTick63999.
Runtime success: correctedchannels/settings andall9apps match; GPS30s21192bytes
0newerrors (aggregate3), fixtrueatstart/end but not everysample; battery1896RAW
2bars. FactoryC000..FFFF exactoriginalSHAe5d35d6a...; matching appmanifest now
installed=true, application_reportsuccess bound39e880...package, noNORwrites.
New MIC1gaininfo: mic_stepNone(factory), wide_fmFALSE. Active startup VFO is
NARROW, receiverUV5RMPLUS WIDE. Frequencyentry auto_modulation onlychangesFM/AM,
doesnotchangebandwidth, so mismatch plausible for previoustest; don'tclaim
proven complete quiet-audio cause. User informed: match WIDE then baseline
factoryMIC before optionalstep16. COM5free afterENDreset, noarmon0.6.3.

Next user tunes462.650MHz simplexFM, setsMENU>SETTINGS>CURRENT CHANNEL>W/N=WIDE,
exitsmain,tonesoff,PTTreleased,cablestillconnected, tellready. ArmWITHOUT
--mic-step first (factoryE963) to isolate bandwidth correction. ExactSHA
39e8806895b192089215c9af5897a96cb78e69cf26a234838964d42b7ff31261,
--kernelradio-0.6.3. Host willverifyMIC1wide beforearm. Then unplugradioend,
onePTTvoice~1s,releasewait5s,reconnectwithoutrestart, --after-test FIRST.
If stillquiet, retuneagainafterENDthen--arm --mic-step16 forE970 comparison.
Normal MICGAIN menu stillbypassed by restrictedpath; do notinstructchangingit.

# Historical: 0.6.3 flash done; restart pending

Owner requested flash. COM5 loader acknowledged all80blocks and finalchecksum,
receipt UTC2026-12-06T21:10:54.865145+00:00, exact39e88068... package below.
No serial process running, existing nine compatible apps retained; noNORwrites.
Ask normal restart, keepCOM5 connected and PTT released. Verify clock/runtime/
factoryreadback and mark matching apps verified before arming. ENDreset returns
144.925MHz, so ask retune462.650 after checks. New MIC1 reportswide flag;
if PRO narrow setwide and baselinefactoryMIC before gain comparison. NoRFarm
sent on0.6.3; microphone override remainsNone atboot.

# Historical: 0.6.3 candidate prepared

Owner thinks voice went through but very quiet. Captured cable-free test02:
SUCCESS, one factoryLow77A0 transmission1914ms,PTTrelease stop1,0stoperrors,
faultstage0,MIC E963/DEV34D0/GPIO8040/PA77A0/STATEC1FE,PLL46265000 exact.
PTTcount2,last893ms. GPSfixtrue,2framingerrors unchanged/0queue,bat1913RAW.
Test02 arm and after-test safely archived manual_test02_*.json on0.6.2.
END reset returned startup144.925MHz again; COM5 released; no arm active.
Owner explicitly confirms carrier started ONLY on deliberatePTT, not unplug.
Do not assume unplug consumed test. Receiver corrected to UV-5RM PLUS, WIDE FM.

Investigation: manual test intentionally forces factory MIC E963, bypasses
normal menu MIC GAIN control. Factory low5 trim3, PLUS default E97F/trim31.
Published PRO stock init maskslow5 then ORsC4C0 ->E963. Deviation04D0 matches
factory, no proof increasing deviation is appropriate. Actual PRO bandwidth
was not logged in0.6.2. Keep RF power/deviation fixed while checking audio.

Built0.6.3 optional VOLATILE mic trim0..31; preserves factory upper bits,
PA77A0 andDEV34D0. Legacy arm remains factoryMIC, new20byte Mtoken optionally
appends step. Q54addr1 MIC1 returns requestedstep(ff=factory)/wideflag;
RFT1debug extended24->36bytes with regs19,43,47,50,7E,29 snapshots.
Host arm verifies wideFM to match receiver. --mic-step16 gives E970, NOT
automatically enabled at boot or without explicit arming. No NOR/UI app change.
Old normal MICGAIN menu is still bypassed by this restricted test; proper
permanent TX/control integration remains work after audio comparison.

Candidate artifacts/radio-0.6.3/UV-5RH_PRO_0.6.3_MIC_TRIM_TEST.dat
SHA39e8806895b192089215c9af5897a96cb78e69cf26a234838964d42b7ff31261.
79,320raw/80loaderblocks/82,000packagebytes, arena20000800/ABI62d94a03 same,
6144bytes static-to-stack.53Rust/43Python tests and coreClippy-Dwarnings pass.
All9apps byte-identical to installed0.6.2; no app writes required. Not installed.
manual_tx_test.py now defaults0.6.3, validates matching arm report + MIC word
after test, and accepts newreadbacks. clock_check.py now accepts --kernel,
defaults0.6.3; specify0.6.2 explicitly if checking installed oldfirmware.

Next manual update-mode readiness, install0.6.3 exactSHA. Normal restart and
clock/runtime/factoryreadback; mark matching app verification after livepass.
Retune462.650MHz because ENDresets restore144.925. Query MIC1wide flag via
read-only manual tool (resets afterwards; retune again if needed) OR arm
preflight; if PRO narrow, set WIDE first and consider baseline factory retest.
Once wide confirmed, --arm --mic-step16 exactSHA for controlled louder-voice
comparison, then unplugradioend,PTT~1svoice,releasewait5s,reconnectwithoutreset,
capture --after-test FIRST. Arm60s,onePTT,3scutoff. Do not promise actual gain
dB or output watts/deviation/spectrum; only secondradio available.

Older checkpoints below are historical:

# Historical: cable-free retest armed

Owner retuned462.650 and ready. Second successful arm report: armedtrue,
activefalse,count0,clock64MHz,PTTreleased,PAexpected77A0, GPSfixtrue with2
framingerrors/0queue, battery1914RAW/2bars. COM5 closed WITHOUT END.
Instructed unplug programming cable from RADIO end keepingpoweron; first
PTT~1s with voice within60s, releasewait5s, reconnect without restart and
report secondradioaudio. No other buttons. Do not open CPS before result.
Next capture manual_tx_test.py --after-test --kernel radio-0.6.2 FIRST.
Archive reports for test02 before overwriting if another trial needed.
Earlier firstRF902ms evidence safely saved under manual_test01_*.json.

# Historical: second-arm preparation

Owner heard static, notes programming cable prevents microphone use. First
--after-test report SUCCESS: RF TXcount1,duration902ms,factoryLow77A0,stopreason1
(PTTrelease),stopwriteerrors0,faultstage0. MIC E963/DEV34D0/GPIO8040,
PA77A0/STATEC1FE,actualPLL46265000=expected. PTTcount3,last501ms, RF only1
because armone-shot. GPSfixtrue,5framingerrors/0overrun/0queue (unchanged since
pre-arm). Battery1917RAW/2bars. Carrier/voice not fully validated by static;
voice, power/deviation/spectrum remain unconfirmed.

Archived first evidence manual_test01_arm_report.json and
manual_test01_after-test_report.json before overwriting live report paths.
After-test tool END reboot returned selected frequency144.925MHz. Attempted
second arm REFUSED by exactfreq preflight; M token was NOT sent, no RF, then
ENDreset. Current manual_arm_report.json success=false documents that refusal.
COM5 free, test NOT ARMED. Ask owner retune active PRO to462.650MHz simplex
FM with cable still connected, main screen/PTTreleased, tellready. Then arm,
immediately instruct unplug cable at RADIO end keepingpoweron, one~1sPTTvoice
test within60s, releasewait5s, reconnect without powercycle, report audio.
Capture --after-test FIRST. Plug removal/insertion may create PTT transitions;
if one-shot consumed before intendedpress diagnose duration/fault, do not
mistake missing voice for microphone failure. No RF power/deviation instrument.

# Historical: first test armed

Owner ready, tune462.650 confirmed by device. manual_tx_test.py --arm PASSED,
armed=true/active=false, one physical PTT allowed within60s. COM5 closed WITHOUT
END; DO NOT run another CPS session until owner reports test done (disarms).
Asked one ~1second PTT press with voice, release, wait5sec, secondradiofeedback;
keep powered on. Capture manual_tx_test.py --after-test --kernel radio-0.6.2
FIRST before other reset/recovery. Arm report saved manual_arm_report.json.
Pre-arm noTXcount0, PTT released/releaseSeen, clock64MHz, factoryLow77A0,
GPSfix=true,5UARTframing errors/0overrun/0queueoverflow, battery1921RAW/2bars.
After response: capture evidence before END. If no count/expiredarm, do not
claim RF failure; inspect fault_stage and PTT latch, then rearm when ready.

# Historical: pre-arm checks complete

Owner confirms menu much faster and explicitly requests low-power TX test.
Clock report success: actual64MHz,APB1=32MHz/APB2=64MHz, UART556/3333,
SysTick63999. Chip word447372760,ROM entry536865149; status0. MENU216ms,
max217ms,2opens vs previous1676ms (~7.8x faster). No fallback.
Runtime report success: corrected channels/settings and all9app hashes match.
GPS30s13897bytes,0newerrors, aggregate3errors present before observation;
fix acquired by end, not all samples fixed. Battery1923..1925RAW/2bars.
Independent factory calibration readback exact SHAe5d35d6a... . Matching apps
marked installed with successful application_report bound to0.6.2package SHA.
No NOR writes needed. COM5 released by END. No TX arm/PRO RF yet.

Next owner tunes active PRO and second radio simplex462.650MHz analogFM,
tones off; recheck RX after clock change; leave main screen, PTT released.
Once ready, tools/manual_tx_test.py --arm --kernel radio-0.6.2 with exactSHA
01319de4af82ffb712a3745c007a711b5286151d4db8931527ade9770c45502e.
This only arms one physicalPTT, does not key RF. Immediately request one
~1second physical press with voice, release, wait5sec, report secondradioaudio.
No CPS session until done; any handshake disarms. Capture --after-test FIRST
before any other reset so retained PTT/TX/cutoff/RF diagnostics survive.
Keep powered on. Three-second cutoff/factoryLow77A0/exactfreq constraints.

Older checkpoints below are historical:

# Historical: 0.6.2 flash complete; restart pending

Owner ready in update mode. COM5 loader acknowledged all80blocks and final
checksum, receipt UTC2026-12-06T20:49:33.005719+00:00, exact01319de4... package.
No serial process running. Existing nine matching apps retained, no NOR writes.
Ask normal restart then MENU/speed feedback; leave powered on and COM5 attached.
Run tools/clock_check.py --require-menu FIRST before any other END/reset to
capture clock status and timing. Then runtime/factory readback as below. No
TX arm has been sent. New actual clock/boot remains unconfirmed until restart.

# Historical: 0.6.2 candidate prepared

Owner says0.6.1 MENU is still painfully slow vs UV5RM. Captured BEFORE reset:
MENU last/max1676ms,2opens. Then runtime readback PASS: corrected channels,
settings and all9app hashes match.30sGPS12180bytes/0newerrors, no position fix
throughout (do not claim fix). Battery1994..1996RAW/3bars. Independent factory
C000..FFFF read matches original SHAe5d35d6a... . 0.6.1 app manifest installed
and application_report success saved (no writes). Radio currently0.6.1,
COM5 free, normal main screen after END. No TX arm or RF test has occurred.

Clock investigation: user's UV5RM source120MHz, PRO bringup8MHz. Published PRO
v1_0_92 configures HSE8*16=128MHz, APB1/2=64MHz, SPI2/SPI3 /8=8MHz. Exact
originalv1_0_09 not available: this is reference evidence, not measured max on
this board. See research/PRO_CLOCK_EVIDENCE.md and pro_clock_startup.txt.

0.6.2 builds stock-derived PLL sequence at conservative64MHz, APB1=32,APB2=64,
LCD/NOR8MHz (same inferred published stock bus rate). Guards chip revision
1A/1B/1C and ROM pointer; uses stock revision-specific ABI and flash divider,
bounded ready waits and8MHz HSI fallback. All serial/SysTick/delay/RF/keypad/
softwareSPI timing follows selected clock. ADC8MHz fast/2MHz fallback.
Read-only0x48CLK1 reports status/clocks/chip/ROM/RCC/UART BRR/SysTick reload.
tools/clock_check.py reads clock + retained MENU timing before END reset.

Candidate artifacts/radio-0.6.2/UV-5RH_PRO_0.6.2_CLOCK_TEST.dat
SHA01319de4af82ffb712a3745c007a711b5286151d4db8931527ade9770c45502e.
79,040 rawbytes,80loaderblocks,82,000 packagebytes. Arena20000800/ABI62d94a03
unchanged,6144bytes static-to-stack. All9apps byte-identical to installed0.6.1;
compatibility_report saved, no app writes required.52Rust/42Python tests,
coreClippy-Dwarnings and build size/address checks PASS. Not installed yet.

Next ask manual update-mode readiness, flash0.6.2 exactSHA. Owner normalrestart
then MENU/speed feedback, leave powered on. Run clock_check.py --require-menu
FIRST before any other END/reset. Expectedstatus0/64MHz/PCLK1=32MHz,
UART556/3333,SysTick63999. Fallback status nonzero means clock test not passed;
record chip/ROM details and investigate, don't claim speed hardware limit.
Then runtime0.6.2 +factorycalreadback, GPS/battery/RX/control checks. Mark
matching0.6.2 apps installed and application_report (with kernelpackageSHA)
only after live verification. Host manual_tx_test.py defaults0.6.2 and checks
clock consistency before arm; do not arm until clock/display/RX checks pass.

Older checkpoints below are historical:

# Historical: 0.6.1 flashed; normal restart pending

Owner requested flash. COM5 loader acknowledged all76blocks and finalchecksum,
receipt UTC2026-12-06T19:56:35.976218+00:00, exact e7330114... package below.
No serial process running. Existing matching apps retained; no app writes.
Request normal restart then MENU opening/visual feedback, leave powered on.
Capture tools/display_check.py FIRST before any other CPS END/reset, because
the new timing latch clears at reset. Then runtime --kernel radio-0.6.1 and
factory calibration readback to validate NOR bulk reads. No TX arm sent.
The prior next-step order below is superseded: capture display timing first.

# Historical: 0.6.1 candidate prepared

Owner confirms RX works on installed0.6, but MENU opens slowly with visible
top-to-bottom filling. SETTINGS opening was NOT confirmed separately. No PRO
TX has occurred, no manual arm sent, COM5 free. Do not proceed to TX test yet.

Investigated code: CPU deliberately8MHz HSI; LCD4MHz, NOR1MHz. LCD draw_iter
uses CASET/RASET/RAMWR for every pixel; menu backdrop reads external NOR one
line at a time with generic spi_transfer doing repeated per-byte checks.
These are software overheads; no measured stock/max hardware performance.
Full40KiB framebuffer does not fit conservative16KiBRAM. Keep clock unchanged.

0.6.1 candidate groups adjacent horizontal pixels in one LCD transaction,
adds a NOR read-stream path (one matched RX byte per dummy TX, same clocks,
bounded waits and failure handling), fixes contiguous clipping color offsets,
and records full MENU render last/max milliseconds/count via read-only0x56.
GPS parsing and physical-PTT cutoff service retained during LCD work.
tools/display_check.py captures timings after owner MENU test, then END resets.

Package artifacts/radio-0.6.1/UV-5RH_PRO_0.6.1_DISPLAY_TEST.dat
SHA e7330114de3a447a8ba73db5ed7a0a5a396d663c02a6700f22932bb338572285.
77,596 raw bytes,76loaderblocks,77,904 packagebytes. Arena20000800/ABI62d94a03
unchanged,6144bytes static-to-stack. All9rebuilt app packages EXACTLY identical
to installed0.6 apps: no app rewrite needed. compatibility_report.json saved.
48 Rust tests (3 actual LCD-driver bus-capture tests),40Python tests, coreClippy
-Dwarnings and build size/address checks PASS. Not installed/hardware validated.
Single160pixel row test sends331bytes/onewindow vs old2080bytes/160windows;
this is NOT a measured full-menu speedup. Real timing/screen check pending.

Next manual update mode, install0.6.1 exactSHA. Normal restart. Run runtime
readback --kernel radio-0.6.1 to verify new NOR bulk path reads channels/apps,
then independently compare factoryC000..FFFF to original NOR backup. Existing
0.6 app update report already proved calibration unchanged before this build.
No writes needed. Mark matching apps installed/verified for new kernel only
after successful live checks; save new application_report with packageSHA for
manual_tx_test.py binding. Ask owner MENU then SETTINGS then exit, note speed,
leave powered on; capture display_check BEFORE any other END/reset. CheckGPS
and RX. Future manual_tx_test.py now defaults --kernel radio-0.6.1 and refuses
arm until installed kernel plus matching successful app verification report.

Older checkpoints below are historical:

# Historical: 0.6 apps installed; RX/control check pending

Owner confirmed main screen after normal restart. All nine matching apps
installed and full32KiB readbacks verified, channels/settings/factory calibration
unchanged. artifacts/radio-0.6-apps/application_report.json success=true.
App manifest installed=true. Runtime report success=true: corrected logical
channels and settings match references; all9app hashes match. GPS 30seconds:
17,712 received bytes, zero new errors, every sample has fix; aggregate0errors.
Battery2002RAW/3bars. END reset returned normal, COM5 released.

Next owner should test SETTINGS app opens/exits, tune both radios simplex
462.650MHz and confirm PRO receives the second radio. Leave PRO on main
screen462.650 with PTT released. Then use manual_tx_test.py --arm with exact
package SHA only once ready for immediate physical one-second PTT voice test.
No arm has been sent; no RF transmission from PRO has occurred. Await owner's
RX/control check before arming. Capture --after-test before other resets.

Earlier checkpoints below are historical:

# Historical: 0.6 flashed; normal restart pending

Owner requested flash. COM5 loader acknowledged all76blocks and finalchecksum,
receipt UTC2026-12-06T19:34:19.431429+00:00; exact d40c5a73... package below.
No serial process running. Normal restart required next. Matching nine apps
have NOT yet been installed. Run exact prepared app plan after restart, then
runtime/RX checks. Do not arm or press PTT yet. 0.6 boot is disarmed.

The following pre-flash checkpoint describes the reviewed package:

Radio currently runs 0.5.1 on COM5; all RF TX remains disabled. Owner completed
the main-screen/PTT check. Baseline and after-press verification PASSED:
one qualified press, 1362ms, released afterwards; all PA previews match stock
emulation. GPS fix true, four UART errors and zero queue overflows. See
artifacts/radio-0.5.1/after-press_ptt_calibration_report.json. Earlier 0.5
failed-latch capture below is historical and was resolved by this new test.

Owner selected 462.6500MHz for the first manual Low voice test; second radio
only. No RF output has been tested yet. 0.6 is built, NOT installed or armed.
Package artifacts/radio-0.6/UV-5RH_PRO_0.6_MANUAL_LOW_TX_TEST.dat
SHA d40c5a7322e2db02778ca298022f622064da6d9fd232996b532dad36ffca77d3.
75,724 raw bytes, 77,904 package bytes, 76 loader blocks. Arena 0x20000800,
8192 bytes; 6144 bytes static-to-stack. All nine apps rebuilt for ABI62d94a03.
App update plan SHA256aaf2507425636663f7273be5c191ddf79a8a00179ce6167bc442501d4f67d.
45 Rust tests, 39 Python tests, hardware-core Clippy -D warnings and kernel/
app size/address checks PASS. Kernel still has inherited build warnings.

0.6 boots on MAIN RADIO with GPS in background. General/VOX/app TX blocked.
Dedicated private test permits only simplex FM462.650MHz, physical qualified
PTT, one press per volatile explicit PC arm, factory Low target119/PA77A0.
Arm expires after60s, cancels on non-PTT key/CPS session/reboot. Release and
3s cutoff serviced from main loop, LCD and delay routines. RF readbacks and
cutoff ACKs logged. This is a hardware test, not a finished TX port. New PRO
RF switch mapping and GPS interrupt-priority change require live validation.

Next: ask owner for update mode (PTT+both side keys, power on, dark screen).
Install exact package via tools/install_test_build.py0.6 --expected-sha256.
Then normal restart and tools/update_pro06_apps.py --apply with exact plan SHA;
back up all9slots, verify full readbacks and unchanged channels/settings/cal.
Do NOT rerun commissioning or replace corrected channels with old migration.
Run runtime checks BEFORE arming. Recheck RX, main screen, GPS and apps.
Have owner tune both radios to simplex462.650MHz, prepare for brief test.
Only then tools/manual_tx_test.py --arm --expected-package-sha256 exactSHA;
this closes without END and never keys RF. Immediately ask one physical PTT
press ~1sec with voice, release, wait5sec. No intervening CPS session (disarms).
Capture with --after-test before any other recovery/reset. It retries handshake,
reads retained TX/PTT/RF/GPS details then END/resets. No COM5 process running.

Older checkpoints below are historical and superseded by this action.

# Historical: 0.5.1 restart pending

Owner says next build must start on main radio screen, not GPS. Implemented:
App::new starts Mode::Standby; GPS remains enabled at boot and available through
MENU>GPS.0.5.1 flashed after owner requested flash; all72blocks and checksum
acknowledged, receipt UTC2026-12-06T18:28:08.720678. No COM5 process running.
Normal restart/main-screen confirmation requested; leave PTT until baseline.
After confirmation run baseline --kernel radio-0.5.1, then release COM5 for
physical one-second PTT press/release, then read after-press latch directly.
Package artifacts/radio-0.5.1/UV-5RH_PRO_0.5.1_MAIN_SCREEN_TEST.dat
SHA39984a9b46cd2bbb4d71ef988355cdf5ddf492ffd02db6c3a59ea2244c92b3c2.
72,276 raw bytes,72blocks,6432bytes static-to-stack. All nine app packages are
byte-identical to installed0.4/0.5 apps; no app rewrite or storage migration.

0.5 baseline read PASSED: all three PA previews (current144.925MHz,150MHz,
462.725MHz) match emulated stock values/addresses/gain. PTT released, armed,
zero presses; GPS UART/queue errors0. baseline_ptt_calibration_report.json.
Owner then pressed/released PTT once. First after-press handshake timed out.
Recovery pro_readback.py succeeded, GPS fix=true,0errors, but its END reset
cleared the PTT latch. Therefore physical PTT detection is UNCONFIRMED; do not
claim pass. Owner informed plainly. Avoid extra recovery/reset before reading
PTT. verify_pro_ptt_calibration.py now retries read-only handshakes up to3times,
timeout3sec with2.1sec gaps, and supports --kernel radio-0.5.1 so reports do not
overwrite0.5 evidence. New retry test passes; no END/reset during retry.

Next: request update-mode readiness and flash0.5.1 exact SHA. Then normal restart
should show main radio screen. Run baseline with --kernel radio-0.5.1, release
COM5, ask owner PTT~1second/release, then after-press --kernel radio-0.5.1.
The current and next builds CANNOT TRANSMIT. Once PTT checked, continue PRO TX
path review (audio/deviation/band switches); only second radio available, no RF
power/deviation/spectrum measurements possible here. Also test GPS error detail
while navigating menus. Channel-power correction already applied; do not rerun.

Older checkpoints below are historical, superseded by the current action.

# Active checkpoint:0.5 flashed; normal restart pending

Owner requested flash;0.5 installed onCOM5. Loader acknowledged all72blocks
and final checksum; receipt UTC2026-12-06T18:20:57.441337. Normal restart has
been requested; owner should leave PTT alone until baseline read completes.
No serial process is running. After startup confirmation run:
py tools/verify_pro_ptt_calibration.py --phase baseline --port COM5
Then ask for one ~1second PTT press/release, with COM5 released, and run
--phase after-press. All TX guards remain enabled.

Owner confirms battery bars look good and BAT ADC2044RAW. Second radio only;
no RF power meter/dummy load. TX remains disabled. No serial process running.

Fixed a real host migration power-label bug BEFORE TX enable. Stock power0/1/2
is Low/Mid/High; PLUS codes1/2/0. commission_pro.py/tests now correct. A bounded
correction updated only byte14 of42 custom channel records, preserving the
complete32KiB channel image and verifying calibration/settings/VFO unchanged.
Report artifacts/channel-power-correction/application_report.json success=true.
Full32KiB after SHA65bcac794841e5fcf7467cbc160901f4ef548ae8d58f8207cec74e8d56e979ec.
Original migration channels.bin remains immutable historical evidence.
verify_pro_runtime.py now selects the corrected reference when report succeeds.
Do not rerun commissioning or overwrite channels with the old prepared image.

0.5 package installed; runtime/PTT/calibration checks pending:
artifacts/radio-0.5/UV-5RH_PRO_0.5_PTT_CAL_TEST.dat
SHA d0854201107ee2e5c729e7ef4c664dc6bef13ea8f88576925e0f8adff3048969.
72,300 raw bytes/72 blocks,6432 bytes static-to-stack. All nine rebuilt apps
byte-identical to installed0.4 packages, arena200006e0/ABI7588dc5a unchanged.
No app rewrite/storage migration required.17 hardware tests, Clippy-Dwarnings,
34 Python tests and kernel vector/size/RAM checks pass.

0.5 changes: read-only PA preview Q51 selections0=currentTXfreq,1=150MHz,
2=462.725MHz,32byte CAL1 response; K4Baddr1 PTT latch10bytes, addr2 GPS UART/
queue errors4bytes. OriginalKaddr0 remains raw-key1byte. PTT now time-based
50ms activation, immediate sampled release, boot-held requires release. Counts
physical presses/duration in Radio. ALL TX/PA guards still active.
GPS service during LCD drawing every256pixels; newuart_errors/queue_overflows
u16 fields fit prior BSS padding, so overlay arena unchanged. A later0.4 status
recorded5 errors after UI use, even though30sec steady test had zero; distinguish
cause on0.5. Do not claim sustained zero errors beyond measured windows.

PA interpolation model verified against actual offline ARM execution of stock
v1_0_92 routines:1607freq/4821power cases. Local Unicorn2.1.4 in.tools/python;
tools/emulate_pro_calibration.py and generate_pro_calibration_vectors.py, report
research/pro_stock_pa_emulation.json; fixtures hardware-core/tests/. No ports or
peripheral mappings in emulator. Actual NOR backup provides per-unit targets.
PRO calibrationwindow4-byte records C000/C024/C058/C084, integerMHz interpolation
and endpoint fallback260/520MHz. PA setter0x8005a70 usesgain20 forLow/Mid and
factoryC4C3=3F forHigh; enabled words target<<8|80|gain. At150MHz targets111/170/234,
words6FA0/AAA0/EABF. At462.725MHz119/171/248, words77A0/ABA0/F8BF.
Do NOT use PLUS FF/D7/C3 drive words orF000 tables. Preview only; actualTX path
still inherited and blocked. Transmit audio/deviation/band switching require
PRO-specific review before any TX-enabled build. No RF measurements performed.

Next: request manual update-mode readiness onCOM5, install0.5 with exact SHA,
normal restart, run tools/verify_pro_ptt_calibration.py --phase baseline. It
compares actual cal reads to emulated stock values and reads PTT/error counters,
then END resets. COM5 must be released; ask owner to press/release PTT once for
~1second (NO RF possible on0.5). Then --phase after-press checks one real press,
released state and duration150..3000ms. Do not hold CPS session during press:
PTT shares UART1RX PA10. Stock input routine also reads GPIOA bit10; UART1TX PA9
shares lower side key and is driven only during serial writes. Test PTT before
considering TX enable. Then verify GPS error counters during menu navigation.

All further details below are historical and superseded where inconsistent.

# Active checkpoint: 0.4 battery validated; transmit calibration research

User authorized installation/migration, confirmed normal restart, and reports
all requested UI steps work: EXIT from GPS, digit5 entry/clear, MENU launcher,
and CALL opening TEXT. No repeated full keypad recording is needed.

application_report.json: success=true, all42 channels and nine apps read back,
all protected factory bytes 000000..190000 and 1FE000..200000 unchanged.
persistence_report.json: success=true, logical channel table SHA matches plan,
a temporary backlight change survived a software reset, then original settings
were restored and verified after another reset. GPS fix=true on0.3.
The final persistence status reported3 GPS errors shortly after reset; do not
claim zero errors for every0.3 startup. Earlier longer runs had zero errors.
COM5 released. No active serial process or pending question at this checkpoint.

0.3.1 installed after the owner replied ready. Loader V2_00_00 acknowledged all
72 blocks and final checksum; receipt timestamp20261206T051939. Normal restart
confirmed by owner: screen is on GPS menu. Read-only runtime_report.json verifies
all42 channels, original settings and all nine installed apps. GPS acquired a
fix during observation; initial21,899 and final42,727 bytes, zero errors. The
30-second observation recorded13,994 additional bytes without new errors; fix
was acquired during the window, so not every sample was fixed. No COM5 process
is running. User confirms monitor hiss and actual receive audio at462.725MHz
and150.000MHz. The older question about a known active frequency is superseded.
No further receive test is needed before the battery stage.
0.3.1 changes: main now explicitly enters RX after the boot
sequence, because App::new only set cached frequency and normal boot left RF
idle. Main delay_ms now services GPS each millisecond. TX remains inhibited;
no factory data or custom settings/app migration changes. All nine rebuilt apps
are byte-identical to installed0.3 apps; arena and ABI match. No app rewrite or
storage initialization needed. 23 Python tests passed, kernel vector/size/RAM
checks passed. Package SHA3af76f6de89cc37c0b47320d9a127c880571afe7feff3c93285d7da2a1ec2d72.
0.4 flashed onCOM5 after owner explicitly requested flash. All72 blocks and
final checksum acknowledged; receipt UTC2026-12-06T17:45:58.346785. No serial
process is running. Owner confirmed normal GPS-page startup. SETTINGS slot0
update succeeded with full32KiB readback (report inradio-0.4-apps). All42channels,
original settings and nine app package hashes match during0.4 runtime check.
GPS fix held for30seconds;17,261 newbytes, zero errors. Battery samples range
2047..2049 and map to3bars. Voltage calibration is NOT established.
CPS END reset completed; COM5 released. User confirms battery bars look good
and BAT ADC2044RAW. Battery ADC/icon/SETTINGS functionality is validated.
User has a second radio only, no RF power meter/dummy load. TX remains blocked;
no actual RF power/deviation/spectral measurement has been made.
0.4 changes: PC0/ADC1channel10 battery read, bounded calibration/
conversion waits; failure sentinelFFFF. PRO stock bars thresholds1608,1840,1968,
2064 from0x80065f4, confirmed in publishedv1_0_92. No voltage scale assumed.
SYSTEM BATCAL becomes read-only BAT ADC showing raw12-bit reading. Only SETTINGS
app changes; eight other apps should remain byte-identical, same arena/ABI.
Bounded slot0 updater tools/update_pro_settings_app.py is ready. It saves the
existing32KiB slot, refuses unknown app content and verifies the full rewritten
slot. Four new updater refusal/bounds tests pass. Exact update plan SHA
877899048605b85a82e7dfa1ca622ca99af30a3171880e10ab0d561ecfb96f0b.
Kernel package SHA3bf91731f9058e6796ed77a3ed44ea635b81be444b1deaf431736d787ba1c62f.
Kernel raw70460bytes/72blocks,6432bytes static-to-stack;13hardware tests, Clippy
-Dwarnings and28Python tests pass. Apps arena/ABI unchanged, eightpackages
byte-identical. SETTINGS21180bytes changed to read-only BAT ADC.
Next: trace PRO PA/calibration routines offline against the original NOR.
Unicorn2.1.4 installed in.tools/python for offline stock-routine emulation.
Found PA setter0x8005a70: powerindex0/1 usesgain20, index2 usesfactoryC4C3(3F);
enabledPAword=target<<8 |gain|80. PRO PA tables are4-byte records atC000,C024,
C058,C084 (three power targets each), NOT PLUSF000/40/80.
Important conversion bug found before TX enable: commission_pro maps stock
power2High toPLUS2Mid, stock0Low toPLUS0High. Correct mapping is[1,2,0,0]
for stock0/1/2/3 (PLUS1Low,2Mid,0High). Correct offline converter/tests and
prepare a bounded channel-power correction preserving all other bytes before
any TX-enabled build. Do not rerun commission initialization. TX was disabled
throughout so no transmissions used these incorrect labels.
No repeated commissioning/initialization; channels/settings preserved.
After app update, verify runtime using updated verify_pro_runtime.py, which
now selects corresponding version-apps manifest. Inspect battery_raw/bars in
status and ask owner whether icon is plausible. ADC unvalidated flag remains
set until live validation; do not claim voltage calibration.
Battery ADC functionality observed; displayed UI confirmation and voltage
accuracy remain unverified. TX, VOX, unmappedoutputs
remain disabled. C4FE031F is used by stock DCS encoder polynomial code (0x8002908/
0x8002a68), not a battery voltage calibration reference.

The following older checkpoint is retained as historical engineering evidence;
its statements that0.3 is uninstalled/migration unauthorized are superseded.

# Current PRO firmware checkpoint

User wants UV-5RH PRO GPS custom firmware from desktop UV-5RM PLUS, same HTML
programming app, no disassembly. COM5. Latest user: "whats next?". Answered in
commentary and prepared0.3; no stop request. No agents used. No active processes
or pending questions at time this note was written.

## Installed:0.2.2 (not0.3)

SHA ee32041799072b332169d77ea2e4931f7a82e810557ebed534c5891c68234006.
User authorized flashing0.1 and0.2/0.2.1/0.2.2 tests.0.3's NEW persistent migration
has NOT yet been authorized/applied; explain42channel/9app protected migration
when requesting update-mode readiness. All current-radio NOR writes/TX disabled.
GPS fix confirmed with zero UART errors through two-minute test and independent
calibration reread. Screen upright/steady confirmed by user.

Actual hardware: CPUID412fc230 Cortex-M3r2p0; RF ID4829; NOR c46015,2MiB;
loader V2_00_00; startup5RH-501-NRF B /v1_0_09. GPSUSART2PA3/9600 PB6high.
RF SCLPA14/SDAPC15 E2/E3. LCDSPI2 PB13/PB15 PB12CS PA12DC PA8reset;
brightness DAC2PA5 at40007414 ENbit16, PD2low. NOR SPI3PB3/4/5 PA15CS.
AFIO_MAPR must be written once withSWJdisable4<<24 andSPI3remap1<<28; laterUART
RMW previously reenabled debug and brokeRF/NOR. SPI3 must drain oldRX/waitBSY.
0.2.2 fixed byte-offset issue; all4HW/SW modes match stock prefix.

## Backups

Full2MiB: backups/pro-kernel-20261206T042258_325920Z/external_nor.bin
SHA44dc9a135c02a57f025ed1c70b01a15d2aec277fa4a717a8e78b14463b4d9902.
First49152bytes match stock SHA49f995385b29f3fdc5a5449e31cf74aa6b37ef8ea1f9b2135b34a25c15bc4483.
Independent softwareSPI first64KiB matched, SHA
e48c93cccd6d0c5b88a0fb783b4e31f9492654f74ed1076940a21e9f07c3618f;
CRC32c77f0136. CalibrationC000..FFFF separately copied. Reports in same backup
folder. Original v1_0_09 executable unavailable. Factory data/resources below
190000 preserved; tail1FE000..200000 contains334nonzero/nonFF bytes, protected.
No factory data has been programmed/erased in this task.

## Prepared0.3 ? NOT installed

Package: artifacts/radio-0.3/UV-5RH_PRO_0.3_RX_CPS_TEST.dat
SHAf4b29482a0334c635c95b1ee28458cd6e6c3ea4a7a61537700d1425cf1cbd46c
Binary69656bytes;6432bytes static-to-stack,16KiBRAM,8MHzHSI,
continuous SysTick1ms, IRQ GPS queue with foreground parsing.
Nine apps built in artifacts/radio-0.3-apps/, actualarena0x200006E0,
ABI0x7588dc5a. TEXT directAT32 GPIO replaced by new kernel RF registerAPI;
TX/PA block applies there too. Unshipped TX/scramble labs retain oldGPIO; app
builder rejects oldGPIO in selected packages. GPS app clock now2000epoch.
TEXT log logical1F0000..1F4000 maps physical1FA000..1FE000. Quickdata194000
maps1F2000; genericappdata extends only to19C000 so no aliasing withTEXTlog.
Original HTML copied UV-5RH_PRO_Channels.html, BYTE-IDENTICAL except windowtitle.

Plan artifacts/radio-0.3-migration/plan.json
SHA2cf95903d71cd02dc444cb168fc43f1e2b8156306a08b89c6a58abb378f39ccd
42activechannels, no name truncation, allFM/no tones, plus9apps. DefaultsTXinhibit,
CALL=TEXT,longCALL=monitor,unmappedflashlightoff. All assets/hash checks prepared.

Protected namespace tests in hardware-core/storage.rs.0.3 constructor enables
mapped custom reads/writes only with16byte PRO3-STORAGE-v1! atphysical19B000.
Explicit X58 token PRO3-INITIALIZE checksJEDEC andfactory first64KiB CRC, then
erases ONLY custom settings64KiB. Host writes42channels/settings/apps, reads
physicaldata back, compares ALL protectedfactorybytes+tail, then Y59 token
PRO3-COMMIT writes marker. Interrupted precommit reboot returnsreadonlystockview.
Committeddevices refuseXreset. Every WREN/program/erase checksphysical range
190000..1FDFFF. No chiperase/unprotect command. Page/erase readback checked;
write faults stop subsequent writes and do not get fake ACKs. API savebools fixed.

Install AFTER explicit stage selection and dark update mode:
py tools/install_test_build.py 0.3 --expected-sha256 f4b29482a0334c635c95b1ee28458cd6e6c3ea4a7a61537700d1425cf1cbd46c --port COM5
Then normal restart. Commission ONLY after scope authorization:
py tools/commission_pro.py --apply --expected-plan-sha256 2cf95903d71cd02dc444cb168fc43f1e2b8156306a08b89c6a58abb378f39ccd --port COM5
Full protected-region verification takes several minutes; keep user updated.
Read-only tools/pro_readback.py stays separate and cannot send writes.
CPS Istatus PRO2magic,byte26=3 identifies0.3. D64byte reads areLOGICAL again for
originalapp compatibility; d64hex512byte bulk reads remainPHYSICAL forbackup.

## Key map

Secondrecord research/keypad_record_20261206T043217_018902Z.json captured:
row0 [None,9,5,1];row1 [VM,8,4,EXIT];row2 [BAND,7,STAR,DOWN];
row3 [AB,0,3,UP];row4 [HASH,6,2,MENU].19unique front keys.
CALL appeared asindex2 (same as5). Candidate: CALL directly groundscolumnPC8.
0.3 testsPC8low with ALLrowsreleased before matrixscan; rawK returns21CALL,
20lowerSide2PA9. New distinction unvalidated. Next check5/CALL/EXIT/MENU only;
do not ask user to repeat20keys. User replieddone to bothrecordingquestions.

## Validation / remaining

36Rusttests total (4board+14GPS+12hardware+6protocol), newhardwarecore12 and
Clippy-Dwarnings passed; othercomponenttests passed beforelastcore addition.
23Python tests passed after migration tools. Kernel and9apps build; kernel has
47inheritedunused/deprecatedpre_init warnings, not warningfree. Latest artifact
sourcehashes checked; package/plan/appkernelbinding checked.0.3 reviewREADME saved.

Next: explain newstage and get manual update-mode readiness, install0.3,
restart, verify keys/status, apply selected prepared migration, verify persistence
andappUI, then test RXaudio. TX remainsblocked pending PRO calibration/RF checks.
Battery/VOX/LED/flashlight unmapped. GPSsharing/textinteroperability unfinished.
Cal/ADC evidence research/pro_calibration_and_adc_routines.txt; calibrationbase
C4C0 andC000..C5xx tables. Never apply PLUSFxxxcal. Official Giantec datasheet
research/GT25Q16A_U_DS_V2.2.pdf, selectedtext has06WREN/02PP/20SE/WEL/BUSY.
Original desktopPLUS/base snapshot unchanged (554files verified earlier).
