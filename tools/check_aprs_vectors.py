"""Decode production encoder vectors with Dire Wolf; no serial access or RF.

Run the Rust aprs_vector example first. This renders ideal Bell 202 audio,
not a recording of the radio; a pass is not hardware interoperability proof.
"""
import argparse
import json
import math
from pathlib import Path
import struct
import subprocess
import wave

ROOT = Path(__file__).resolve().parent.parent


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--out', type=Path, default=ROOT/'artifacts/radio-0.14/aprs_vectors')
    p.add_argument('--decoder', type=Path, default=ROOT/'.tools/direwolf-1.8.1/atest.exe')
    args = p.parse_args()
    reports = []
    for index in range(8):
        path = index % 4
        prefix = 'path' if index < 4 else 'callpath'
        tones_file = args.out/f'{prefix}{path}.tones'
        tones = tones_file.read_bytes()
        if not tones or any(t > 1 for t in tones):
            raise ValueError('Expected production NRZI mark/space symbols')
        samples = [0]*4800
        phase = 0.0
        for mark in tones:
            step = 2*math.pi*(1200 if mark else 2200)/48000
            for _ in range(40):
                samples.append(round(12000*math.sin(phase)))
                phase = (phase+step) % (2*math.pi)
        samples += [0]*4800
        wav = tones_file.with_suffix('.wav')
        with wave.open(str(wav), 'wb') as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(48000)
            f.writeframes(struct.pack('<'+'h'*len(samples), *samples))
        r = subprocess.run([str(args.decoder.resolve()), '-B', '1200', str(wav.resolve())],
                           capture_output=True, text=True, encoding='utf-8', errors='replace')
        output = r.stdout+r.stderr
        tones_file.with_suffix('.decode.txt').write_text(output, encoding='utf-8')
        expected_path = ('', ',WIDE1-1', ',WIDE2-1', ',WIDE1-1,WIDE2-1')[path]
        source = 'UV5RH-1' if index < 4 else 'K7ABC-7'
        comment = '' if index < 4 else ' ID:UV5RH-1'
        expected = f'{source}>APZUVR{expected_path}:!4903.50N/07201.75W[123/010/A=000100 UV-5RH PRO{comment}'
        success = r.returncode == 0 and expected in output and '1 packets decoded' in output
        reports.append({'vector': tones_file.name, 'success': success, 'symbols': len(tones),
                        'exit_code': r.returncode, 'expected_packet': expected, 'output': output})
        print(f'{tones_file.name}: {"PASS" if success else "FAIL"}')
    report = {'success': all(r['success'] for r in reports), 'decoder': str(args.decoder),
              'synthetic_audio_only': True, 'physical_radio_tested': False, 'vectors': reports}
    (args.out/'direwolf_report.json').write_text(json.dumps(report, indent=2)+'\n', encoding='utf-8')
    if not report['success']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
