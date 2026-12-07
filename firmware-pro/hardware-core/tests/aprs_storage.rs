//! Real wear-leveled writer with NOR one-to-zero programming semantics.
#![allow(dead_code)]
use pro_hardware_core::aprs::{self,Config,CONFIG_BYTES,STORE_ADDR};
mod drivers {
    pub mod norflash {
        pub const SECTOR_SIZE:u32=4096;
        pub struct NorFlash {pub data:Vec<u8>,pub erases:u32,pub programs:u32}
        impl NorFlash {
            pub fn new(fill:u8)->Self{Self{data:vec![fill;4096],erases:0,programs:0}}
            fn range(&self,address:u32,len:usize)->std::ops::Range<usize>{
                assert!(address>=super::super::STORE_ADDR);let off=(address-super::super::STORE_ADDR) as usize;
                assert!(off+len<=4096);off..off+len
            }
            pub fn read_bytes(&mut self,a:u32,out:&mut[u8]){let r=self.range(a,out.len());out.copy_from_slice(&self.data[r]);}
            pub fn write_bytes(&mut self,a:u32,bytes:&[u8]){
                let r=self.range(a,bytes.len());
                for (dst,&src) in self.data[r].iter_mut().zip(bytes){assert_eq!(*dst & src,src,"NOR needs erase before zero-to-one programming");*dst=src;}
                self.programs+=1;
            }
            pub fn erase_sector(&mut self,a:u32){assert_eq!(a,super::super::STORE_ADDR);self.data.fill(255);self.erases+=1;}
        }
    }
}
#[path="../../radio/src/hal/wear_leveled.rs"] mod actual;
use drivers::norflash::NorFlash;
const REGION:actual::WearLeveledRegion<CONFIG_BYTES>=actual::WearLeveledRegion::new(STORE_ADDR,16);
fn save(flash:&mut NorFlash,c:Config)->bool{
    if REGION.load(flash).and_then(|b|Config::from_bytes(&b)).is_none()
        && !aprs::vacant_sector(|a,b|flash.read_bytes(a,b)){return false;}
    REGION.save(flash,&c.to_bytes());REGION.load(flash).and_then(|b|Config::from_bytes(&b))==Some(c)
}
#[test]
fn original_zero_filler_and_erased_sector_can_save_then_roll_over() {
    for fill in [0,255] {
        let mut flash=NorFlash::new(fill);let mut c=Config::default();
        assert!(REGION.load(&mut flash).is_none());assert!(save(&mut flash,c));
        let initial_erases=flash.erases;let initial_programs=flash.programs;
        assert!(save(&mut flash,c));assert_eq!(flash.erases,initial_erases);assert_eq!(flash.programs,initial_programs);
        for i in 0..150 {c.interval=(i%5) as u8;c.power=(i%3) as u8;assert!(save(&mut flash,c));}
        assert!(flash.erases>initial_erases);assert_eq!(REGION.load(&mut flash),Some(c.to_bytes()));
        if fill==0 {assert!(initial_erases>0);}
    }
}
#[test]
fn unknown_or_mixed_data_is_refused_without_any_mutation() {
    for fill in [0,255] {
        for index in [0,15,16,255,256,4095] {
            let mut flash=NorFlash::new(fill);flash.data[index]=0x42;
            let before=flash.data.clone();assert!(!save(&mut flash,Config::default()));
            assert_eq!(flash.data,before);assert_eq!((flash.erases,flash.programs),(0,0));
        }
    }
    let mut flash=NorFlash::new(0);flash.data[2048..].fill(255);
    assert!(!save(&mut flash,Config::default()));assert_eq!((flash.erases,flash.programs),(0,0));
}
#[test]
fn adding_callsign_appends_new_version_without_erasing_old_aprs_settings() {
    let mut flash=NorFlash::new(255);
    let original=Config{enabled:true,interval:0,frequency:144_390_000,path:2,power:1,..Default::default()};
    let mut legacy=original.to_bytes();legacy[..4].copy_from_slice(b"APR1");legacy[23..].fill(0);
    REGION.save(&mut flash,&legacy);let erases=flash.erases;
    let mut migrated=Config::from_bytes(&REGION.load(&mut flash).unwrap()).unwrap();
    assert_eq!(migrated,original);migrated.callsign= *b"K7ABC-7  ";
    assert!(save(&mut flash,migrated));assert_eq!(flash.erases,erases);
    assert_eq!(Config::from_bytes(&REGION.load(&mut flash).unwrap()),Some(migrated));
    assert!(flash.data.windows(CONFIG_BYTES).any(|b|b==legacy));
}
