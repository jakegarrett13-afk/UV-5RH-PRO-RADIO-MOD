//! Ownership tokens only. PRO peripheral access is explicitly implemented in
//! mmio.rs; no AT32 register layout or GPIO address is retained.
pub struct Gpioa;
pub struct Gpiob;
pub struct Gpioc;
pub struct Gpiof; // Legacy API token; PRO has no assumed GPIOF wiring.
pub struct Spi1; // Legacy API token for the PRO's SPI3 storage controller.
pub struct Spi2;
pub struct Adc;
pub struct Crm;
pub struct Flash;
pub struct Usart1;
pub struct Peripherals {
    pub gpioa: Gpioa,
    pub gpiob: Gpiob,
    pub gpioc: Gpioc,
    pub gpiof: Gpiof,
    pub spi1: Spi1,
    pub spi2: Spi2,
    pub adc: Adc,
    pub crm: Crm,
    pub flash: Flash,
    pub usart1: Usart1,
}
impl Peripherals {
    pub unsafe fn steal() -> Self {
        Self {
            gpioa: Gpioa,
            gpiob: Gpiob,
            gpioc: Gpioc,
            gpiof: Gpiof,
            spi1: Spi1,
            spi2: Spi2,
            adc: Adc,
            crm: Crm,
            flash: Flash,
            usart1: Usart1,
        }
    }
}
