use pro_hardware_core::boot_tune::STARTUP_TUNE;
fn main() {
    let out = std::env::args().nth(1).expect("output .bin path");
    let bytes: Vec<u8> = STARTUP_TUNE.iter().flat_map(|&(pitch, duration)| [pitch, duration]).collect();
    std::fs::write(out, bytes).unwrap();
}
