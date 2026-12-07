//! USART2 IRQ only queues bytes. Parsing runs in the foreground so NMEA
//! arithmetic at 8 MHz cannot hold off the faster CPS UART interrupts.
use super::{mmio as m, uptime};
use core::cell::{RefCell, UnsafeCell};
use cortex_m::interrupt::Mutex;
use pro_gps_core::{Event, Navigation, Parser, Sentence};
use pro_hardware_core::ByteQueue;
struct Rx {
    queue: ByteQueue<1024>,
    bytes: u32,
    errors: u32,
    uart_errors: u16,
    queue_overflows: u16,
    overrun_errors: u16,
    framing_errors: u16,
    noise_errors: u16,
    parity_errors: u16,
    lost: bool,
    last_rx: u32,
}
static RX: Mutex<RefCell<Rx>> = Mutex::new(RefCell::new(Rx {
    queue: ByteQueue::new(),
    bytes: 0,
    errors: 0,
    uart_errors: 0,
    queue_overflows: 0,
    overrun_errors: 0,
    framing_errors: 0,
    noise_errors: 0,
    parity_errors: 0,
    lost: false,
    last_rx: 0,
}));
struct State {
    parser: Parser,
    enabled: bool,
    last_rmc: Option<u32>,
    clock_pending: bool,
}
struct Foreground(UnsafeCell<State>);
// SAFETY: only the single foreground execution context accesses State. USART2
// and USART1 interrupt handlers touch RX/the UART ring only. No NMI uses it.
unsafe impl Sync for Foreground {}
static GPS: Foreground = Foreground(UnsafeCell::new(State {
    parser: Parser::new(),
    enabled: false,
    last_rmc: None,
    clock_pending: false,
}));
pub fn init() {
    // GPS reception preempts the faster CPS UART to avoid an RX overrun.
    m::write8(0xe000e400 + 38, 0x40);
    m::modify(m::RCC + 0x18, 0, 4 | 8);
    m::modify(m::RCC + 0x1c, 0, 1 << 17);
    m::mode(m::A, 3, 4);
    m::pin(m::B, 6, false);
    m::mode(m::B, 6, 2);
    m::write(m::UART2 + 12, 0);
    m::write(m::UART2 + 16, 0);
    m::write(m::UART2 + 20, 0);
    m::write(m::UART2 + 8, pro_hardware_core::clock::uart_divisor(super::clock::pclk1_hz(), 9600));
    set_enabled(true);
    m::write(0xe000e104, 1 << (38 - 32));
}
pub fn enabled() -> bool {
    unsafe { (*GPS.0.get()).enabled }
}
pub fn set_enabled(enabled: bool) {
    cortex_m::interrupt::free(|cs| {
        m::write(m::UART2 + 12, 0);
        let _ = m::read(m::UART2);
        let _ = m::read(m::UART2 + 4);
        let mut rx = RX.borrow(cs).borrow_mut();
        rx.queue.clear();
        rx.lost = false;
        // Foreground only, and the IRQ never accesses State.
        let s = unsafe { &mut *GPS.0.get() };
        s.parser.reset();
        s.enabled = enabled;
        s.last_rmc = None;
        s.clock_pending = false;
        m::pin(m::B, 6, enabled);
        if enabled {
            m::write(m::UART2 + 12, (1 << 13) | (1 << 5) | (1 << 2));
        }
    });
}
#[no_mangle]
pub unsafe extern "C" fn USART2() {
    let sr = m::read(m::UART2);
    if sr & 0x2f == 0 {
        return;
    }
    let byte = m::read(m::UART2 + 4) as u8;
    let now = uptime::now_ms();
    cortex_m::interrupt::free(|cs| {
        let mut rx = RX.borrow(cs).borrow_mut();
        rx.last_rx = now;
        if sr & 15 != 0 {
            if sr & 8 != 0 { rx.overrun_errors = rx.overrun_errors.wrapping_add(1); }
            if sr & 2 != 0 { rx.framing_errors = rx.framing_errors.wrapping_add(1); }
            if sr & 4 != 0 { rx.noise_errors = rx.noise_errors.wrapping_add(1); }
            if sr & 1 != 0 { rx.parity_errors = rx.parity_errors.wrapping_add(1); }
            rx.uart_errors = rx.uart_errors.wrapping_add(1);
            rx.errors = rx.errors.wrapping_add(1);
            rx.lost = true;
            rx.queue.clear();
            return;
        }
        if sr & 32 != 0 {
            rx.bytes = rx.bytes.wrapping_add(1);
            if !rx.queue.push(byte) {
                rx.queue_overflows = rx.queue_overflows.wrapping_add(1);
                rx.errors = rx.errors.wrapping_add(1);
                rx.lost = true;
            }
        }
    });
}
/// Called from the main loop, CPS loop and millisecond delays. Never from IRQ.
pub fn service() {
    service_budget(256);
}
pub fn service_budget(limit: usize) {
    let s = unsafe { &mut *GPS.0.get() };
    for _ in 0..limit {
        let (byte, lost, arrival) = cortex_m::interrupt::free(|cs| {
            let mut rx = RX.borrow(cs).borrow_mut();
            let lost = rx.lost;
            rx.lost = false;
            (rx.queue.pop(), lost, rx.last_rx)
        });
        if lost {
            s.parser.reset();
            s.last_rmc = None;
            s.clock_pending = false;
        }
        let Some(byte) = byte else {
            break;
        };
        if matches!(s.parser.feed(byte, arrival), Event::Accepted(Sentence::Rmc)) {
            s.last_rmc = Some(arrival);
            s.clock_pending = true;
        }
    }
}
pub fn navigation() -> Navigation {
    service();
    unsafe { (*GPS.0.get()).parser.snapshot(uptime::now_ms()) }
}
pub fn take_clock() -> Option<u32> {
    service();
    let s = unsafe { &mut *GPS.0.get() };
    let now = uptime::now_ms();
    if !s.clock_pending {
        return None;
    }
    s.clock_pending = false;
    if !s.last_rmc.is_some_and(|t| now.wrapping_sub(t) < 10_000) {
        return None;
    }
    let n = s.parser.snapshot(now);
    pro_hardware_core::app_utc_seconds(n.date?, n.time?)
}
pub fn counters() -> (u32, u32) {
    cortex_m::interrupt::free(|cs| {
        let r = RX.borrow(cs).borrow();
        (r.bytes, r.errors)
    })
}

pub fn error_detail() -> (u16, u16) {
    cortex_m::interrupt::free(|cs| {
        let rx = RX.borrow(cs).borrow();
        (rx.uart_errors, rx.queue_overflows)
    })
}
pub fn error_types() -> [u16; 4] {
    cortex_m::interrupt::free(|cs| {
        let rx = RX.borrow(cs).borrow();
        [rx.overrun_errors, rx.framing_errors, rx.noise_errors, rx.parity_errors]
    })
}
