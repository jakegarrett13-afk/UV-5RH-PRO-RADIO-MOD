use core::cell::RefCell;
use cortex_m::interrupt::Mutex;

use super::mmio as m;

const RX_RING_CAP: usize = 256;

struct RxRing {
    buf: [u8; RX_RING_CAP],
    head: usize,
    tail: usize,
    len: usize,
}

impl RxRing {
    const fn new() -> Self {
        RxRing {
            buf: [0; RX_RING_CAP],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn push(&mut self, byte: u8) {
        if self.len == RX_RING_CAP {
            self.tail = (self.tail + 1) % RX_RING_CAP;
            self.len -= 1;
        }
        self.buf[self.head] = byte;
        self.head = (self.head + 1) % RX_RING_CAP;
        self.len += 1;
    }

    fn pop(&mut self) -> Option<u8> {
        if self.len == 0 {
            return None;
        }
        let byte = self.buf[self.tail];
        self.tail = (self.tail + 1) % RX_RING_CAP;
        self.len -= 1;
        Some(byte)
    }
}

static RX_RING: Mutex<RefCell<RxRing>> = Mutex::new(RefCell::new(RxRing::new()));

pub fn init() {
    m::write8(0xe000e400 + 37, 0x80);
    // PA9/PA10 route already set in board::initialize. Preserve SWJ disable.
    m::write(m::UART1 + 12, 0);
    m::write(m::UART1 + 16, 0);
    m::write(m::UART1 + 20, 0);
    m::write(m::UART1 + 8, pro_hardware_core::clock::uart_divisor(super::clock::pclk2_hz(), 115200));
    m::write(m::UART1 + 12, (1 << 13) | (1 << 5) | (1 << 3) | (1 << 2));
    m::write(0xe000e104, 1 << (37 - 32));
}
#[no_mangle]
pub unsafe extern "C" fn USART1() {
    let sr = m::read(m::UART1);
    if sr & 0x2f != 0 {
        let b = m::read(m::UART1 + 4) as u8;
        if sr & 15 == 0 && sr & 32 != 0 {
            cortex_m::interrupt::free(|cs| RX_RING.borrow(cs).borrow_mut().push(b));
        }
    }
}

pub fn take_byte() -> Option<u8> {
    cortex_m::interrupt::free(|cs| RX_RING.borrow(cs).borrow_mut().pop())
}

pub fn write_byte(byte: u8) {
    // Release the programming-jack TX line outside CPS responses.
    m::mode(m::A, 9, 0xa);
    if m::wait(m::UART1, 1 << 7, true) {
        m::write(m::UART1 + 4, byte as u32);
    }
}
pub fn write_bytes(bytes: &[u8]) {
    for &b in bytes {
        write_byte(b);
    }
}
pub fn flush() {
    let _ = m::wait(m::UART1, 1 << 6, true);
    m::pin(m::A, 9, true);
    m::mode(m::A, 9, 8);
}
