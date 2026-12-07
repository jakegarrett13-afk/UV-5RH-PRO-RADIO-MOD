"""Offline Cortex-M3 emulation of published PRO calibration routines.

No serial I/O or peripheral mappings. Only bounded reads of the saved factory
calibration and captured RF-register writes are intercepted. The published
v1_0_92 executable is reference evidence, not a recovery image for this unit.
"""
import hashlib
import json
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / ".tools/python"))
from unicorn import Uc, UC_ARCH_ARM, UC_MODE_THUMB, UC_MODE_MCLASS, UC_HOOK_CODE
from unicorn.arm_const import (UC_CPU_ARM_CORTEX_M3, UC_ARM_REG_SP,
                               UC_ARM_REG_LR, UC_ARM_REG_PC, UC_ARM_REG_R0,
                               UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3)
from analyze_firmware import decode_package

PACKAGE = ROOT / "research/Baofeng-5RHPRO-RE/firmware/BF_5RH_501_v1_0_92.dat"
BACKUP = ROOT / "backups/pro-kernel-20261206T042258_325920Z/external_nor.bin"
BACKUP_SHA = "44dc9a135c02a57f025ed1c70b01a15d2aec277fa4a717a8e78b14463b4d9902"
STOP = 0x08000000
REGS = (UC_ARM_REG_R0, UC_ARM_REG_R1, UC_ARM_REG_R2, UC_ARM_REG_R3)


class Stock:
    def __init__(self):
        raw, image = decode_package(PACKAGE)
        self.package_sha = hashlib.sha256(raw).hexdigest()
        self.backup = BACKUP.read_bytes()
        if hashlib.sha256(self.backup).hexdigest() != BACKUP_SHA:
            raise ValueError("Factory backup differs")
        self.cpu = Uc(UC_ARCH_ARM, UC_MODE_THUMB | UC_MODE_MCLASS)
        self.cpu.ctl_set_cpu_model(UC_CPU_ARM_CORTEX_M3)
        self.cpu.mem_map(0x08000000, (len(image) + 0x1fff) & ~0xfff)
        self.cpu.mem_write(0x08001000, image)
        self.cpu.mem_map(0x20000000, 0x10000)
        self.cpu.hook_add(UC_HOOK_CODE, self.hook, begin=STOP, end=STOP)
        self.cpu.hook_add(UC_HOOK_CODE, self.hook, begin=0x0800e180, end=0x0800e180)
        self.cpu.hook_add(UC_HOOK_CODE, self.hook, begin=0x08002378, end=0x08002378)
        self.trace = []
        self.reads = []

    def hook(self, cpu, address, size, context):
        if address == STOP:
            cpu.emu_stop()
            return
        r0, r1, r2 = [cpu.reg_read(r) for r in REGS[:3]]
        if address == 0x0800e180:
            if not 0xc000 <= r0 < r0 + r1 <= 0xc600 or r1 > 48:
                raise RuntimeError(f"Unexpected reference NOR read {r0:#x}+{r1}")
            self.reads.append((r0, r1))
            cpu.mem_write(r2, self.backup[r0:r0 + r1])
        elif address == 0x08002378:
            self.trace.append((r0, r1 & 0xffff))
        else:
            raise RuntimeError("Unexpected hook")
        cpu.reg_write(UC_ARM_REG_PC, cpu.reg_read(UC_ARM_REG_LR))

    def reset(self):
        self.cpu.mem_write(0x20000000, bytes(0x10000))
        self.trace, self.reads = [], []

    def run(self, entry, args):
        for reg, value in zip(REGS, args):
            self.cpu.reg_write(reg, value)
        self.cpu.reg_write(UC_ARM_REG_SP, 0x2000d000)
        self.cpu.reg_write(UC_ARM_REG_LR, STOP | 1)
        self.cpu.emu_start(entry | 1, STOP, count=100000)
        if self.cpu.reg_read(UC_ARM_REG_PC) != STOP:
            raise RuntimeError("Reference routine exceeded instruction budget")
        return self.cpu.reg_read(UC_ARM_REG_R0)

    def targets(self, frequency_hz):
        self.reset()
        self.cpu.mem_write(0x20001b48, struct.pack("<I", frequency_hz // 10))
        self.run(0x08026348, [0])
        return list(self.cpu.mem_read(0x2000007a, 3)), list(self.reads)

    def pa_word(self, target, power, enabled=True):
        self.reset()
        self.cpu.mem_write(0x2000eadb, self.backup[0xc4c3:0xc4c4])
        self.run(0x08005a70, [int(enabled), target, power])
        if len(self.trace) != 1 or self.trace[0][0] != 0x36:
            raise RuntimeError("Unexpected PA reference trace")
        return self.trace[0][1]


if __name__ == "__main__":
    stock = Stock()
    for frequency in (136000000, 150000000, 462725000, 520000000):
        targets, reads = stock.targets(frequency)
        print(json.dumps({"frequency_hz": frequency, "targets_low_mid_high": targets,
                          "nor_reads": reads,
                          "pa_words": [hex(stock.pa_word(t, i)) for i, t in enumerate(targets)]}))
