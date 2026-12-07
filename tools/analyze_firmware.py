"""Offline Thumb control-flow analysis of published PRO .dat packages.

Never opens a serial port. Results are candidates, not a board identification.
Dependency: capstone. Payload decoding follows the public-domain fwtool.py in
kholdfuzion/Baofeng-5RHPRO-RE. No downloaded executable is run.
"""
import argparse
from collections import defaultdict, deque
import hashlib
import json
from pathlib import Path
import struct

from capstone import Cs, CS_ARCH_ARM, CS_MODE_LITTLE_ENDIAN, CS_MODE_THUMB
from capstone.arm import ARM_OP_IMM, ARM_OP_MEM, ARM_OP_REG, ARM_REG_PC

BASE = 0x08001000


def decode_package(path):
    raw = path.read_bytes()
    if len(raw) < 88 or raw[:7] != b"BaoFeng" or raw[16:22] != b"BF_5RH":
        raise ValueError("Not a known PRO container")
    size = struct.unpack_from(">I", raw, 64)[0]
    if size != len(raw) - 80:
        raise ValueError("Package length does not match header")
    payload = bytes(x ^ 0xC8 for x in raw[80:])
    stack, reset = struct.unpack_from("<II", payload)
    if not 0x20000000 < stack < 0x20080000 or not reset & 1:
        raise ValueError("Implausible application vectors after decoding")
    return raw, payload


class Analysis:
    def __init__(self, payload):
        self.data = payload
        self.cs = Cs(CS_ARCH_ARM, CS_MODE_THUMB | CS_MODE_LITTLE_ENDIAN)
        self.cs.detail = True
        self.functions = {}
        self.vector_handlers = []
        self.cache = {}

    def in_image(self, addr):
        return BASE <= addr < BASE + len(self.data) - 1 and addr % 2 == 0

    def instruction(self, addr):
        if addr not in self.cache:
            offset = addr - BASE
            self.cache[addr] = next(self.cs.disasm(self.data[offset:offset + 4], addr, count=1), None)
        return self.cache[addr]

    def walk(self, start):
        pending = [start]
        seen = set()
        calls = set()
        rows = []
        literals = set()
        incomplete = False
        while pending:
            addr = pending.pop()
            registers = {}
            while self.in_image(addr) and addr not in seen:
                if len(seen) >= 6000:
                    incomplete = True
                    break
                seen.add(addr)
                ins = self.instruction(addr)
                if ins is None:
                    incomplete = True
                    break
                row = {"address": addr, "mnemonic": ins.mnemonic, "operands": ins.op_str}
                for op in ins.operands:
                    if op.type == ARM_OP_MEM and op.mem.base == ARM_REG_PC:
                        lit_addr = ((addr + 4) & ~3) + op.mem.disp
                        off = lit_addr - BASE
                        if 0 <= off <= len(self.data) - 4:
                            val = struct.unpack_from("<I", self.data, off)[0]
                            row["literal"] = val
                            literals.add(val)
                rows.append(row)
                mnemonic = ins.mnemonic.removesuffix(".w").removesuffix(".n")
                target = ins.operands[-1].imm if ins.operands and ins.operands[-1].type == ARM_OP_IMM else None
                if mnemonic in ("bx", "blx") and ins.operands and ins.operands[0].type == ARM_OP_REG:
                    target = registers.get(ins.operands[0].reg)
                if mnemonic in ("bl", "blx"):
                    if target is not None and self.in_image(target & ~1):
                        calls.add(target & ~1)
                elif mnemonic == "b" or mnemonic == "bx" or (mnemonic == "ldr" and ins.op_str.startswith("pc,")):
                    if mnemonic == "ldr":
                        target = row.get("literal")
                    if target is not None and self.in_image(target & ~1):
                        # Tail calls are separate routines, rather than merging
                        # their whole call graphs into the current function.
                        calls.add(target & ~1)
                    break
                elif (mnemonic.startswith("b") and mnemonic not in ("bic", "bics", "bfi", "bfc", "bkpt", "bx")) or mnemonic in ("cbz", "cbnz"):
                    if target is not None and self.in_image(target & ~1):
                        pending.append(target & ~1)
                if mnemonic == "bx" or (mnemonic in ("pop", "ldmia", "ldmdb") and "pc" in ins.op_str) or (mnemonic == "ldr" and ins.op_str.startswith("pc,")):
                    break
                if mnemonic in ("tbb", "tbh"):
                    incomplete = True
                    break
                # Resolve simple literal-loaded startup trampolines. Do not
                # carry guessed values through conditional blocks or calls.
                assignment = None
                if ins.operands and ins.operands[0].type == ARM_OP_REG:
                    dest = ins.operands[0].reg
                    if mnemonic == "ldr" and "literal" in row:
                        assignment = (dest, row["literal"])
                    elif mnemonic in ("mov", "movs", "movw") and len(ins.operands) == 2:
                        src = ins.operands[1]
                        if src.type == ARM_OP_IMM:
                            assignment = (dest, src.imm)
                        elif src.type == ARM_OP_REG and src.reg in registers:
                            assignment = (dest, registers[src.reg])
                for reg in ins.regs_access()[1]:
                    registers.pop(reg, None)
                if mnemonic in ("bl", "blx"):
                    registers.clear()
                elif assignment:
                    registers[assignment[0]] = assignment[1]
                addr += ins.size
        return {"start": start, "calls": sorted(calls), "literals": sorted(literals),
                "instructions": sorted(rows, key=lambda r: r["address"]),
                "unresolved_control_flow": incomplete}

    def run(self):
        # Only candidate pointers in the vector table, not arbitrary data.
        for index in range(1, min(76, len(self.data) // 4)):
            raw = struct.unpack_from("<I", self.data, index * 4)[0]
            if raw & 1 and self.in_image(raw & ~1):
                self.vector_handlers.append({"index": index, "handler": raw & ~1})
        pending = deque(v["handler"] for v in self.vector_handlers)
        while pending:
            start = pending.popleft()
            if start in self.functions:
                continue
            fn = self.walk(start)
            self.functions[start] = fn
            pending.extend(x for x in fn["calls"] if x not in self.functions)


def write_analysis(path, output):
    raw, payload = decode_package(path)
    analysis = Analysis(payload)
    analysis.run()
    output.mkdir(parents=True, exist_ok=True)
    callers = defaultdict(list)
    for start, fn in analysis.functions.items():
        for target in fn["calls"]:
            callers[target].append(start)
    report = {
        "input": str(path), "sha256": hashlib.sha256(raw).hexdigest(),
        "candidate_base": BASE, "stack": struct.unpack_from("<I", payload)[0],
        "warning": "Published package only; not verified against connected v1_0_09 hardware. Computed branches may be unresolved.",
        "vectors": analysis.vector_handlers,
        "functions": [{**fn, "callers": callers[start]} for start, fn in sorted(analysis.functions.items())],
    }
    (output / "analysis.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    # Compact index for adaptive inspection of GPIO / UART / NMEA candidates.
    lines = [report["warning"]]
    for fn in report["functions"]:
        interesting = [x for x in fn["literals"] if 0x40000000 <= x < 0x40030000]
        baud = any("#0x2580" in row["operands"] for row in fn["instructions"])
        if interesting or baud:
            lines.append(f"0x{fn['start']:08x} literals={','.join(hex(x) for x in interesting)} baud9600={baud} callers={','.join(hex(x) for x in fn['callers'])}")
    (output / "peripheral_index.txt").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{path.name}: {len(report['functions'])} routine candidates -> {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    write_analysis(args.package, args.output)
