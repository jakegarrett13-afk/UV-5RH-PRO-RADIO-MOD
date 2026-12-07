use pro_board_profile::{ConfigError, Gps, Registers};
use std::collections::{HashMap, VecDeque};

#[derive(Default)]
struct Mock {
    memory: HashMap<u32, u32>,
    writes: Vec<(u32, u32)>,
    rx: VecDeque<u8>,
    error: bool,
}

impl Registers for Mock {
    fn read(&mut self, address: u32) -> u32 {
        if address == 0x40004400 {
            return if self.error {
                8
            } else if !self.rx.is_empty() {
                32
            } else {
                0
            };
        }
        if address == 0x40004404 {
            self.error = false;
            return self.rx.pop_front().unwrap_or(0) as u32;
        }
        *self.memory.get(&address).unwrap_or(&0)
    }
    fn write(&mut self, address: u32, value: u32) {
        self.memory.insert(address, value);
        self.writes.push((address, value));
    }
}

#[test]
fn configure_preserves_other_pins_and_clocks_and_starts_powered_off() {
    let mut io = Mock::default();
    io.memory.insert(0x40010800, 0xabcdef01);
    io.memory.insert(0x40010c00, 0x1f345678);
    io.memory.insert(0x40021018, 0x2000);
    let gps = Gps::configure(io, 36_000_000).unwrap();
    let io = gps.into_registers();
    assert_eq!(io.memory[&0x40010800], 0xabcd4f01);
    assert_eq!(io.memory[&0x40010c00], 0x12345678);
    assert_eq!(io.memory[&0x40021018], 0x200d);
    assert_eq!(io.memory[&0x40004408], 3750);
    assert_eq!(io.memory[&0x4000440c], 0);
    assert!(!io.writes.iter().any(|&(addr, _)| addr == 0x40010c10));
    assert!(!io.writes.iter().any(|&(addr, _)| addr == 0x40004404));
}

#[test]
fn bad_clock_rejected() {
    assert!(matches!(
        Gps::configure(Mock::default(), 0),
        Err(ConfigError::ClockOutOfRange)
    ));
}

#[test]
fn enabled_uart_receives_nmea_without_enabling_transmit() {
    let mut gps = Gps::configure(Mock::default(), 36_000_000).unwrap();
    gps.set_enabled(true);
    let mut io = gps.into_registers();
    // Recreate while preserving the tested ability to inspect the fake UART.
    assert_eq!(io.memory[&0x4000440c], 0x2004);
    // Insert after configure/enable in the next mock by simulating timed arrival.
    io.rx.clear();
    let mut gps = Gps::configure(
        DelayedMock {
            inner: io,
            reads: 0,
            overrun_when_empty: false,
        },
        36_000_000,
    )
    .unwrap();
    gps.set_enabled(true);
    assert_eq!(gps.poll(10, 5), 5);
    assert!(gps.navigation(10).position.is_none());
    gps.poll(10, 100);
    assert!(gps.navigation(10).position.is_some());
    gps.set_enabled(false);
    assert!(gps.navigation(10).position.is_none());
    assert_eq!(gps.poll(10, 100), 0);
    let io = gps.into_registers().inner;
    assert_eq!(io.memory[&0x4000440c], 0);
    assert_eq!(io.writes.last(), Some(&(0x40010c14, 64)));
    assert!(!io.writes.iter().any(|&(addr, _)| addr == 0x40004404));
}

struct DelayedMock {
    inner: Mock,
    reads: u32,
    overrun_when_empty: bool,
}
impl Registers for DelayedMock {
    fn read(&mut self, addr: u32) -> u32 {
        if addr == 0x40004400 {
            self.reads += 1;
            if self.reads == 2 {
                self.inner.rx.extend(
                    b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A\r\n",
                );
            } else if self.reads > 2 && self.inner.rx.is_empty() && self.overrun_when_empty {
                self.inner.error = true;
                self.overrun_when_empty = false;
            }
        }
        self.inner.read(addr)
    }
    fn write(&mut self, addr: u32, val: u32) {
        self.inner.write(addr, val)
    }
}

#[test]
fn uart_overrun_invalidates_fix_and_clears_error() {
    let mut gps = Gps::configure(
        DelayedMock {
            inner: Mock::default(),
            reads: 0,
            overrun_when_empty: true,
        },
        36_000_000,
    )
    .unwrap();
    gps.set_enabled(true);
    let bytes = b"$GPRMC,123519,A,4807.038,N,01131.000,E,022.4,084.4,230394,003.1,W*6A\r\n".len();
    assert_eq!(gps.poll(0, bytes), bytes);
    assert!(gps.navigation(0).position.is_some());
    assert_eq!(gps.poll(1, 1), 1);
    assert_eq!(gps.uart_errors, 1);
    assert!(gps.navigation(1).position.is_none());
    let io = gps.into_registers().inner;
    assert!(!io.error);
}
