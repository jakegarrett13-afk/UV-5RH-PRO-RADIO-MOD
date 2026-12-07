"""Change only the active test VFO's power through the existing CPS API."""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import serial
import pro_readback as pro
from low_ptt_check import parse_info, POWER_NAMES
from verify_pro_ptt_calibration import connect_diagnostic

RAW_POWER={"low":1,"medium":2,"high":0}

def patched_vfo(before,side,power):
    if len(before)!=64 or side not in (0,1) or power not in RAW_POWER:
        raise ValueError("Unexpected VFO record or power")
    base=side*32
    digits=before[base:base+8]
    if any(d>9 for d in digits): raise ValueError("Invalid VFO frequency digits")
    hz=int(''.join(str(d) for d in digits))*10
    if hz!=462650000 or before[base+14]>>5 or before[base+16] not in (0,1,2):
        raise ValueError("Only the reviewed simplex462.650 test VFO is supported")
    after=bytearray(before); after[base+16]=RAW_POWER[power]
    return bytes(after)

class PowerWriter(pro.Reader):
    def write_vfo(self,data):
        if len(data)!=64: raise ValueError("Only a complete64-byte VFO record is supported")
        body=struct.pack(">BHH",0x57,0x8000,len(data))+data
        self.port.write(b"\xa6"+body+struct.pack(">H",pro.crc16(body)))
        if pro.response(self.port,0x57,0x8000)!=b"":
            raise RuntimeError("Unexpected VFO write acknowledgment")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--power",choices=POWER_NAMES,required=True)
    parser.add_argument("--port",default="COM5")
    args=parser.parse_args()
    out=Path(__file__).resolve().parent.parent/'artifacts/radio-0.8'
    report={"success":False,"requested_power":args.power,"pc_keys_transmitter":False}
    try:
        with serial.Serial(args.port,115200,timeout=3,write_timeout=5) as port:
            writer=PowerWriter(port); connect_diagnostic(writer)
            try:
                info=parse_info(writer.request(0x54))
                if (info['version']!=3 or info['active'] or info['raw_ptt'] or info['qualified_ptt']
                        or not info['normal_ptt_available'] or info['channel_mode']
                        or info['selected_tx_frequency_hz']!=462650000):
                    raise RuntimeError("Expected idle0.8 test VFO; no write sent")
                before=writer.request(0x52,0x8000)
                settings=writer.request(0x52,0x9000)
                after=patched_vfo(before,info['master_side'],args.power)
                if before[info['master_side']*32+16]!=RAW_POWER[info['selected_power']]:
                    raise RuntimeError("Live and saved VFO powers differ; no write sent")
                (out/f'vfo_before_{args.power}.bin').write_bytes(before)
                (out/f'settings_before_{args.power}.bin').write_bytes(settings)
                report.update(master_side=info['master_side'],
                    changed_byte_indices=[i for i,(a,b) in enumerate(zip(before,after)) if a!=b],
                    before_sha256=hashlib.sha256(before).hexdigest(),after_sha256=hashlib.sha256(after).hexdigest())
                if before!=after: writer.write_vfo(after)
                if writer.request(0x52,0x8000)!=after: raise RuntimeError("Full VFO readback differs")
                if writer.request(0x52,0x9000)!=settings: raise RuntimeError("Settings changed")
                (out/f'vfo_after_{args.power}.bin').write_bytes(after)
                report.update(success=True,all_other_vfo_bytes_unchanged=True,settings_unchanged=True)
            finally: writer.request(0x45)
    finally:
        (out/f'power_setting_{args.power}_report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))

if __name__=='__main__': main()
