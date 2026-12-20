"""Install only the supplied startup notes and boot controls; never key RF.

Reads current settings in the same session as the bounded write, preserves all
other fields, verifies readback, and ends CPS (restarting with the new jingle).
"""
import argparse
import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def boot_payload(settings, tune, version='0.14.1'):
    if len(settings) != 168 or len(tune) != 96:
        raise ValueError('Expected 168-byte settings and 96-byte melody')
    if version == '0.14':
        phrase, units = (29,34,34,29,34,34,29,34,30,34)*2, 3
    elif version in ('0.14.1','0.14.2','0.14.3','0.14.4','0.14.5','0.14.6'):
        phrase, units = (41,34,34,41,34,34,41,34,42,34), 8
    else:
        raise ValueError('No approved startup melody for this build')
    expected = bytes(v for note in phrase for v in (note, units)) + bytes(96-2*len(phrase))
    if tune != expected:
        raise ValueError('Melody differs from the owner-supplied sequence')
    result = bytearray(settings)
    result[30] = 2  # Reaper logo startup.
    result[31] = 1  # Existing BOOTSND control remains available to disable it.
    result[72:168] = tune
    return bytes(result)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--kernel', default='radio-0.14.1')
    p.add_argument('--port', default='COM5')
    p.add_argument('--apply', action='store_true')
    args = p.parse_args()
    out = ROOT/'artifacts'/args.kernel
    manifest = json.loads((out/'manifest.json').read_text(encoding='utf-8'))
    tune = (out/'startup_tune.bin').read_bytes()
    if hashlib.sha256(tune).hexdigest() != manifest['startup_tune']['sha256']:
        raise ValueError('Startup tune differs from built artifact')
    boot_payload(bytes(168), tune, manifest['version'])  # Validate before opening COM.
    if not args.apply:
        print(json.dumps({'prepared_only': True, 'tune': manifest['startup_tune'],
                          'port': args.port, 'kernel': args.kernel}))
        return
    if not manifest['installed']:
        raise ValueError('Install the matching kernel before applying its startup tune')
    import serial
    from commission_pro import Writer
    from general_tx_check import parse_info
    from verify_pro_ptt_calibration import connect_diagnostic
    report = {'success': False, 'pc_keys_transmitter': False, 'kernel': args.kernel}
    try:
        with serial.Serial(args.port, 115200, timeout=5, write_timeout=5) as port:
            w = Writer(port)
            connect_diagnostic(w)
            try:
                state = parse_info(w.request(0x54))
                if state['active'] or state['raw_ptt'] or state['qualified_ptt']:
                    raise ValueError('Release PTT before configuring startup sound')
                aprs = w.request(0x4b, 7)
                if len(aprs) != 64 or aprs[:8] != b'APR1APR2':
                    raise ValueError('Expected the 0.14 callsign kernel')
                before = w.request(0x52, 0x9000)
                desired = boot_payload(before, tune, manifest['version'])
                backup = out/'settings_before_startup_tune.bin'
                if not backup.exists():
                    backup.write_bytes(before)
                (out/'settings_startup_tune_session_before.bin').write_bytes(before)
                if desired != before:
                    w.mutate(0x57, 0x9000, desired)
                actual = w.request(0x52, 0x9000)
                if actual != desired:
                    raise RuntimeError('Startup settings readback differs')
                (out/'settings_after_startup_tune.bin').write_bytes(actual)
                report.update(success=True, changed_bytes=[i for i in range(168) if before[i] != actual[i]],
                              readback_verified=True, tune_sha256=hashlib.sha256(tune).hexdigest())
            finally:
                w.request(0x45)
    finally:
        (out/'boot_tune_install_report.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(report, indent=2))


if __name__ == '__main__':
    main()
