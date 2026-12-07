"""Change only the existing TAIL setting through the normal CPS settings API."""
import argparse
import json
from pathlib import Path
import serial
from commission_pro import Writer,digest
from verify_pro_ptt_calibration import connect_diagnostic

def patched_settings(before,enabled):
    if len(before)!=168 or before[1] not in (0,1) or enabled not in (0,1):
        raise ValueError("Unexpected canonical PRO settings")
    after=bytearray(before)
    after[1]=enabled
    return bytes(after)

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--enabled",choices=("on","off"),required=True)
    parser.add_argument("--port",default="COM5")
    parser.add_argument("--kernel",choices=("radio-0.7.1","radio-0.7.2","radio-0.8"),default="radio-0.8")
    args=parser.parse_args()
    root=Path(__file__).resolve().parent.parent
    out=root/"artifacts"/args.kernel
    report={"success":False,"port":args.port,"setting":"TAIL","requested":args.enabled}
    try:
        with serial.Serial(args.port,115200,timeout=3,write_timeout=5) as port:
            writer=Writer(port)
            connect_diagnostic(writer)
            try:
                info=writer.request(0x54)
                tail=writer.request(0x54,2)
                if (len(info)!=(44 if args.kernel=="radio-0.8" else 36) or info[:4]!=b"TXN1" or info[13] or info[28] or info[29]
                        or len(tail)!=32 or tail[:4]!=b"TAL1"
                        or tail[4]!=(1 if args.kernel=="radio-0.7.1" else 2)):
                    raise RuntimeError("Expected idle PRO release-tail build; no write sent")
                before=writer.request(0x52,0x9000)
                after=patched_settings(before,int(args.enabled=="on"))
                (out/f"settings_before_tail_{args.enabled}.bin").write_bytes(before)
                report["before_sha256"]=digest(before)
                report["after_sha256"]=digest(after)
                report["changed_byte_indices"]=[i for i,(a,b) in enumerate(zip(before,after)) if a!=b]
                if before!=after:
                    if writer.mutate(0x57,0x9000,after)!=b"": raise RuntimeError("Unexpected settings write acknowledgment")
                readback=writer.request(0x52,0x9000)
                if readback!=after: raise RuntimeError("Full settings readback differs")
                (out/f"settings_after_tail_{args.enabled}.bin").write_bytes(readback)
                report["all_other_settings_unchanged"]=True
                report["success"]=True
            finally:
                writer.request(0x45)
    finally:
        (out/f"tail_setting_{args.enabled}_report.json").write_text(json.dumps(report,indent=2)+"\n")
    print(json.dumps(report,indent=2))

if __name__=="__main__": main()
