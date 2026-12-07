"""Save only the tagged device ID in the existing168-byte settings record."""
import argparse
import json
from pathlib import Path
import serial
from commission_pro import Writer,digest
from verify_pro_ptt_calibration import connect_diagnostic
from general_tx_check import parse_info

def patched_settings(before,name):
    encoded=name.encode('ascii')
    if len(before)!=168 or len(encoded)>12 or any(not 0x21<=b<=0x7e for b in encoded):
        raise ValueError('Device ID must be0..12 printable characters without spaces')
    after=bytearray(before);after[40:56]=b'ID\x01'+bytes([len(encoded)])+encoded.ljust(12,b'\0')
    return bytes(after)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--name',required=True);p.add_argument('--port',default='COM5');args=p.parse_args()
    out=Path(__file__).resolve().parent.parent/'artifacts/radio-0.9';report={'success':False,'requested_id':args.name}
    try:
        with serial.Serial(args.port,115200,timeout=3,write_timeout=5) as port:
            w=Writer(port);connect_diagnostic(w)
            try:
                info=parse_info(w.request(0x54))
                if info['active'] or info['raw_ptt'] or info['qualified_ptt']:raise RuntimeError('Expected idle radio')
                before=w.request(0x52,0x9000);after=patched_settings(before,args.name)
                backup=out/'settings_before_device_id.bin'
                if not backup.exists():backup.write_bytes(before)
                report.update(before_sha256=digest(before),after_sha256=digest(after),changed_byte_indices=[i for i,(a,b) in enumerate(zip(before,after)) if a!=b])
                if before!=after:
                    if w.mutate(0x57,0x9000,after)!=b'':raise RuntimeError('Unexpected write acknowledgment')
                if w.request(0x52,0x9000)!=after:raise RuntimeError('Settings readback differs')
                (out/'settings_after_device_id.bin').write_bytes(after);report.update(success=True,all_other_settings_unchanged=True)
            finally:w.request(0x45)
    finally:(out/'device_id_report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))

if __name__=='__main__':main()
