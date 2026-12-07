"""Back up and provision a fresh matching PRO using that unit's own factory data.

No stock calibration is copied between radios. The full backup and prepared
plan bind every write; already-commissioned devices are refused.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import struct
import time
import zlib

ROOT = Path(__file__).resolve().parent.parent
CAPACITY = 0x200000
CUSTOM_START, CUSTOM_END = 0x190000, 0x1fe000
DEFAULT_DEVICE_ID = 'UV-5RH'  # TEXT signature/device ID for newly commissioned radios


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unit_folder(name):
    if not re.fullmatch(r'[A-Za-z0-9_-]+', name):
        raise ValueError('Use a simple unit name')
    p = ROOT/'radios'/name
    p.mkdir(parents=True, exist_ok=True)
    return p


def validate_status(s):
    if (s.get('jedec_id') != 'c46015' or s.get('cpuid') != '0x412fc230'
            or s.get('rf_chip_id') != '0x4829' or s.get('storage_protocol') != 3
            or not s.get('flash_responding') or s.get('flash_capacity') != CAPACITY
            or not s.get('nor_read_only') or not s.get('tx_inhibited')):
        raise ValueError('Expected a matching, uncommissioned, TX-inhibited PRO')


def make_token(backup):
    if len(backup) != CAPACITY:
        raise ValueError('Complete 2 MiB per-unit backup required')
    return b'PRO3-INITIALIZE'+struct.pack('<I', zlib.crc32(backup[:65536]))


def profile_settings(template, tune, device_id=DEFAULT_DEVICE_ID):
    from configure_boot_tune import boot_payload
    from configure_device_id import patched_settings
    # The template's own device ID is never copied: every new radio gets its own.
    desired = bytearray(patched_settings(boot_payload(template, tune, '0.14.2'), device_id))
    # Copy user interface preferences, not saved observer coordinates/band state.
    desired[32:40] = struct.pack('<ii', 0x7fffffff, 0x7fffffff)
    desired[56:66] = bytes(10)
    desired[3] = 0
    inhibited = bytearray(desired)
    inhibited[3] = 1
    return bytes(inhibited), bytes(desired)


def progress(label):
    last = [time.monotonic()]
    def show(done, total):
        if time.monotonic()-last[0] >= 10 or done == total:
            print(f'{label}: {done}/{total} bytes', flush=True)
            last[0] = time.monotonic()
    return show


def capture(args, out):
    import serial
    from pro_readback import Reader
    from verify_pro_ptt_calibration import connect_diagnostic
    if (out/'external_nor.bin').exists():
        raise ValueError('Per-unit backup already exists; preserve it')
    stock = args.stock.read_bytes()
    if len(stock) != 49152:
        raise ValueError('Expected this unit\'s stock configuration backup')
    with serial.Serial(args.port, 115200, timeout=10, write_timeout=5) as port:
        w = Reader(port)
        connect_diagnostic(w)
        try:
            status = w.status()
            validate_status(status)
            if w.read_range(0, 49152) != stock:
                raise ValueError('Physical NOR does not match this unit\'s stock backup')
            data = w.read_range(0, CAPACITY, progress('Backing up new radio'))
            if data[:49152] != stock:
                raise ValueError('Backup prefix differs')
            (out/'external_nor.bin').write_bytes(data)
            report = {'success': True, 'read_only': True, 'status': status,
                      'stock_file': str(args.stock.resolve()), 'stock_sha256': digest(stock),
                      'nor_sha256': digest(data), 'first64k_crc32': hex(zlib.crc32(data[:65536])),
                      'contains_executable_firmware': False}
            (out/'backup_report.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
            print(json.dumps(report, indent=2), flush=True)
        finally:
            w.request(0x45)


def prepare(args, out):
    from commission_pro import channel_record
    backup = (out/'external_nor.bin').read_bytes()
    report = json.loads((out/'backup_report.json').read_text())
    if not report['success'] or digest(backup) != report['nor_sha256']:
        raise ValueError('Verified per-unit backup required')
    make_token(backup)
    kernel = ROOT/'artifacts'/args.kernel
    manifest = json.loads((kernel/'manifest.json').read_text())
    apps_dir = ROOT/'artifacts'/(args.kernel+'-apps')
    apps = json.loads((apps_dir/'manifest.json').read_text())
    if apps['kernel_sha256'] != manifest['binary_sha256']:
        raise ValueError('Apps/kernel mismatch')
    channels = bytearray(b'\xff'*(1016*32))
    active = []
    for i in range(640):
        used = not backup[0x7a20+i//8] & (1 << (i % 8))
        scan = not backup[0x81a0+i//8] & (1 << (i % 8))
        raw = backup[0x80+i*48:0x80+(i+1)*48]
        channels[i*32:(i+1)*32] = channel_record(raw, used, scan)
        if used:
            active.append(i)
    inhibited, desired = profile_settings(args.settings_template.read_bytes(), (kernel/'startup_tune.bin').read_bytes(),
                                          args.device_id)
    logo = ROOT/'artifacts/radio-0.11/reaper.rgb565'
    if len(logo.read_bytes()) != 40960:
        raise ValueError('Wrong Reaper dimensions')
    (out/'channels.bin').write_bytes(channels)
    (out/'settings_inhibited.bin').write_bytes(inhibited)
    (out/'settings_desired.bin').write_bytes(desired)
    items = []
    for app in apps['apps']:
        p = apps_dir/app['file']
        if digest(p.read_bytes()) != app['sha256']:
            raise ValueError('App hash changed')
        items.append({**app, 'path': str(p.relative_to(ROOT))})
    plan = {'unit': args.unit, 'kernel': args.kernel, 'package_sha256': manifest['package_sha256'],
            'backup_sha256': report['nor_sha256'], 'stock_sha256': report['stock_sha256'],
            'channels_sha256': digest(channels), 'active_channels': active,
            'settings_inhibited_sha256': digest(inhibited), 'settings_desired_sha256': digest(desired),
            'logo_path': str(logo.relative_to(ROOT)), 'logo_sha256': digest(logo.read_bytes()),
            'apps': items, 'protected': [[0,CUSTOM_START],[CUSTOM_END,CAPACITY]],
            'calibration_source': 'This unit\'s own unchanged physical factory calibration'}
    p = out/'plan.json'
    p.write_text(json.dumps(plan, indent=2)+'\n', encoding='utf-8')
    print(json.dumps({'plan_sha256': digest(p.read_bytes()), 'active_channels': len(active), 'apps': len(items)}))


def apply(args, out):
    import serial
    from update_pro011_assets import LogoWriter
    from verify_pro_ptt_calibration import connect_diagnostic
    data = (out/'plan.json').read_bytes()
    if not args.expected_plan_sha256 or digest(data) != args.expected_plan_sha256:
        raise ValueError('Exact prepared per-unit plan required')
    plan = json.loads(data)
    backup = (out/'external_nor.bin').read_bytes()
    channels = (out/'channels.bin').read_bytes()
    inhibited = (out/'settings_inhibited.bin').read_bytes()
    desired = (out/'settings_desired.bin').read_bytes()
    logo = (ROOT/plan['logo_path']).read_bytes()
    for value, key in [(backup,'backup_sha256'), (channels,'channels_sha256'),
                       (inhibited,'settings_inhibited_sha256'), (desired,'settings_desired_sha256'), (logo,'logo_sha256')]:
        if digest(value) != plan[key]:
            raise ValueError('Per-unit asset differs: '+key)
    for app in plan['apps']:
        if digest((ROOT/app['path']).read_bytes()) != app['sha256']:
            raise ValueError('App changed')
    result = {'success': False, 'unit': args.unit, 'plan_sha256': args.expected_plan_sha256,
              'pc_keys_transmitter': False, 'factory_calibration_copied_from_another_unit': False}
    try:
        with serial.Serial(args.port, 115200, timeout=15, write_timeout=5) as port:
            w = LogoWriter(port)
            connect_diagnostic(w)
            try:
                validate_status(w.status())
                # Bind the unit by its own configuration/calibration and metadata.
                # The remaining protected region is checked in full after writes.
                if (w.read_range(0,65536) != backup[:65536]
                        or w.read_range(CUSTOM_END,CAPACITY-CUSTOM_END) != backup[CUSTOM_END:]):
                    raise ValueError('Unit identity/calibration differs from its backup; no writes sent')
                w.mutate(0x58, data=make_token(backup))
                for i in plan['active_channels']:
                    w.mutate(0x57,i*32,channels[i*32:(i+1)*32])
                w.mutate(0x57,0x9000,inhibited)
                if w.read_range(CUSTOM_START,32768)[:len(channels)] != channels:
                    raise RuntimeError('Channel readback failed')
                if w.request(0x52,0x9000) != inhibited:
                    raise RuntimeError('Settings readback failed')
                for app in plan['apps']:
                    image=(ROOT/app['path']).read_bytes()
                    padded=image+b'\xff'*(-len(image)%512)
                    w.mutate(0x41,app['slot'])
                    for off in range(0,len(padded),512):
                        w.mutate(0x61,off,padded[off:off+512])
                    actual=w.read_range(0x1a0000+app['slot']*32768,32768)
                    if actual != image+b'\xff'*(32768-len(image)):
                        raise RuntimeError('App full-slot readback failed: '+app['title'])
                    print('Installed/verified '+app['title'],flush=True)
                for off in range(0,40960,512):
                    w.write_logo_chunk(off,logo[off:off+512])
                if w.read_range(0x1e8000,40960) != logo:
                    raise RuntimeError('Reaper readback failed')
                protected = w.read_range(0,CUSTOM_START,progress('Checking original factory data'))
                tail = w.read_range(CUSTOM_END,CAPACITY-CUSTOM_END)
                if protected != backup[:CUSTOM_START] or tail != backup[CUSTOM_END:]:
                    raise RuntimeError('Protected factory data changed; refusing commit')
                result['protected_regions_unchanged'] = True
                w.mutate(0x59,data=b'PRO3-COMMIT')
                if w.read_range(0x19b000,512)[:16] != b'PRO3-STORAGE-v1!':
                    raise RuntimeError('Commit marker readback failed')
                # Enable the normal user TX controls only after full validation.
                w.mutate(0x57,0x9000,desired)
                if w.request(0x52,0x9000) != desired:
                    raise RuntimeError('Final settings readback failed')
                result.update(success=True, active_channels=len(plan['active_channels']), apps_verified=9,
                              full_logo_verified=True, boot_tune_installed=True, current_status=w.status())
            finally:
                w.request(0x45)
    finally:
        (out/'commission_report.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result,indent=2),flush=True)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('action',choices=('backup','prepare','apply'))
    p.add_argument('--unit',required=True)
    p.add_argument('--port',default='COM5')
    p.add_argument('--kernel',default='radio-0.14.2')
    p.add_argument('--stock',type=Path)
    p.add_argument('--settings-template',type=Path,default=ROOT/'artifacts/radio-0.14.1/settings_after_startup_tune.bin')
    p.add_argument('--expected-plan-sha256')
    p.add_argument('--device-id',default=DEFAULT_DEVICE_ID,
                   help=f'TEXT signature/device ID for this radio, up to 12 characters (default {DEFAULT_DEVICE_ID})')
    args=p.parse_args()
    out=unit_folder(args.unit)
    if args.action=='backup':
        if not args.stock: p.error('--stock is required for backup')
        capture(args,out)
    elif args.action=='prepare': prepare(args,out)
    else: apply(args,out)


if __name__=='__main__': main()
