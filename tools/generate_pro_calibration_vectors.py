"""Generate independent golden vectors by emulating published stock code."""
import hashlib
import json
from pathlib import Path

from emulate_pro_calibration import Stock, BACKUP_SHA

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "firmware-pro/hardware-core/tests"


def main():
    stock = Stock()
    frequencies = set()
    for low, high in ((136, 174), (200, 260), (350, 399), (400, 520)):
        for mhz in range(low, high + 1):
            for offset in (-1, 0, 1, 123450, 500000, 999990):
                hz = mhz * 1000000 + offset
                if low * 1000000 <= hz <= high * 1000000:
                    frequencies.add(hz)
    frequencies.update((150000000, 462725000))
    lines = ["# hz low mid high low_word mid_word high_word"]
    read_addresses = set()
    for hz in sorted(frequencies):
        targets, reads = stock.targets(hz)
        words = [stock.pa_word(target, level) for level, target in enumerate(targets)]
        lines.append("\t".join(str(x) for x in (hz, *targets, *words)))
        read_addresses.update(address for address, size in reads)
    OUT.mkdir(parents=True, exist_ok=True)
    fixture = stock.backup[0xc000:0xc0e8]
    (OUT / "pro_pa_factory.bin").write_bytes(fixture)
    vectors = ("\n".join(lines) + "\n").encode()
    (OUT / "stock_pa_vectors.tsv").write_bytes(vectors)
    report = {"generated_by": "Unicorn2.1.4 Cortex-M3 reference execution; no serial I/O",
              "published_package_sha256": stock.package_sha, "original_nor_sha256": BACKUP_SHA,
              "calibration_routine": "0x08026348", "pa_word_routine": "0x08005a70",
              "frequency_cases": len(frequencies), "power_cases": len(frequencies) * 3,
              "calibration_read_addresses": sorted(read_addresses),
              "factory_fixture_sha256": hashlib.sha256(fixture).hexdigest(),
              "vectors_sha256": hashlib.sha256(vectors).hexdigest(),
              "hardware_rf_output_measured": False}
    (ROOT / "research/pro_stock_pa_emulation.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
