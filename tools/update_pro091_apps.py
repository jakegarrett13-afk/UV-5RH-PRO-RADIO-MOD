"""Upgrade only SETTINGS for the timing/menu fix; keep all other apps/settings."""
import argparse
import json
import update_pro06_apps as update
from update_pro09_apps import settings_session

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--apply',action='store_true');p.add_argument('--expected-plan-sha256');p.add_argument('--port',default='COM5');args=p.parse_args()
    update.OLD=update.ROOT/'artifacts/radio-0.9-apps';update.OUT=update.ROOT/'artifacts/radio-0.9.1-apps';update.KERNEL=update.ROOT/'artifacts/radio-0.9.1'
    update.PLAN=update.OUT/'update_plan.json';update.JOURNAL=update.OUT/'update_journal.json'
    kernel,new,items=update.assets()
    changed=[i['slot'] for i in items if i['before']['sha256']!=i['after']['sha256']]
    if changed!=[0]:raise ValueError('Only the SETTINGS update was reviewed')
    if not args.apply:update.prepare();return
    if not args.expected_plan_sha256 or update.digest(update.PLAN.read_bytes())!=args.expected_plan_sha256 or not kernel['installed']:raise ValueError('Exact plan and installed0.9.1 required')
    backup=update.OUT/'settings_before_upgrade.bin';current=settings_session(args.port)
    if not backup.exists():backup.write_bytes(current)
    original=backup.read_bytes();inhibited=bytearray(original);inhibited[3]=1;inhibited=bytes(inhibited)
    if current not in (original,inhibited):raise RuntimeError('Settings changed since upgrade began')
    try:
        settings_session(args.port,inhibited)
        update.apply(args.expected_plan_sha256,args.port)
        new['installed']=True;new['installation_verification']='SETTINGS updated and all9 slots independently read back; other8 packages retained unchanged'
        (update.OUT/'manifest.json').write_text(json.dumps(new,indent=2)+'\n')
    finally:settings_session(args.port,original)

if __name__=='__main__':main()
