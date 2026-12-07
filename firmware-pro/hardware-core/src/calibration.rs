//! PRO stock PA-table interpolation. No hardware writes or PLUS calibration.
//! Compared against actual Cortex-M3 execution of published stock routines.

pub const TABLE_BASE: u32 = 0xc000;
pub const TABLE_BYTES: usize = 0xe8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub lower_address: u32,
    pub upper_address: u32,
    pub offset_mhz: u8,
    pub width_mhz: u8,
}

pub fn window(frequency_hz: u32) -> Option<Window> {
    let (start, end, base) = match frequency_hz {
        136_000_000..=174_000_000 => (136, 174, 0xc000),
        200_000_000..=260_000_000 => (200, 260, 0xc024),
        350_000_000..=399_000_000 => (350, 399, 0xc058),
        400_000_000..=520_000_000 => (400, 520, 0xc084),
        _ => return None,
    };
    // The vendor routine operates on integer MHz. In particular,
    // preserve its first-record fallback at the exact260/520MHz endpoints.
    let mhz = frequency_hz / 1_000_000;
    let mut upper = start;
    let mut lower = start;
    let mut index = 0;
    while mhz >= upper {
        if upper >= end {
            return Some(Window {
                lower_address: base,
                upper_address: base,
                offset_mhz: 0,
                width_mhz: 1,
            });
        }
        lower = upper;
        upper += 5;
        upper -= upper % 5;
        index += 1;
    }
    Some(Window {
        lower_address: base + (index - 1) * 4,
        upper_address: base + index * 4,
        offset_mhz: (mhz - lower) as u8,
        width_mhz: (upper - lower) as u8,
    })
}

impl Window {
    pub fn targets(self, lower: [u8; 3], upper: [u8; 3]) -> Option<[u8; 3]> {
        if self.width_mhz == 0 || self.offset_mhz > self.width_mhz {
            return None;
        }
        let mut result = [0; 3];
        for i in 0..3 {
            if matches!(lower[i], 0 | 255) || matches!(upper[i], 0 | 255) {
                return None;
            }
            let delta =
                lower[i].abs_diff(upper[i]) as u16 * self.offset_mhz as u16 / self.width_mhz as u16;
            result[i] = if lower[i] < upper[i] {
                lower[i] + delta as u8
            } else {
                lower[i] - delta as u8
            };
        }
        Some(result)
    }
}

pub fn targets_from_table(table: &[u8], frequency_hz: u32) -> Option<[u8; 3]> {
    let w = window(frequency_hz)?;
    let lower = (w.lower_address - TABLE_BASE) as usize;
    let upper = (w.upper_address - TABLE_BASE) as usize;
    w.targets(
        table.get(lower..lower + 3)?.try_into().ok()?,
        table.get(upper..upper + 3)?.try_into().ok()?,
    )
}

/// `power` uses stock ordering:0Low,1Mid,2High. Factory gain is C4C3.
pub fn pa_word(target: u8, power: u8, factory_gain: u8) -> Option<u16> {
    if power > 2 || matches!(target, 0 | 255) || factory_gain > 0x3f {
        return None;
    }
    let gain = if power < 2 { 0x20 } else { factory_gain };
    Some((target as u16) << 8 | gain as u16 | 0x80)
}

#[cfg(test)]
mod tests {
    use super::*;
    const TABLE: &[u8] = include_bytes!("../tests/pro_pa_factory.bin");

    #[test]
    fn matches_emulated_stock_machine_code_across_bands_and_boundaries() {
        let mut count = 0;
        for line in include_str!("../tests/stock_pa_vectors.tsv")
            .lines()
            .skip(1)
        {
            let mut cols = line.split_whitespace();
            let hz = cols.next().unwrap().parse::<u32>().unwrap();
            let targets = targets_from_table(TABLE, hz).unwrap();
            for value in targets {
                assert_eq!(value, cols.next().unwrap().parse::<u8>().unwrap(), "{hz}");
            }
            for (power, value) in targets.into_iter().enumerate() {
                assert_eq!(
                    pa_word(value, power as u8, 0x3f),
                    Some(cols.next().unwrap().parse::<u16>().unwrap()),
                    "{hz}"
                );
            }
            count += 1;
        }
        assert!(count > 1500);
    }

    #[test]
    fn rejects_gaps_corrupt_tables_invalid_levels_and_gain() {
        for hz in [
            0,
            135999999,
            174000001,
            199999999,
            260000001,
            349999999,
            399000001,
            399999999,
            520000001,
            u32::MAX,
        ] {
            assert_eq!(window(hz), None);
        }
        assert_eq!(targets_from_table(&[], 150000000), None);
        assert_eq!(targets_from_table(&[255; TABLE_BYTES], 150000000), None);
        assert_eq!(pa_word(100, 3, 0x3f), None);
        assert_eq!(pa_word(255, 0, 0x3f), None);
        assert_eq!(pa_word(100, 0, 0xff), None);
    }
}
