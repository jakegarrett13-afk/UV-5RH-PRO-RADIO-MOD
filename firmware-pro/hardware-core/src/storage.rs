//! Logical PLUS addresses mapped into the measured PRO's unused upper NOR.
//! Factory channels/calibration/resources and the nonempty tail stay protected.
pub const CAPACITY: u32 = 0x20_0000;
pub const CUSTOM_START: u32 = 0x19_0000;
pub const CUSTOM_END: u32 = 0x1f_e000;
pub const SECTOR_SIZE: u32 = 4096;
pub const PAGE_SIZE: usize = 256;
pub const MARKER_PHYSICAL: u32 = CUSTOM_START + 0xb000;
pub const COMMIT_MARKER: &[u8; 16] = b"PRO3-STORAGE-v1!";
pub const INITIALIZE_TOKEN: &[u8; 15] = b"PRO3-INITIALIZE";

/// A fresh unit must match the CRC of its own independently saved first64KiB.
/// Keep the original unit's legacy token compatible; never infer a new CRC.
pub fn initialization_crc(token: &[u8]) -> Option<u32> {
    if token == INITIALIZE_TOKEN { return Some(0xc77f0136); }
    if token.len() != 19 || &token[..15] != INITIALIZE_TOKEN { return None; }
    Some(u32::from_le_bytes(token[15..19].try_into().ok()?))
}

pub fn logical_to_physical(address: u32, length: usize) -> Option<u32> {
    let length = u32::try_from(length).ok()?;
    if length == 0 {
        return None;
    }
    let end = address.checked_add(length)?;
    let physical = if end <= 0x1_0000 {
        CUSTOM_START.checked_add(address)?
    } else if address >= 0xc_0000 && end <= 0xc_a000 {
        0x1e_8000 + (address - 0xc_0000)
    } else if address >= 0x14_c000 && end <= 0x19_4000 {
        0x1a_0000 + (address - 0x14_c000)
    } else if address >= 0x19_4000 && end <= 0x19_c000 {
        0x1f_2000 + (address - 0x19_4000)
    } else if address >= 0x1f_0000 && end <= 0x1f_4000 {
        0x1f_a000 + (address - 0x1f_0000)
    } else {
        return None;
    };
    physical_writable(physical, length as usize).then_some(physical)
}

pub fn physical_writable(address: u32, length: usize) -> bool {
    length > 0
        && u32::try_from(length)
            .ok()
            .and_then(|n| address.checked_add(n))
            .is_some_and(|end| address >= CUSTOM_START && end <= CUSTOM_END)
}

pub fn sector_writable(address: u32) -> bool {
    address.is_multiple_of(SECTOR_SIZE) && physical_writable(address, SECTOR_SIZE as usize)
}

pub fn page_chunk(address: u32, remaining: usize) -> usize {
    (PAGE_SIZE - address as usize % PAGE_SIZE).min(remaining)
}

pub fn crc32_update(mut crc: u32, data: &[u8]) -> u32 {
    for &byte in data {
        crc ^= byte as u32;
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_unit_token_is_exact_and_preserves_legacy_identity_check() {
        assert_eq!(initialization_crc(INITIALIZE_TOKEN),Some(0xc77f0136));
        let mut token=[0u8;19];token[..15].copy_from_slice(INITIALIZE_TOKEN);
        token[15..].copy_from_slice(&0x12345678u32.to_le_bytes());
        assert_eq!(initialization_crc(&token),Some(0x12345678));
        for n in 0..19 { if n!=15 { assert!(initialization_crc(&token[..n]).is_none()); } }
        token[0]=b'X';assert!(initialization_crc(&token).is_none());
        assert!(initialization_crc(b"PRO3-INITIALIZE-extra").is_none());
    }
    #[test]
    fn complete_regions_are_disjoint_and_protected() {
        let regions = [
            (0, 0x10000, 0x190000),
            (0xc0000, 0xa000, 0x1e8000),
            (0x14c000, 0x48000, 0x1a0000),
            (0x194000, 0x8000, 0x1f2000),
            (0x1f0000, 0x4000, 0x1fa000),
        ];
        for (logical, len, physical) in regions {
            assert_eq!(logical_to_physical(logical, len), Some(physical));
            assert_eq!(
                logical_to_physical(logical + len as u32 - 1, 1),
                Some(physical + len as u32 - 1)
            );
            assert_eq!(logical_to_physical(logical, len + 1), None);
        }
        assert_eq!(logical_to_physical(0xf210, 11), Some(0x19f210));
        assert_eq!(logical_to_physical(0xb000, 16), Some(MARKER_PHYSICAL));
    }
    #[test]
    fn forbidden_ranges_overflow_and_crossings_rejected() {
        for (address, length) in [
            (0, 1),
            (0xc000, 4096),
            (0x18ffff, 2),
            (0x1fdfff, 2),
            (0x1fe000, 1),
            (0x200000, 1),
            (u32::MAX, 2),
            (0x190000, usize::MAX),
        ] {
            assert!(!physical_writable(address, length));
        }
        assert!(!sector_writable(0x190001));
        assert!(!sector_writable(0x1fe000));
        assert!(sector_writable(0x190000));
        assert!(sector_writable(0x1fd000));
        assert_eq!(logical_to_physical(0xffff, 2), None);
        assert_eq!(logical_to_physical(u32::MAX, 2), None);
        assert_eq!(logical_to_physical(0, 0), None);
    }
    #[test]
    fn programming_never_wraps_a_flash_page() {
        assert_eq!(page_chunk(0x1900ff, 512), 1);
        assert_eq!(page_chunk(0x190100, 511), 256);
        assert_eq!(page_chunk(0x190200, 255), 255);
        assert_eq!(page_chunk(0x190200, 0), 0);
    }
    #[test]
    fn crc_matches_reference_and_streaming() {
        assert_eq!(!crc32_update(!0, b"123456789"), 0xcbf43926);
        assert_eq!(
            crc32_update(crc32_update(!0, b"1234"), b"56789"),
            crc32_update(!0, b"123456789")
        );
    }
}
