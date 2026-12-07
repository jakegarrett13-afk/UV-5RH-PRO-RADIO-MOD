"""Fit the original Reaper artwork to the radio without cropping or stretching."""
from pathlib import Path
import hashlib
import json
import struct
from PIL import Image,ImageOps

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT/'artifacts/radio-0.11'


def main():
    OUT.mkdir(parents=True,exist_ok=True)
    source=ROOT/'Reaper.png'
    fitted=ImageOps.contain(Image.open(source).convert('RGB'),(160,128),Image.Resampling.LANCZOS)
    canvas=Image.new('RGB',(160,128),'black')
    canvas.paste(fitted,((160-fitted.width)//2,(128-fitted.height)//2))
    raw=b''.join(struct.pack('<H',(r>>3)<<11|(g>>2)<<5|b>>3) for r,g,b in canvas.get_flattened_data())
    assert len(raw)==40960
    (OUT/'reaper.rgb565').write_bytes(raw)
    canvas.save(OUT/'reaper_lcd.png')
    canvas.resize((640,512),Image.Resampling.NEAREST).save(OUT/'reaper_preview.png')
    report={'source':'Reaper.png','source_sha256':hashlib.sha256(source.read_bytes()).hexdigest(),
            'raw_file':'reaper.rgb565','raw_sha256':hashlib.sha256(raw).hexdigest(),
            'bytes':len(raw),'size':[160,128],'fit':'contain on black, complete artwork',
            'accent_rgb565':'0xfc00','accent_rgb':'#ff8000',
            'logical_start':'0xc0000','physical_start':'0x1e8000','physical_end':'0x1f2000'}
    (OUT/'artwork_manifest.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))


if __name__=='__main__':main()
