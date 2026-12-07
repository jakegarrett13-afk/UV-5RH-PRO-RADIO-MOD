mod drivers {pub mod norflash {pub const CAL_BLOCK_ADDR:u32=0xf210;}}
#[path="C:/Users/jakeg/OneDrive/Desktop/UV-5RH PRO/firmware-pro/radio/src/flash_map.rs"] mod flash_map;
fn main(){use std::io::Write;std::io::stdout().write_all(&flash_map::Settings::DEFAULT.to_bytes()).unwrap();}
