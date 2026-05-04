//! Packet encoding for transmission

use crate::crc8::checksum_crc8;
use crate::packet::{PACKET_START_BYTE_1, PACKET_START_BYTE_2, Packet};

/// Maximum encoded packet size (2 start bytes + function + length + 255 data + checksum)
pub const MAX_ENCODED_SIZE: usize = 2 + 1 + 1 + 255 + 1;

/// Encode a packet into bytes ready for transmission
///
/// # Arguments
/// * `packet` - The packet to encode
/// * `buffer` - Output buffer to write encoded bytes (must be at least MAX_ENCODED_SIZE)
///
/// # Returns
/// * Number of bytes written to buffer
///
/// # Packet Format
/// ```text
/// [0xAA] [0x55] [Function] [Length] [Data...] [Checksum]
/// ```
///
/// # Example
/// ```
/// use jetacker::{Packet, PacketFunction, encode_packet};
///
/// let packet = Packet::new(PacketFunction::Led, &[0x01, 0x64, 0x00]).unwrap();
/// let mut buffer = [0u8; 260];
/// let len = encode_packet(&packet, &mut buffer);
///
/// assert_eq!(&buffer[..len], &[0xAA, 0x55, 0x01, 0x03, 0x01, 0x64, 0x00, 0x8F]);
/// ```
pub fn encode_packet(packet: &Packet, buffer: &mut [u8]) -> usize {
    let mut idx = 0;

    // Start bytes
    buffer[idx] = PACKET_START_BYTE_1;
    idx += 1;
    buffer[idx] = PACKET_START_BYTE_2;
    idx += 1;

    // Function
    buffer[idx] = packet.function.to_u8();
    idx += 1;

    // Length
    buffer[idx] = packet.data_len;
    idx += 1;

    // Data
    let data = packet.data();
    buffer[idx..idx + data.len()].copy_from_slice(data);
    idx += data.len();

    // Calculate checksum (function + length + data)
    let checksum_start = 2; // After start bytes
    let checksum_data = &buffer[checksum_start..idx];
    let checksum = checksum_crc8(checksum_data);

    // Checksum
    buffer[idx] = checksum;
    idx += 1;

    idx
}

/// Encode a packet into a fixed-size array
///
/// # Arguments
/// * `packet` - The packet to encode
///
/// # Returns
/// * Tuple of (encoded bytes array, length of valid data)
///
/// # Example
/// ```
/// use jetacker::{Packet, PacketFunction, encode_packet_array};
///
/// let packet = Packet::new(PacketFunction::Key, &[0x01, 0x01]).unwrap();
/// let (bytes, len) = encode_packet_array(&packet);
///
/// assert_eq!(&bytes[..len], &[0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC]);
/// ```
pub fn encode_packet_array(packet: &Packet) -> ([u8; MAX_ENCODED_SIZE], usize) {
    let mut buffer = [0u8; MAX_ENCODED_SIZE];
    let len = encode_packet(packet, &mut buffer);
    (buffer, len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::{Packet, PacketFunction};

    #[test]
    fn test_encode_button_press() {
        let packet = Packet::new(PacketFunction::Key, &[0x01, 0x01]).unwrap();
        let mut buffer = [0u8; MAX_ENCODED_SIZE];
        let len = encode_packet(&packet, &mut buffer);

        assert_eq!(len, 7);
        assert_eq!(&buffer[..len], &[0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC]);
    }

    #[test]
    fn test_encode_led_command() {
        let packet = Packet::new(
            PacketFunction::Led,
            &[0x01, 0x64, 0x00, 0xC8, 0x00, 0x03, 0x00],
        )
        .unwrap();

        let mut buffer = [0u8; MAX_ENCODED_SIZE];
        let len = encode_packet(&packet, &mut buffer);

        assert_eq!(len, 12);
        assert_eq!(
            &buffer[..len],
            &[
                0xAA, 0x55, 0x01, 0x07, 0x01, 0x64, 0x00, 0xC8, 0x00, 0x03, 0x00, 0x26
            ]
        );
    }

    #[test]
    fn test_encode_empty_data() {
        let packet = Packet::new(PacketFunction::Led, &[]).unwrap();
        let mut buffer = [0u8; MAX_ENCODED_SIZE];
        let len = encode_packet(&packet, &mut buffer);

        assert_eq!(len, 5);
        assert_eq!(&buffer[..len], &[0xAA, 0x55, 0x01, 0x00, 0xC4]);
    }

    #[test]
    fn test_encode_array() {
        let packet = Packet::new(PacketFunction::Key, &[0x01, 0x01]).unwrap();
        let (bytes, len) = encode_packet_array(&packet);

        assert_eq!(len, 7);
        assert_eq!(&bytes[..len], &[0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC]);
    }

    #[test]
    fn test_roundtrip() {
        use crate::parser::PacketParser;

        // Create a packet
        let original = Packet::new(PacketFunction::Gamepad, &[0x00, 0x01, 0x07]).unwrap();

        // Encode it
        let mut buffer = [0u8; MAX_ENCODED_SIZE];
        let len = encode_packet(&original, &mut buffer);

        // Parse it back
        let mut parser = PacketParser::new();
        let mut parsed = None;
        for byte in &buffer[..len] {
            if let Some(p) = parser.feed(*byte) {
                parsed = Some(p);
            }
        }

        // Should match
        assert!(parsed.is_some());
        let parsed = parsed.unwrap();
        assert_eq!(parsed.function, original.function);
        assert_eq!(parsed.data(), original.data());
    }
}
