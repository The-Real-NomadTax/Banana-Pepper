//! Desktop presentation parameters for the fingerprinted cabinet executable.
use sha2::{Digest, Sha256};
pub const SHA256: &str = "00c4c81455ff8c44ee50352a04565cfae125acff38911af1fdada4d3469257e3";
pub fn transform(mut bytes: Vec<u8>, resolution: (u32, u32)) -> Result<Vec<u8>, String> {
    if format!("{:x}", Sha256::digest(&bytes)) != SHA256 {
        return Err("Unrecognized H2Overdrive executable; no patches applied".into());
    }
    for (address, offset) in [
        (0x4dc1ecusize, 0x170u32),
        (0x4dc1f8, 0x178),
        (0x4dc1fe, 0x17c),
        (0x4dc204, 0x180),
    ] {
        let at = address - 0x400000;
        let mut expected = vec![0x89, 0x9f];
        expected.extend(offset.to_le_bytes());
        if bytes.get(at..at + 6) != Some(expected.as_slice()) {
            return Err(format!(
                "Incompatible H2Overdrive cabinet defaults at {address:#x}"
            ));
        }
    }
    for (address, expected) in [
        (0x501b78usize, &[0xe8, 0x57, 0xee, 0x12, 0][..]),
        (0x4014a0, &[0x89, 0x74, 0x24, 0x3c][..]),
        (0x4014ab, &[0xc7, 0x44, 0x24, 0x10, 0x50, 0x05, 0, 0][..]),
        (0x4014c7, &[0x89, 0x44, 0x24, 0x20][..]),
        (0x4014e3, &[0xc7, 0x44, 0x24, 0x40, 0x3c, 0, 0, 0][..]),
        (0x4014b3, &[0xc7, 0x44, 0x24, 0x14, 0, 3, 0, 0][..]),
    ] {
        let at = address - 0x400000;
        if bytes.get(at..at + expected.len()) != Some(expected) {
            return Err(format!(
                "Incompatible H2Overdrive graphics instructions at {address:#x}"
            ));
        }
    }
    // Bink expects IDirectSound, whereas FMOD's selected desktop output may
    // expose a different interface. Leave the initialized null handle so Bink
    // opens its own DirectSound device instead of casting FMOD's output.
    bytes[0x101b78..0x101b7d].copy_from_slice(&[0x83, 0xc4, 8, 0x90, 0x90]);
    // Enable the build's own no-JAMMA/no-FFB/no-watchdog/no-dongle desktop
    // policies. EBP is explicitly set to one immediately above these stores.
    for at in [0xdc1ed, 0xdc1f9, 0xdc1ff, 0xdc205] {
        bytes[at] = 0xaf;
    }
    // The cabinet requests an exclusive 1360x768 mode. Desktop sessions use
    // a windowed D3D device; Wine owns the outer fullscreen/windowed desktop.
    bytes[0x14c7..0x14cb].fill(0x90); // Retain zero-initialized D3DMULTISAMPLE_NONE.
    bytes[0x14e7..0x14eb].copy_from_slice(&0u32.to_le_bytes());
    bytes[0x14a1] = 0x7c;
    bytes[0x14af..0x14b3].copy_from_slice(&resolution.0.to_le_bytes());
    bytes[0x14b7..0x14bb].copy_from_slice(&resolution.1.to_le_bytes());
    Ok(bytes)
}
