"""Install reviewed orange app packages and Reaper logo in custom storage only."""
import argparse
import json
import struct
from pathlib import Path
import serial
import update_pro06_apps as update
from update_pro09_apps import settings_session
from verify_pro_ptt_calibration import connect_diagnostic
from general_tx_check import parse_info
from commission_pro import Writer,digest
import pro_readback as pro

ROOT=Path(__file__).resolve().parent.parent
OUT=ROOT/'artifacts/radio-0.11'
PLAN=OUT/'reaper_update_plan.json'


class LogoWriter(Writer):
    def write_logo_chunk(self,offset,data):
        if offset%512 or len(data)!=512 or not 0<=offset<=40960-512:
            raise ValueError('Logo write outside the40KiB image')
        body=struct.pack('>BHH',0x6c,offset,512)+data
        self.port.write(b'\xa6'+body+struct.pack('>H',pro.crc16(body)))
        if pro.response(self.port,0x6c,offset)!=b'':
            raise RuntimeError('Unexpected logo write acknowledgement')


def assets():
    update.OLD=ROOT/'artifacts/radio-0.10.1-apps'
    update.OUT=ROOT/'artifacts/radio-0.11-apps'
    update.KERNEL=OUT
    update.PLAN=update.OUT/'update_plan.json'
    update.JOURNAL=update.OUT/'update_journal.json'
    kernel,new,items=update.assets()
    changed=[i['slot'] for i in items if i['before']['sha256']!=i['after']['sha256']]
    if changed!=[3,4,5,6,7,8]:raise ValueError('Unexpected app changes')
    art=json.loads((OUT/'artwork_manifest.json').read_text())
    logo=(OUT/art['raw_file']).read_bytes()
    if (len(logo)!=40960 or digest(logo)!=art['raw_sha256']
            or digest((ROOT/art['source']).read_bytes())!=art['source_sha256']):
        raise ValueError('Artwork differs from the prepared image')
    return kernel,new,logo,art


def install_logo(port_name,logo):
    report={'success':False,'physical_start':'0x1e8000','bytes':len(logo)}
    try:
        with serial.Serial(port_name,115200,timeout=15,write_timeout=5) as port:
            w=LogoWriter(port);connect_diagnostic(w)
            try:
                info=parse_info(w.request(0x54));settings=w.request(0x52,0x9000)
                status=w.status()
                if (info['active'] or info['raw_ptt'] or info['qualified_ptt'] or settings[3]!=1
                        or status['jedec_id']!='c46015' or status['nor_read_only']):
                    raise RuntimeError('Expected idle TX-inhibited PRO with writable custom storage')
                before=w.read_range(0x1e8000,40960)
                backup=OUT/'logo_before_reaper.bin'
                if not backup.exists():backup.write_bytes(before)
                guards=[(0xc000,16384),(0x1e7000,4096),(0x1f2000,4096)]
                saved=[w.read_range(a,n) for a,n in guards]
                report['before_sha256']=digest(before)
                if before!=logo:
                    for offset in range(0,len(logo),512):
                        w.write_logo_chunk(offset,logo[offset:offset+512])
                        if offset%8192==0:print(f'Reaper image {offset//512+1}/80 chunks',flush=True)
                actual=w.read_range(0x1e8000,40960)
                if actual!=logo:raise RuntimeError('Full image readback differs')
                if w.request(0x52,0x9000)!=settings:raise RuntimeError('Settings changed during image upload')
                if any(w.read_range(a,n)!=b for (a,n),b in zip(guards,saved)):
                    raise RuntimeError('Factory calibration or neighboring app/data changed')
                report.update(success=True,readback_sha256=digest(actual),settings_and_guards_unchanged=True)
            finally:w.request(0x45)
    finally:(OUT/'logo_install_report.json').write_text(json.dumps(report,indent=2)+'\n')


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--apply',action='store_true');p.add_argument('--expected-plan-sha256')
    p.add_argument('--port',default='COM5');args=p.parse_args()
    kernel,new,logo,art=assets()
    if not args.apply:
        update.prepare()
        plan={'kernel_package_sha256':kernel['package_sha256'],
              'app_plan_sha256':digest(update.PLAN.read_bytes()),'artwork':art,
              'writes':'Reviewed app slots and40KiB custom logo; enable logo boot mode2, preserve all other settings; temporarily inhibit TX'}
        PLAN.write_text(json.dumps(plan,indent=2)+'\n')
        print(json.dumps({'reaper_plan_sha256':digest(PLAN.read_bytes()),'prepared_only':True}))
        return
    plan=json.loads(PLAN.read_text())
    if (not args.expected_plan_sha256 or digest(PLAN.read_bytes())!=args.expected_plan_sha256
            or not kernel['installed'] or plan['kernel_package_sha256']!=kernel['package_sha256']
            or plan['artwork']!=art or plan['app_plan_sha256']!=digest(update.PLAN.read_bytes())):
        raise ValueError('Exact reviewed plan and installed0.11 required')
    current=settings_session(args.port);backup=OUT/'settings_before_artwork.bin'
    if not backup.exists():backup.write_bytes(current)
    original=backup.read_bytes();inhibited=bytearray(original);inhibited[3]=1;inhibited=bytes(inhibited)
    desired=bytearray(original);desired[30]=2;desired=bytes(desired)
    if current not in (original,inhibited,desired):raise RuntimeError('Settings changed since this update began')
    completed=False
    try:
        settings_session(args.port,inhibited)
        update.apply(plan['app_plan_sha256'],args.port)
        install_logo(args.port,logo)
        completed=True
    finally:settings_session(args.port,desired if completed else original)
    (OUT/'settings_after_artwork.bin').write_bytes(desired)
    (OUT/'settings_artwork_report.json').write_text(json.dumps({'success':True,'boot_mode':2,
        'changed_byte_indices':[i for i,(a,b) in enumerate(zip(original,desired)) if a!=b],
        'all_other_settings_preserved':True},indent=2)+'\n')
    new['installed']=True
    new['installation_verification']='Six orange app packages updated, all9 slots independently read back; Reaper full40KiB readback verified; logo boot enabled and all other settings restored'
    (update.OUT/'manifest.json').write_text(json.dumps(new,indent=2)+'\n')
    print('Reaper artwork and orange apps complete; logo boot enabled, other settings preserved',flush=True)


if __name__=='__main__':main()
