"""Read-only offline comparison with the published stock PRO voltage routine."""
import json
import struct
from pathlib import Path
from emulate_pro_calibration import Stock


def main():
    stock = Stock()
    samples = []
    for raw in range(4096):
        stock.cpu.mem_write(0x20000056, struct.pack('<H', raw))
        actual = stock.run(0x08008380, [])
        expected = 58 + max(0, raw - 1552) // 26
        if expected > 82:
            expected = 84
        if actual != expected:
            raise RuntimeError(f'Conversion differs at raw{raw}: stock{actual}, port{expected}')
        if raw in (1552,1608,1840,1968,2068,2070,2153,2201,2202,4095):
            samples.append({'raw':raw,'voltage_cv':actual*10})
    report = {'success':True,'stock_package_sha256':stock.package_sha,
              'routine':'0x08008380','voltage_display_caller':'0x08014fc4',
              'input_ram':'0x20000056','raw_values_compared':4096,
              'resolution_cv':10,'scope':'Published stock code emulation; no physical meter measurement',
              'samples':samples}
    (Path(__file__).resolve().parent.parent/'research/pro_voltage_emulation.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))


if __name__=='__main__':
    main()
