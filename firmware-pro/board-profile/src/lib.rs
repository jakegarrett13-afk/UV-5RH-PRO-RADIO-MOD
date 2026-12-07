//! Candidate board support derived from PUBLISHED v1_0_92 and v2_0_9 code.
//! This is NOT a verified hardware profile for the connected v1_0_09 radio.
//! Default builds use only an injected register interface, with no MMIO backend.
#![no_std]

use pro_gps_core::{Navigation, Parser};

pub const GPS_BAUD: u32 = 9600;
pub const GPS_ENABLE_PIN: &str = "PB6 active high (published firmware only)";
pub const GPS_RX_PIN: &str = "PA3 / USART2 (published firmware only)";

const RCC_APB2ENR: u32 = 0x40021018;
const RCC_APB1ENR: u32 = 0x4002101c;
const AFIO_MAPR: u32 = 0x40010004;
const GPIOA_CRL: u32 = 0x40010800;
const GPIOB_CRL: u32 = 0x40010c00;
const GPIOB_BSRR: u32 = 0x40010c10;
const GPIOB_BRR: u32 = 0x40010c14;
const USART2: u32 = 0x40004400;
const SR: u32 = USART2;
const DR: u32 = USART2 + 4;
const BRR: u32 = USART2 + 8;
const CR1: u32 = USART2 + 12;
const CR2: u32 = USART2 + 16;
const CR3: u32 = USART2 + 20;

pub trait Registers {
    fn read(&mut self, address: u32) -> u32;
    fn write(&mut self, address: u32, value: u32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    ClockOutOfRange,
}

/// Polled receive-only GPS driver. It does not claim PA2, transmit commands to
/// the module, change system clocks, configure RF or access persistent storage.
pub struct Gps<I: Registers> {
    io: I,
    parser: Parser,
    enabled: bool,
    pub uart_errors: u32,
}

impl<I: Registers> Gps<I> {
    /// Caller must supply the actual APB1 clock, not the CPU frequency.
    /// GPIO and USART2 accesses are exercised against a mock in host tests.
    pub fn configure(mut io: I, apb1_hz: u32) -> Result<Self, ConfigError> {
        if !(1_000_000..=108_000_000).contains(&apb1_hz) {
            return Err(ConfigError::ClockOutOfRange);
        }
        let clocks = io.read(RCC_APB2ENR);
        io.write(RCC_APB2ENR, clocks | 1 | (1 << 2) | (1 << 3));
        let clocks = io.read(RCC_APB1ENR);
        io.write(RCC_APB1ENR, clocks | (1 << 17));
        // Default USART2 mapping, preserving unrelated remaps.
        let remap = io.read(AFIO_MAPR);
        io.write(AFIO_MAPR, remap & !(1 << 3));
        // Establish the powered-off level before switching the enable pin to output.
        io.write(GPIOB_BRR, 1 << 6);
        let pins = io.read(GPIOB_CRL);
        io.write(GPIOB_CRL, (pins & !(0xf << 24)) | (0x2 << 24));
        let pins = io.read(GPIOA_CRL);
        io.write(GPIOA_CRL, (pins & !(0xf << 12)) | (0x4 << 12));
        io.write(CR1, 0);
        io.write(CR2, 0);
        io.write(CR3, 0);
        io.write(BRR, (apb1_hz + GPS_BAUD / 2) / GPS_BAUD);
        Ok(Self {
            io,
            parser: Parser::new(),
            enabled: false,
            uart_errors: 0,
        })
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled == enabled {
            return;
        }
        self.parser.reset();
        if enabled {
            // Clear inherited errors and bytes before starting a fresh session.
            let _ = self.io.read(SR);
            let _ = self.io.read(DR);
            self.io.write(GPIOB_BSRR, 1 << 6);
            self.io.write(CR1, (1 << 13) | (1 << 2)); // UE + RE; TE remains clear
        } else {
            self.io.write(CR1, 0);
            self.io.write(GPIOB_BRR, 1 << 6);
        }
        self.enabled = enabled;
    }

    /// Bounded work per main-loop iteration. Feed regularly enough for the
    /// actual UART rate; no interrupt/DMA or timing guarantee is implied.
    pub fn poll(&mut self, now_ms: u32, budget: usize) -> usize {
        if !self.enabled {
            return 0;
        }
        let mut consumed = 0;
        for _ in 0..budget {
            let status = self.io.read(SR);
            if status & 0xf != 0 {
                let _ = self.io.read(DR); // SR + DR read clears UART error flags
                self.uart_errors = self.uart_errors.wrapping_add(1);
                self.parser.reset();
                consumed += 1;
            } else if status & (1 << 5) != 0 {
                let byte = self.io.read(DR) as u8;
                let _ = self.parser.feed(byte, now_ms);
                consumed += 1;
            } else {
                break;
            }
        }
        consumed
    }

    pub fn navigation(&self, now_ms: u32) -> Navigation {
        self.parser.snapshot(now_ms)
    }

    pub fn into_registers(self) -> I {
        self.io
    }
}

/// Hardware access is opt-in and requires an explicit unsafe construction.
#[cfg(feature = "mmio")]
pub mod mmio {
    use super::Registers;

    pub struct Mmio {
        _private: (),
    }

    impl Mmio {
        /// # Safety
        /// The addresses in this candidate map must be valid MMIO on the running
        /// MCU. The caller must own USART2 and affected GPIO/clock/remap registers
        /// exclusively and prevent concurrent read-modify-write accesses.
        /// This grants access; it does not verify the physical PA3/PB6 wiring.
        pub unsafe fn claim_candidate_register_map() -> Self {
            Self { _private: () }
        }
    }

    impl Registers for Mmio {
        fn read(&mut self, address: u32) -> u32 {
            assert!(known_register(address));
            unsafe { core::ptr::read_volatile(address as *const u32) }
        }
        fn write(&mut self, address: u32, value: u32) {
            assert!(known_register(address));
            unsafe { core::ptr::write_volatile(address as *mut u32, value) }
        }
    }

    fn known_register(address: u32) -> bool {
        matches!(
            address,
            super::RCC_APB2ENR
                | super::RCC_APB1ENR
                | super::AFIO_MAPR
                | super::GPIOA_CRL
                | super::GPIOB_CRL
                | super::GPIOB_BSRR
                | super::GPIOB_BRR
                | super::SR
                | super::DR
                | super::BRR
                | super::CR1
                | super::CR2
                | super::CR3
        )
    }
}
