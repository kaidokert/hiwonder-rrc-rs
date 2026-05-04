//! Sans-IO packet parser with 6-state state machine

use crate::crc8::checksum_crc8;
use crate::packet::{MAX_PACKET_DATA_SIZE, PACKET_START_BYTE_1, PACKET_START_BYTE_2};
use crate::packet::{Packet, PacketFunction};

/// Parser state machine states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParserState {
    /// Waiting for first start byte (0xAA)
    StartByte1,
    /// Waiting for second start byte (0x55)
    StartByte2,
    /// Reading function code
    Function,
    /// Reading data length
    Length,
    /// Accumulating data bytes
    Data,
    /// Reading and verifying checksum
    Checksum,
}

/// Sans-IO packet parser
///
/// This parser implements a 6-state state machine that processes bytes one at a time.
/// It does not perform any I/O operations - the caller is responsible for feeding bytes
/// from the serial port.
///
/// # Example
/// ```
/// use jetacker::PacketParser;
///
/// let mut parser = PacketParser::new();
///
/// // Feed bytes one at a time
/// let bytes = [0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC];
/// for byte in bytes {
///     if let Some(packet) = parser.feed(byte) {
///         println!("Received packet: {:?}", packet);
///     }
/// }
/// ```
pub struct PacketParser {
    /// Current parser state
    state: ParserState,
    /// Function code being parsed
    function: u8,
    /// Expected data length
    length: u8,
    /// Data buffer
    data: [u8; MAX_PACKET_DATA_SIZE],
    /// Current data index
    data_index: usize,
    /// Buffer for checksum calculation (function + length + data)
    checksum_buffer: [u8; MAX_PACKET_DATA_SIZE + 2],
    /// Checksum buffer length
    checksum_len: usize,
}

impl PacketParser {
    /// Create a new packet parser
    pub fn new() -> Self {
        Self {
            state: ParserState::StartByte1,
            function: 0,
            length: 0,
            data: [0u8; MAX_PACKET_DATA_SIZE],
            data_index: 0,
            checksum_buffer: [0u8; MAX_PACKET_DATA_SIZE + 2],
            checksum_len: 0,
        }
    }

    /// Feed a single byte to the parser
    ///
    /// # Arguments
    /// * `byte` - The byte to process
    ///
    /// # Returns
    /// * `Some(Packet)` if a complete valid packet was parsed
    /// * `None` if more bytes are needed or packet was invalid
    ///
    /// # Example
    /// ```
    /// use jetacker::PacketParser;
    ///
    /// let mut parser = PacketParser::new();
    /// let packet = parser.feed(0xAA);  // Returns None (need more bytes)
    /// ```
    pub fn feed(&mut self, byte: u8) -> Option<Packet> {
        match self.state {
            ParserState::StartByte1 => {
                if byte == PACKET_START_BYTE_1 {
                    self.state = ParserState::StartByte2;
                }
                // Stay in StartByte1 state if byte doesn't match
                None
            }

            ParserState::StartByte2 => {
                if byte == PACKET_START_BYTE_2 {
                    self.state = ParserState::Function;
                    self.checksum_len = 0;
                } else if byte == PACKET_START_BYTE_1 {
                    // Invalid second byte, but this byte is a start byte 1
                    // Stay in StartByte2 state (we just saw a potential start byte 1)
                    self.state = ParserState::StartByte2;
                } else {
                    // Invalid second byte, reset to start
                    self.state = ParserState::StartByte1;
                }
                None
            }

            ParserState::Function => {
                // Check if function code is valid
                if PacketFunction::from_u8(byte).is_none() {
                    // Invalid function code, reset and check if this is a start byte
                    if byte == PACKET_START_BYTE_1 {
                        self.state = ParserState::StartByte2;
                    } else {
                        self.state = ParserState::StartByte1;
                    }
                    return None;
                }

                self.function = byte;
                self.checksum_buffer[self.checksum_len] = byte;
                self.checksum_len += 1;
                self.state = ParserState::Length;
                None
            }

            ParserState::Length => {
                self.length = byte;
                self.checksum_buffer[self.checksum_len] = byte;
                self.checksum_len += 1;
                self.data_index = 0;

                if self.length == 0 {
                    // No data, go straight to checksum
                    self.state = ParserState::Checksum;
                } else {
                    self.state = ParserState::Data;
                }
                None
            }

            ParserState::Data => {
                self.data[self.data_index] = byte;
                self.checksum_buffer[self.checksum_len] = byte;
                self.checksum_len += 1;
                self.data_index += 1;

                if self.data_index >= self.length as usize {
                    // All data received, move to checksum
                    self.state = ParserState::Checksum;
                }
                None
            }

            ParserState::Checksum => {
                // Calculate expected checksum
                let expected = checksum_crc8(&self.checksum_buffer[..self.checksum_len]);

                // Reset to start state for next packet
                self.state = ParserState::StartByte1;

                if byte != expected {
                    // Invalid checksum, discard packet
                    return None;
                }

                // Valid packet! Parse function and create packet
                let function = match PacketFunction::from_u8(self.function) {
                    Some(f) => f,
                    None => {
                        // Invalid function code, discard packet
                        return None;
                    }
                };

                // Create packet with the parsed data
                match Packet::new(function, &self.data[..self.length as usize]) {
                    Ok(packet) => Some(packet),
                    Err(_) => None,
                }
            }
        }
    }

    /// Reset the parser to initial state
    pub fn reset(&mut self) {
        self.state = ParserState::StartByte1;
        self.function = 0;
        self.length = 0;
        self.data_index = 0;
        self.checksum_len = 0;
    }

    /// Get the current parser state
    pub fn state(&self) -> ParserState {
        self.state
    }
}

impl Default for PacketParser {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parser_button_press() {
        let mut parser = PacketParser::new();

        // Button press packet: AA 55 06 02 01 01 DC
        let bytes = [0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC];

        let mut packet = None;
        for byte in bytes {
            if let Some(p) = parser.feed(byte) {
                packet = Some(p);
            }
        }

        assert!(packet.is_some());
        let packet = packet.unwrap();
        assert_eq!(packet.function, PacketFunction::Key);
        assert_eq!(packet.data_len, 2);
        assert_eq!(packet.data(), &[0x01, 0x01]);
    }

    #[test]
    fn test_parser_invalid_checksum() {
        let mut parser = PacketParser::new();

        // Button press packet with wrong checksum
        let bytes = [0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xFF];

        let mut packet = None;
        for byte in bytes {
            if let Some(p) = parser.feed(byte) {
                packet = Some(p);
            }
        }

        assert!(packet.is_none());
    }

    #[test]
    fn test_parser_empty_data() {
        let mut parser = PacketParser::new();

        // Packet with no data (length = 0)
        // Function 0x01, Length 0x00, Checksum
        let checksum = checksum_crc8(&[0x01, 0x00]);
        let bytes = [0xAA, 0x55, 0x01, 0x00, checksum];

        let mut packet = None;
        for byte in bytes {
            if let Some(p) = parser.feed(byte) {
                packet = Some(p);
            }
        }

        assert!(packet.is_some());
        let packet = packet.unwrap();
        assert_eq!(packet.function, PacketFunction::Led);
        assert_eq!(packet.data_len, 0);
    }

    #[test]
    fn test_parser_mid_packet_reset() {
        let mut parser = PacketParser::new();

        // Start a packet but send garbage in the middle
        let bytes = [0xAA, 0x55, 0xFF, 0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC];

        let mut packet = None;
        for byte in bytes {
            if let Some(p) = parser.feed(byte) {
                packet = Some(p);
            }
        }

        // Should still parse the second valid packet
        assert!(packet.is_some());
        let packet = packet.unwrap();
        assert_eq!(packet.function, PacketFunction::Key);
    }

    #[test]
    fn test_parser_states() {
        let mut parser = PacketParser::new();

        assert_eq!(parser.state(), ParserState::StartByte1);

        parser.feed(0xAA);
        assert_eq!(parser.state(), ParserState::StartByte2);

        parser.feed(0x55);
        assert_eq!(parser.state(), ParserState::Function);

        parser.feed(0x06);
        assert_eq!(parser.state(), ParserState::Length);

        parser.feed(0x02);
        assert_eq!(parser.state(), ParserState::Data);

        parser.feed(0x01);
        assert_eq!(parser.state(), ParserState::Data);

        parser.feed(0x01);
        assert_eq!(parser.state(), ParserState::Checksum);

        parser.feed(0xDC);
        assert_eq!(parser.state(), ParserState::StartByte1);
    }

    #[test]
    fn test_parser_reset() {
        let mut parser = PacketParser::new();

        parser.feed(0xAA);
        parser.feed(0x55);
        parser.feed(0x06);

        assert_eq!(parser.state(), ParserState::Length);

        parser.reset();
        assert_eq!(parser.state(), ParserState::StartByte1);
    }
}
