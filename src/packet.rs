//! Packet structures and types for the JetAcker protocol

/// Maximum packet data size (excluding header and checksum)
pub const MAX_PACKET_DATA_SIZE: usize = 255;

/// Packet start byte 1
pub const PACKET_START_BYTE_1: u8 = 0xAA;

/// Packet start byte 2
pub const PACKET_START_BYTE_2: u8 = 0x55;

/// Packet function codes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PacketFunction {
    /// System/battery status
    Sys = 0x00,
    /// LED control
    Led = 0x01,
    /// Buzzer control
    Buzzer = 0x02,
    /// Motor control
    Motor = 0x03,
    /// PWM servo control (ports 1-4)
    PwmServo = 0x04,
    /// Bus servo control
    BusServo = 0x05,
    /// Button/key events
    Key = 0x06,
    /// IMU data (accelerometer + gyroscope)
    Imu = 0x07,
    /// Gamepad input
    Gamepad = 0x08,
    /// SBUS RC control
    Sbus = 0x09,
    /// OLED display
    Oled = 0x0A,
    /// Invalid/unknown function
    None = 0x0B,
}

impl PacketFunction {
    /// Convert a byte to a PacketFunction
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x00 => Some(Self::Sys),
            0x01 => Some(Self::Led),
            0x02 => Some(Self::Buzzer),
            0x03 => Some(Self::Motor),
            0x04 => Some(Self::PwmServo),
            0x05 => Some(Self::BusServo),
            0x06 => Some(Self::Key),
            0x07 => Some(Self::Imu),
            0x08 => Some(Self::Gamepad),
            0x09 => Some(Self::Sbus),
            0x0A => Some(Self::Oled),
            0x0B => Some(Self::None),
            _ => None,
        }
    }

    /// Convert PacketFunction to byte
    pub fn to_u8(self) -> u8 {
        self as u8
    }
}

/// A complete packet with function and data
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packet {
    /// Packet function code
    pub function: PacketFunction,
    /// Packet data payload (length is implicit from data.len())
    pub data: [u8; MAX_PACKET_DATA_SIZE],
    /// Actual length of valid data in the data array
    pub data_len: u8,
}

impl Packet {
    /// Create a new packet with the given function and data
    ///
    /// # Arguments
    /// * `function` - Packet function code
    /// * `data` - Data payload slice
    ///
    /// # Returns
    /// * `Ok(Packet)` if data fits within MAX_PACKET_DATA_SIZE
    /// * `Err(PacketError::DataTooLarge)` if data is too large
    pub fn new(function: PacketFunction, data: &[u8]) -> Result<Self, PacketError> {
        if data.len() > MAX_PACKET_DATA_SIZE {
            return Err(PacketError::DataTooLarge);
        }

        let mut packet_data = [0u8; MAX_PACKET_DATA_SIZE];
        packet_data[..data.len()].copy_from_slice(data);

        Ok(Self {
            function,
            data: packet_data,
            data_len: data.len() as u8,
        })
    }

    /// Get the data slice (only the valid portion)
    pub fn data(&self) -> &[u8] {
        &self.data[..self.data_len as usize]
    }
}

/// Packet-related errors
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketError {
    /// Invalid checksum
    InvalidChecksum,
    /// Invalid function code
    InvalidFunction,
    /// Data payload too large
    DataTooLarge,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_function_conversion() {
        assert_eq!(PacketFunction::from_u8(0x00), Some(PacketFunction::Sys));
        assert_eq!(PacketFunction::from_u8(0x06), Some(PacketFunction::Key));
        assert_eq!(PacketFunction::from_u8(0x0A), Some(PacketFunction::Oled));
        assert_eq!(PacketFunction::from_u8(0xFF), None);
    }

    #[test]
    fn test_packet_creation() {
        let data = [0x01, 0x02, 0x03];
        let packet = Packet::new(PacketFunction::Key, &data).unwrap();

        assert_eq!(packet.function, PacketFunction::Key);
        assert_eq!(packet.data_len, 3);
        assert_eq!(packet.data(), &[0x01, 0x02, 0x03]);
    }

    #[test]
    fn test_packet_too_large() {
        let data = [0u8; 256];
        let result = Packet::new(PacketFunction::Key, &data);

        assert_eq!(result, Err(PacketError::DataTooLarge));
    }

    #[test]
    fn test_empty_packet() {
        let packet = Packet::new(PacketFunction::Key, &[]).unwrap();

        assert_eq!(packet.data_len, 0);
        assert_eq!(packet.data(), &[]);
    }
}
