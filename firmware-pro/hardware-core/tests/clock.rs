use pro_hardware_core::clock::*;
use std::collections::BTreeMap;

struct Mock {
    regs: BTreeMap<usize, u32>,
    writes: Vec<(usize, u32)>,
    calls: Vec<(u8,u32)>,
    fail: u32,
}
impl Mock {
    fn new(revision: u8, fail: u32) -> Self {
        Self { regs: [(RCC,3), (CHIP_ID,(revision as u32)<<24),
            (ROM_TABLE,0x1fffd101), (SYS+0x18,0x12345678)].into(),
            writes: Vec::new(), calls: Vec::new(), fail }
    }
}
impl ClockIo for Mock {
    fn read(&mut self, address: usize) -> u32 { *self.regs.get(&address).unwrap_or(&0) }
    fn write(&mut self, address: usize, mut value: u32) {
        self.writes.push((address,value));
        if address == RCC {
            if value & (1<<24) != 0 {
                // AHB/APB/ADC divisors must be set before enabling the PLL.
                assert_eq!(self.regs[&(RCC+4)] & 0xfff0,0xc400);
                assert_eq!(self.calls.len(),1);
                if self.fail != 7 { value |= 1<<25; }
            } else { value &= !(1<<25); }
            if value & (1<<16) != 0 && self.fail != 5 { value |= 1<<17; }
        }
        if address == RCC+4 {
            value = (value & !12) | match value&3 {
                2 if self.fail != 8 => 8,
                _ => 0,
            };
            if self.fail == 9 && value&3 == 2 { value ^= 1<<18; }
        }
        self.regs.insert(address,value);
    }
    fn wait(&mut self, address: usize, mask: u32, set: bool) -> bool {
        (self.read(address)&mask != 0) == set
    }
    fn rom_config(&mut self, revision: u8, pointer: u32) -> bool {
        assert_eq!(self.regs[&(RCC+0xf0)],1);
        assert_eq!(self.regs[&SYS],0xcded3526);
        assert_eq!(self.regs[&(SYS+0x18)],0x200183ff);
        assert_eq!(self.regs[&QSPI_KEY],0xa5a5a5a5);
        if revision == 0x1c { assert_eq!(self.regs[&(RCC+4)]&0x103c0000,MUL8); }
        self.calls.push((revision,pointer));
        let cfg = self.read(RCC+4);
        self.write(RCC+4,(cfg&!0x103c0000)|MUL8);
        self.fail != 6
    }
}

#[test]
fn all_stock_revisions_use_their_rom_abi_and_relock_before_clock_switch() {
    for revision in [0x1a,0x1b,0x1c] {
        let mut hw = Mock::new(revision,0);
        assert_eq!(configure(&mut hw),0);
        assert_eq!(hw.calls,[(revision,0x1fffd101)]);
        assert_eq!(hw.regs[&(RCC+4)]&0x103fffff,0x19c40a);
        assert_eq!(hw.regs[&(RCC+0xf0)],0);
        assert_eq!(hw.regs[&(SYS+0x18)],0x12345678);
        assert_eq!(hw.regs[&SYS],!0xcded3526);
        assert_eq!(hw.regs[&QSPI_KEY],0x5a5a5a5a);
        let lock = hw.writes.iter().position(|&(a,v)| a==QSPI_KEY && v==0x5a5a5a5a).unwrap();
        let enable = hw.writes.iter().position(|&(a,v)| a==RCC && v&(1<<24)!=0).unwrap();
        assert!(lock<enable);
    }
}

#[test]
fn unknown_revisions_and_invalid_rom_entries_never_call_rom() {
    for (revision,pointer) in [(0x10,0x1fffd101),(0x1a,0x08001001),
        (0x1b,0x20000001),(0x1c,0x1fffd100),(0x1a,0)] {
        let mut hw = Mock::new(revision,0);
        hw.regs.insert(ROM_TABLE,pointer);
        assert_eq!(configure(&mut hw),4);
        assert!(hw.calls.is_empty());
        assert_eq!(core_hz(4),HSI_HZ);
        assert!(!hw.writes.iter().any(|&(a,_)| a==SYS));
    }
}

#[test]
fn oscillator_rom_pll_switch_and_readback_failures_restore_hsi_divisors() {
    for cause in 5..=9 {
        let mut hw = Mock::new(0x1a,cause);
        assert_eq!(configure(&mut hw),cause);
        assert_eq!(hw.regs[&(RCC+4)] & (0xfff0|15),0);
        assert_eq!(hw.regs[&RCC] & (1<<24),0);
        assert_eq!(core_hz(cause),8_000_000);
        assert_eq!(pclk1_hz(cause),8_000_000);
        if cause>=6 {
            assert_eq!(hw.regs[&(RCC+0xf0)],0);
            assert_eq!(hw.regs[&QSPI_KEY],0x5a5a5a5a);
        }
    }
}

#[test]
fn uart_and_timebase_math_match_pll_and_fallback_buses() {
    assert_eq!(core_hz(0),64_000_000);
    assert_eq!(pclk1_hz(0),32_000_000);
    assert_eq!(uart_divisor(core_hz(0),115200),556);
    assert_eq!(uart_divisor(pclk1_hz(0),9600),3333);
    assert_eq!(core_hz(0)/1000-1,63999);
    assert_eq!(uart_divisor(core_hz(4),115200),69);
    assert_eq!(uart_divisor(pclk1_hz(4),9600),833);
    assert_eq!(core_hz(4)/1000-1,7999);
}
