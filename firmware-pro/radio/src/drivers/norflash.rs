//! PRO SPI3 driver with a protected custom namespace. Factory data and the
//! metadata tail can never be programmed/erased through this driver. Before a
//! valid commit marker exists, migration requires an explicit host token and
//! a CRC match to this radio's independently backed-up first64KiB.
use crate::{
    board,
    hal::{mmio as m, pac},
};
use pro_hardware_core::storage as layout;
pub const PAGE_SIZE: usize = 256;
pub const SECTOR_SIZE: u32 = 4096;
pub const CAL_BLOCK_ADDR: u32 = 0xF210; // Legacy address, not used as PRO calibration.
pub const CAL_BLOCK_LEN: usize = 11;
pub struct NorFlash<'a> {
    gpioa: &'a pac::Gpioa,
    _spi: &'a pac::Spi1,
    failed: bool,
    mode: u8,
    mapped: bool,
    write_fault: bool,
}
impl<'a> NorFlash<'a> {
    pub fn new(gpioa: &'a pac::Gpioa, spi: &'a pac::Spi1) -> Self {
        let mut flash = Self {
            gpioa,
            _spi: spi,
            failed: false,
            mode: 0,
            mapped: false,
            write_fault: false,
        };
        let mut marker = [0; 16];
        flash.physical_read(layout::MARKER_PHYSICAL, &mut marker);
        flash.mapped = marker == *layout::COMMIT_MARKER
            && flash.jedec_id() == [0xc4, 0x60, 0x15]
            && !flash.failed;
        flash
    }
    pub fn select_read_mode(&mut self, mode: u8) -> bool {
        if mode > 3 {
            return false;
        }
        board::set_norflash_cs(self.gpioa, true);
        m::write(m::SPI3, 0);
        let _ = m::read(m::SPI3 + 12);
        let _ = m::read(m::SPI3 + 8);
        self.failed = false;
        self.mode = mode;
        if mode < 2 {
            m::mode(m::B, 3, 0xb);
            m::mode(m::B, 4, 4);
            m::mode(m::B, 5, 0xb);
            m::write(
                m::SPI3,
                if mode == 0 { 3 } else { 0 }
                    | (1 << 2)
                    | crate::hal::clock::nor_baud_bits()
                    | (1 << 8)
                    | (1 << 9)
                    | (1 << 6),
            );
        } else {
            m::pin(m::B, 3, mode == 3);
            m::mode(m::B, 3, 2);
            m::mode(m::B, 4, 4);
            m::pin(m::B, 5, true);
            m::mode(m::B, 5, 2);
        }
        true
    }
    pub fn read_mode(&self) -> u8 {
        self.mode
    }
    fn software_transfer(&mut self, byte: u8) -> u8 {
        let mut result = 0;
        for bit in (0..8).rev() {
            m::pin(m::B, 3, false);
            m::pin(m::B, 5, byte & (1 << bit) != 0);
            cortex_m::asm::delay(crate::hal::clock::core_hz() / 1_000_000);
            m::pin(m::B, 3, true);
            cortex_m::asm::delay(crate::hal::clock::core_hz() / 1_000_000);
            result = (result << 1) | u8::from(m::input(m::B, 4));
            if self.mode == 2 {
                m::pin(m::B, 3, false);
            }
        }
        result
    }
    fn transfer(&mut self, b: u8) -> u8 {
        if self.mode >= 2 {
            return self.software_transfer(b);
        }
        if self.failed {
            return 0xff;
        }
        match m::spi_transfer(m::SPI3, b) {
            Some(v) => v,
            None => {
                self.failed = true;
                0xff
            }
        }
    }
    pub fn jedec_id(&mut self) -> [u8; 3] {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer(0x9f);
        let id = [
            self.transfer(0xff),
            self.transfer(0xff),
            self.transfer(0xff),
        ];
        board::set_norflash_cs(self.gpioa, true);
        id
    }
    pub fn physical_read(&mut self, addr: u32, out: &mut [u8]) {
        if addr
            .checked_add(out.len() as u32)
            .is_none_or(|end| end > layout::CAPACITY)
        {
            out.fill(0xff);
            return;
        }
        board::set_norflash_cs(self.gpioa, false);
        self.transfer(3);
        for b in [(addr >> 16) as u8, (addr >> 8) as u8, addr as u8] {
            self.transfer(b);
        }
        if self.mode < 2 && !self.failed {
            if !m::spi_read(m::SPI3, out) {
                self.failed = true;
                out.fill(0xff);
            }
        } else {
            for b in out.iter_mut() {
                *b = self.transfer(0xff);
            }
        }
        board::set_norflash_cs(self.gpioa, true);
    }
    pub fn healthy(&self) -> bool {
        !self.failed
    }
    pub fn read_bytes(&mut self, addr: u32, out: &mut [u8]) {
        out.fill(0xff);
        if self.mapped {
            if let Some(physical) = layout::logical_to_physical(addr, out.len()) {
                self.physical_read(physical, out);
            }
            return;
        }
        // Only the 640 stock channels are interpreted here. No stock settings,
        // calibration, audio resources or old Cortex-M4 overlay is misread as PLUS.
        let mut offset = 0;
        while offset < out.len() {
            let pos = addr.saturating_add(offset as u32);
            if pos >= 640 * 32 {
                break;
            }
            let ch = pos / 32;
            let in_record = (pos % 32) as usize;
            let mut used = [0xff];
            let mut scanned = [0xff];
            let mut raw = [0xff; 48];
            self.physical_read(0x7a20 + ch / 8, &mut used);
            self.physical_read(0x81a0 + ch / 8, &mut scanned);
            self.physical_read(0x80 + ch * 48, &mut raw);
            let record = pro_hardware_core::stock_channel(
                &raw,
                used[0] & (1 << (ch % 8)) == 0,
                scanned[0] & (1 << (ch % 8)) == 0,
            );
            let n = (32 - in_record).min(out.len() - offset);
            out[offset..offset + n].copy_from_slice(&record[in_record..in_record + n]);
            offset += n;
        }
    }
    pub fn writes_enabled(&self) -> bool {
        self.mapped && !self.failed && !self.write_fault
    }
    pub fn write_ok(&self) -> bool {
        !self.failed && !self.write_fault
    }
    pub fn reset_write_fault(&mut self) {
        self.write_fault = false;
    }
    fn command(&mut self, bytes: &[u8]) {
        board::set_norflash_cs(self.gpioa, false);
        for &byte in bytes {
            self.transfer(byte);
        }
        board::set_norflash_cs(self.gpioa, true);
    }
    fn status(&mut self) -> u8 {
        board::set_norflash_cs(self.gpioa, false);
        self.transfer(5);
        let status = self.transfer(0xff);
        board::set_norflash_cs(self.gpioa, true);
        status
    }
    fn ready(&mut self, timeout: u32) -> bool {
        let start = crate::hal::uptime::now_ms();
        loop {
            if self.failed {
                return false;
            }
            if self.status() & 1 == 0 {
                return !self.failed;
            }
            if crate::hal::uptime::now_ms().wrapping_sub(start) >= timeout {
                return false;
            }
            crate::hal::gps::service();
        }
    }
    fn enable_write(&mut self) -> bool {
        if !self.writes_enabled() || !self.ready(2000) {
            return false;
        }
        self.command(&[6]);
        self.status() & 2 != 0 && !self.failed
    }
    fn erase_physical(&mut self, address: u32) -> bool {
        if !layout::sector_writable(address) || !self.enable_write() {
            return false;
        }
        self.command(&[
            0x20,
            (address >> 16) as u8,
            (address >> 8) as u8,
            address as u8,
        ]);
        if !self.ready(2000) {
            return false;
        }
        let mut verify = [0; 128];
        for offset in (0..SECTOR_SIZE).step_by(128) {
            self.physical_read(address + offset, &mut verify);
            if self.failed || verify.iter().any(|b| *b != 0xff) {
                return false;
            }
            crate::hal::gps::service();
        }
        true
    }
    fn program_page(&mut self, address: u32, data: &[u8]) -> bool {
        if !layout::physical_writable(address, data.len())
            || data.len() > layout::page_chunk(address, data.len())
            || !self.enable_write()
        {
            return false;
        }
        board::set_norflash_cs(self.gpioa, false);
        self.transfer(2);
        for b in [(address >> 16) as u8, (address >> 8) as u8, address as u8] {
            self.transfer(b);
        }
        for &b in data {
            self.transfer(b);
        }
        board::set_norflash_cs(self.gpioa, true);
        if !self.ready(20) {
            return false;
        }
        let mut verify = [0; 256];
        self.physical_read(address, &mut verify[..data.len()]);
        !self.failed && verify[..data.len()] == *data
    }
    pub fn write_bytes(&mut self, address: u32, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        let Some(mut physical) = layout::logical_to_physical(address, data.len()) else {
            self.write_fault = true;
            return;
        };
        let mut remaining = data;
        while !remaining.is_empty() {
            let n = layout::page_chunk(physical, remaining.len());
            if !self.program_page(physical, &remaining[..n]) {
                self.write_fault = true;
                return;
            }
            physical += n as u32;
            remaining = &remaining[n..];
            crate::hal::gps::service();
        }
    }
    pub fn erase_sector(&mut self, address: u32) {
        if !address.is_multiple_of(SECTOR_SIZE) {
            self.write_fault = true;
            return;
        }
        let Some(physical) = layout::logical_to_physical(address, SECTOR_SIZE as usize) else {
            self.write_fault = true;
            return;
        };
        if !self.erase_physical(physical) {
            self.write_fault = true;
        }
    }
    /// Explicit commissioning entry. No factory sector or tail sector is erased.
    /// A committed device refuses reinitialization, preserving user settings.
    pub fn begin_migration(&mut self, token: &[u8]) -> bool {
        let Some(expected_crc) = layout::initialization_crc(token) else { return false; };
        if self.mapped || self.jedec_id() != [0xc4, 0x60, 0x15] {
            return false;
        }
        let mut buffer = [0; 256];
        let mut crc = !0;
        for address in (0..0x10000).step_by(256) {
            self.physical_read(address, &mut buffer);
            crc = layout::crc32_update(crc, &buffer);
            crate::hal::gps::service();
        }
        // Compare this unit's measured bytes with its verified backup token.
        if self.failed || !crc != expected_crc {
            return false;
        }
        self.write_fault = false;
        self.mapped = true;
        for address in (layout::CUSTOM_START..layout::CUSTOM_START + 0x10000).step_by(4096) {
            if !self.erase_physical(address) {
                self.write_fault = true;
                self.mapped = false;
                return false;
            }
        }
        true
    }
    pub fn commit_migration(&mut self, token: &[u8]) -> bool {
        if token != b"PRO3-COMMIT" || !self.writes_enabled() {
            return false;
        }
        self.write_bytes(0xb000, layout::COMMIT_MARKER);
        let mut marker = [0; 16];
        self.physical_read(layout::MARKER_PHYSICAL, &mut marker);
        self.write_ok() && marker == *layout::COMMIT_MARKER
    }
}
