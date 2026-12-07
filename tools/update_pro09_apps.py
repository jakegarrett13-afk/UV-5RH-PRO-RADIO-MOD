"""Journaled PRO0.9 app ABI upgrade; preserve settings, VFO, quick text and logs."""
import argparse
import json
import serial
import time
import update_pro06_apps as update
from commission_pro import Writer
from general_tx_check import parse_info
from verify_pro_ptt_calibration import connect_diagnostic

def settings_session(port_name,payload=None):
    with serial.Serial(port_name,115200,timeout=5,write_timeout=5) as port:
        w=Writer(port);connect_diagnostic(w)
        try:
            info=parse_info(w.request(0x54))
            if info['active'] or info['raw_ptt'] or info['qualified_ptt']:raise RuntimeError('Expected idle0.9')
            before=w.request(0x52,0x9000)
            if payload is not None:
                if len(payload)!=168:raise ValueError('Expected full settings')
                if w.mutate(0x57,0x9000,payload)!=b'' or w.request(0x52,0x9000)!=payload:raise RuntimeError('Settings write/readback differs')
            return before
        finally:
            w.request(0x45)
            time.sleep(0.5) # Let the restarted main loop initialize before another session.

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--apply',action='store_true');p.add_argument('--expected-plan-sha256');p.add_argument('--port',default='COM5');args=p.parse_args()
    update.OLD=update.ROOT/'artifacts/radio-0.7-apps';update.OUT=update.ROOT/'artifacts/radio-0.9-apps';update.KERNEL=update.ROOT/'artifacts/radio-0.9'
    update.PLAN=update.OUT/'update_plan.json';update.JOURNAL=update.OUT/'update_journal.json'
    if not args.apply:update.prepare();return
    kernel,new,items=update.assets()
    if not args.expected_plan_sha256 or update.digest(update.PLAN.read_bytes())!=args.expected_plan_sha256 or not kernel['installed']:raise ValueError('Exact reviewed plan and installed0.9 required')
    backup=update.OUT/'settings_before_upgrade.bin';current=settings_session(args.port)
    if not backup.exists():backup.write_bytes(current)
    original=backup.read_bytes();inhibited=bytearray(original);inhibited[3]=1;inhibited=bytes(inhibited)
    if current not in (original,inhibited):raise RuntimeError('Settings changed since this upgrade started')
    try:
        settings_session(args.port,inhibited)
        update.apply(args.expected_plan_sha256,args.port)
        new['installed']=True;new['installation_verification']='All nine app slots independently read back in full; channels/settings/factory calibration unchanged'
        (update.OUT/'manifest.json').write_text(json.dumps(new,indent=2)+'\n')
    finally:settings_session(args.port,original)

if __name__=='__main__':main()
