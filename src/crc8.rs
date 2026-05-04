//! CRC8 checksum implementation for packet validation

/// CRC8 lookup table for fast checksum calculation
const CRC8_TABLE: [u8; 256] = [
    0, 94, 188, 226, 97, 63, 221, 131, 194, 156, 126, 32, 163, 253, 31, 65, 157, 195, 33, 127, 252,
    162, 64, 30, 95, 1, 227, 189, 62, 96, 130, 220, 35, 125, 159, 193, 66, 28, 254, 160, 225, 191,
    93, 3, 128, 222, 60, 98, 190, 224, 2, 92, 223, 129, 99, 61, 124, 34, 192, 158, 29, 67, 161,
    255, 70, 24, 250, 164, 39, 121, 155, 197, 132, 218, 56, 102, 229, 187, 89, 7, 219, 133, 103,
    57, 186, 228, 6, 88, 25, 71, 165, 251, 120, 38, 196, 154, 101, 59, 217, 135, 4, 90, 184, 230,
    167, 249, 27, 69, 198, 152, 122, 36, 248, 166, 68, 26, 153, 199, 37, 123, 58, 100, 134, 216,
    91, 5, 231, 185, 140, 210, 48, 110, 237, 179, 81, 15, 78, 16, 242, 172, 47, 113, 147, 205, 17,
    79, 173, 243, 112, 46, 204, 146, 211, 141, 111, 49, 178, 236, 14, 80, 175, 241, 19, 77, 206,
    144, 114, 44, 109, 51, 209, 143, 12, 82, 176, 238, 50, 108, 142, 208, 83, 13, 239, 177, 240,
    174, 76, 18, 145, 207, 45, 115, 202, 148, 118, 40, 171, 245, 23, 73, 8, 86, 180, 234, 105, 55,
    213, 139, 87, 9, 235, 181, 54, 104, 138, 212, 149, 203, 41, 119, 244, 170, 72, 22, 233, 183,
    85, 11, 136, 214, 52, 106, 43, 117, 151, 201, 74, 20, 246, 168, 116, 42, 200, 150, 21, 75, 169,
    247, 182, 232, 10, 84, 215, 137, 107, 53,
];

/// Calculate CRC8 checksum for the given data
///
/// # Arguments
/// * `data` - Byte slice to calculate checksum for
///
/// # Returns
/// CRC8 checksum value (0x00 - 0xFF)
///
/// # Example
/// ```
/// use jetacker::checksum_crc8;
///
/// // Checksum for button press packet (function=0x06, length=0x02, data=[0x01, 0x01])
/// let data = [0x06, 0x02, 0x01, 0x01];
/// let checksum = checksum_crc8(&data);
/// assert_eq!(checksum, 0xDC);
/// ```
pub fn checksum_crc8(data: &[u8]) -> u8 {
    let mut check: u8 = 0;
    for &byte in data {
        check = CRC8_TABLE[(check ^ byte) as usize];
    }
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_press_checksum() {
        // Button press packet: function=0x06, length=0x02, data=[0x01, 0x01]
        let data = [0x06, 0x02, 0x01, 0x01];
        assert_eq!(checksum_crc8(&data), 0xDC);
    }

    #[test]
    fn test_button_release_checksum() {
        // Button release packet: function=0x06, length=0x02, data=[0x01, 0x10]
        let data = [0x06, 0x02, 0x01, 0x10];
        assert_eq!(checksum_crc8(&data), 0x1F);
    }

    #[test]
    fn test_led_command_checksum() {
        // LED command: function=0x01, length=0x07, data=[0x01, 0x64, 0x00, 0xC8, 0x00, 0x03, 0x00]
        let data = [0x01, 0x07, 0x01, 0x64, 0x00, 0xC8, 0x00, 0x03, 0x00];
        assert_eq!(checksum_crc8(&data), 0x26);
    }

    #[test]
    fn test_empty_data() {
        assert_eq!(checksum_crc8(&[]), 0);
    }
}
