//! F1 external vector indices from the Air32 SDK. Only USART1/2 enabled.
#[derive(Clone, Copy)]
#[repr(C)]
union Vector {
    handler: unsafe extern "C" fn(),
    reserved: usize,
}
unsafe extern "C" {
    fn DefaultHandler();
}
const fn vectors() -> [Vector; 60] {
    let mut table = [Vector {
        handler: DefaultHandler,
    }; 60];
    table[37] = Vector {
        handler: super::uart::USART1,
    };
    table[38] = Vector {
        handler: super::gps::USART2,
    };
    table
}
#[used]
#[link_section = ".vector_table.interrupts"]
static INTERRUPTS: [Vector; 60] = vectors();
