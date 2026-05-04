//! Protocol-specific data structures and parsers

/// Button/key event types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum KeyEvent {
    /// Button pressed
    Pressed = 0x01,
    /// Button long press
    LongPress = 0x02,
    /// Button long press repeat
    LongPressRepeat = 0x04,
    /// Button released from long press
    ReleaseFromLongPress = 0x08,
    /// Button released from short press
    ReleaseFromShortPress = 0x10,
    /// Single click
    Click = 0x20,
    /// Double click
    DoubleClick = 0x40,
    /// Triple click
    TripleClick = 0x80,
}

impl KeyEvent {
    /// Convert byte to KeyEvent
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x01 => Some(Self::Pressed),
            0x02 => Some(Self::LongPress),
            0x04 => Some(Self::LongPressRepeat),
            0x08 => Some(Self::ReleaseFromLongPress),
            0x10 => Some(Self::ReleaseFromShortPress),
            0x20 => Some(Self::Click),
            0x40 => Some(Self::DoubleClick),
            0x80 => Some(Self::TripleClick),
            _ => None,
        }
    }
}

/// Button/key state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyState {
    /// Key ID (1 or 2 for buttons on the board)
    pub key_id: u8,
    /// Key event type
    pub event: KeyEvent,
}

impl KeyState {
    /// Parse key state from packet data
    ///
    /// # Arguments
    /// * `data` - Packet data (should be 2 bytes: [key_id, event])
    ///
    /// # Returns
    /// * `Some(KeyState)` if valid, `None` otherwise
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() != 2 {
            return None;
        }

        let event = KeyEvent::from_u8(data[1])?;

        Some(Self {
            key_id: data[0],
            event,
        })
    }
}

/// IMU data (accelerometer + gyroscope)
///
/// # Hardware
/// - Sensor: MPU6050 (6-axis IMU, no magnetometer)
/// - Accel Range: ±4g
/// - Gyro Range: ±2000°/s
/// - Sample Rate: 100Hz
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImuData {
    /// Acceleration X-axis (g, gravity units where 1g ≈ 9.81 m/s²)
    pub ax: f32,
    /// Acceleration Y-axis (g, gravity units where 1g ≈ 9.81 m/s²)
    pub ay: f32,
    /// Acceleration Z-axis (g, gravity units where 1g ≈ 9.81 m/s²)
    pub az: f32,
    /// Gyroscope X-axis (degrees per second)
    pub gx: f32,
    /// Gyroscope Y-axis (degrees per second)
    pub gy: f32,
    /// Gyroscope Z-axis (degrees per second)
    pub gz: f32,
}

impl ImuData {
    /// Parse IMU data from packet data
    ///
    /// # Arguments
    /// * `data` - Packet data (should be 24 bytes: 6 x f32 little-endian)
    ///
    /// # Returns
    /// * `Some(ImuData)` if valid, `None` otherwise
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() != 24 {
            return None;
        }

        // Parse 6 float32 values (little-endian)
        let ax = f32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let ay = f32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let az = f32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        let gx = f32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        let gy = f32::from_le_bytes([data[16], data[17], data[18], data[19]]);
        let gz = f32::from_le_bytes([data[20], data[21], data[22], data[23]]);

        Some(Self {
            ax,
            ay,
            az,
            gx,
            gy,
            gz,
        })
    }

    /// Convert acceleration to m/s² (SI units)
    ///
    /// # Returns
    /// * `(ax_mps2, ay_mps2, az_mps2)` in meters per second squared
    pub fn accel_mps2(&self) -> (f32, f32, f32) {
        const G: f32 = 9.80665; // Standard gravity in m/s²
        (self.ax * G, self.ay * G, self.az * G)
    }

    /// Convert gyroscope to rad/s (SI units)
    ///
    /// # Returns
    /// * `(gx_rads, gy_rads, gz_rads)` in radians per second
    pub fn gyro_rads(&self) -> (f32, f32, f32) {
        const DEG_TO_RAD: f32 = core::f32::consts::PI / 180.0;
        (
            self.gx * DEG_TO_RAD,
            self.gy * DEG_TO_RAD,
            self.gz * DEG_TO_RAD,
        )
    }
}

/// Gamepad button masks
pub mod gamepad_buttons {
    pub const L2: u16 = 0x0001;
    pub const R2: u16 = 0x0002;
    pub const SELECT: u16 = 0x0004;
    pub const START: u16 = 0x0008;
    pub const L3: u16 = 0x0020;
    pub const R3: u16 = 0x0040;
    pub const CROSS: u16 = 0x0100;
    pub const CIRCLE: u16 = 0x0200;
    pub const SQUARE: u16 = 0x0800;
    pub const TRIANGLE: u16 = 0x1000;
    pub const L1: u16 = 0x4000;
    pub const R1: u16 = 0x8000;
}

/// Gamepad state
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GamepadState {
    /// Button states (16 buttons)
    /// [0]=Cross, [1]=Circle, [3]=Square, [4]=Triangle,
    /// [6]=L1, [7]=R1, [8]=L2, [9]=R2,
    /// [10]=Select, [11]=Start, [13]=L3, [14]=R3
    pub buttons: [u8; 16],
    /// Analog axes (8 axes, normalized to -1.0 to 1.0)
    /// [0]=lx, [1]=ly, [2]=rx, [3]=ry,
    /// [4]=r2_analog, [5]=l2_analog,
    /// [6]=hat_x, [7]=hat_y
    pub axes: [f32; 8],
}

impl GamepadState {
    /// Parse gamepad state from packet data
    ///
    /// # Arguments
    /// * `data` - Packet data (should be 7 bytes: button_mask(u16) + hat(u8) + lx(i8) + ly(i8) + rx(i8) + ry(i8))
    ///
    /// # Returns
    /// * `Some(GamepadState)` if valid, `None` otherwise
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() != 7 {
            return None;
        }

        let mut state = Self {
            buttons: [0; 16],
            axes: [0.0; 8],
        };

        // Parse button mask (little-endian u16)
        let button_mask = u16::from_le_bytes([data[0], data[1]]);

        // Map button bits to button array
        if button_mask & gamepad_buttons::CROSS != 0 {
            state.buttons[0] = 1;
        }
        if button_mask & gamepad_buttons::CIRCLE != 0 {
            state.buttons[1] = 1;
        }
        if button_mask & gamepad_buttons::SQUARE != 0 {
            state.buttons[3] = 1;
        }
        if button_mask & gamepad_buttons::TRIANGLE != 0 {
            state.buttons[4] = 1;
        }
        if button_mask & gamepad_buttons::L1 != 0 {
            state.buttons[6] = 1;
        }
        if button_mask & gamepad_buttons::R1 != 0 {
            state.buttons[7] = 1;
        }
        if button_mask & gamepad_buttons::L2 != 0 {
            state.buttons[8] = 1;
            state.axes[5] = 1.0; // L2 analog
        }
        if button_mask & gamepad_buttons::R2 != 0 {
            state.buttons[9] = 1;
            state.axes[4] = 1.0; // R2 analog
        }
        if button_mask & gamepad_buttons::SELECT != 0 {
            state.buttons[10] = 1;
        }
        if button_mask & gamepad_buttons::START != 0 {
            state.buttons[11] = 1;
        }
        if button_mask & gamepad_buttons::L3 != 0 {
            state.buttons[13] = 1;
        }
        if button_mask & gamepad_buttons::R3 != 0 {
            state.buttons[14] = 1;
        }

        // Parse hat (D-pad)
        let hat = data[2];
        match hat {
            9 => state.axes[6] = 1.0,   // Right
            13 => state.axes[6] = -1.0, // Left
            11 => state.axes[7] = -1.0, // Up
            15 => state.axes[7] = 1.0,  // Down
            _ => {}
        }

        // Parse analog sticks (signed bytes)
        let lx = data[3] as i8;
        let ly = data[4] as i8;
        let rx = data[5] as i8;
        let ry = data[6] as i8;

        // Normalize to -1.0 to 1.0 (note: inverted for lx and rx)
        state.axes[0] = if lx > 0 {
            -(lx as f32) / 127.0
        } else if lx < 0 {
            -(lx as f32) / 128.0
        } else {
            0.0
        };

        state.axes[1] = if ly > 0 {
            (ly as f32) / 127.0
        } else if ly < 0 {
            (ly as f32) / 128.0
        } else {
            0.0
        };

        state.axes[2] = if rx > 0 {
            -(rx as f32) / 127.0
        } else if rx < 0 {
            -(rx as f32) / 128.0
        } else {
            0.0
        };

        state.axes[3] = if ry > 0 {
            (ry as f32) / 127.0
        } else if ry < 0 {
            (ry as f32) / 128.0
        } else {
            0.0
        };

        Some(state)
    }
}

/// SBUS RC control data
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SbusData {
    /// 16 RC channels (typically 172-1811 range)
    pub channels: [i16; 16],
    /// Digital channel 17
    pub channel_17: bool,
    /// Digital channel 18
    pub channel_18: bool,
    /// Signal loss flag
    pub signal_loss: bool,
    /// Fail-safe flag
    pub fail_safe: bool,
}

impl SbusData {
    /// Parse SBUS data from packet data
    ///
    /// # Arguments
    /// * `data` - Packet data (should be 36 bytes: 16xi16 + 4xu8)
    ///
    /// # Returns
    /// * `Some(SbusData)` if valid, `None` otherwise
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() != 36 {
            return None;
        }

        let mut channels = [0i16; 16];

        // Parse 16 channels (little-endian i16)
        for i in 0..16 {
            let offset = i * 2;
            channels[i] = i16::from_le_bytes([data[offset], data[offset + 1]]);
        }

        // Parse flags
        let channel_17 = data[32] != 0;
        let channel_18 = data[33] != 0;
        let signal_loss = data[34] != 0;
        let fail_safe = data[35] != 0;

        Some(Self {
            channels,
            channel_17,
            channel_18,
            signal_loss,
            fail_safe,
        })
    }
}

/// Battery voltage reading
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BatteryVoltage {
    /// Voltage in millivolts (mV)
    pub voltage_mv: u16,
}

impl BatteryVoltage {
    /// Parse battery voltage from packet data
    ///
    /// # Arguments
    /// * `data` - Packet data (should be at least 3 bytes: [0x04, voltage_low, voltage_high])
    ///
    /// # Returns
    /// * `Some(BatteryVoltage)` if valid, `None` otherwise
    pub fn parse(data: &[u8]) -> Option<Self> {
        if data.len() < 3 || data[0] != 0x04 {
            return None;
        }

        let voltage_mv = u16::from_le_bytes([data[1], data[2]]);

        Some(Self { voltage_mv })
    }

    /// Get voltage in volts
    pub fn voltage_v(&self) -> f32 {
        self.voltage_mv as f32 / 1000.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_key_state_parse() {
        let data = [0x01, 0x01]; // Key 1, Pressed
        let state = KeyState::parse(&data).unwrap();

        assert_eq!(state.key_id, 1);
        assert_eq!(state.event, KeyEvent::Pressed);
    }

    #[test]
    fn test_imu_parse() {
        // Create test data with known float values
        let mut data = [0u8; 24];
        data[0..4].copy_from_slice(&1.0f32.to_le_bytes());
        data[4..8].copy_from_slice(&2.0f32.to_le_bytes());
        data[8..12].copy_from_slice(&3.0f32.to_le_bytes());
        data[12..16].copy_from_slice(&4.0f32.to_le_bytes());
        data[16..20].copy_from_slice(&5.0f32.to_le_bytes());
        data[20..24].copy_from_slice(&6.0f32.to_le_bytes());

        let imu = ImuData::parse(&data).unwrap();

        assert_eq!(imu.ax, 1.0);
        assert_eq!(imu.ay, 2.0);
        assert_eq!(imu.az, 3.0);
        assert_eq!(imu.gx, 4.0);
        assert_eq!(imu.gy, 5.0);
        assert_eq!(imu.gz, 6.0);
    }

    #[test]
    fn test_gamepad_parse() {
        // Button mask: 0x0100 (Cross button)
        // Hat: 7 (neutral)
        // Sticks: lx=64, ly=-64, rx=0, ry=0
        let data = [0x00, 0x01, 0x07, 0x40, 0xC0, 0x00, 0x00];

        let gamepad = GamepadState::parse(&data).unwrap();

        assert_eq!(gamepad.buttons[0], 1); // Cross pressed
        assert_eq!(gamepad.buttons[1], 0); // Circle not pressed

        // Check analog stick values (approximately)
        assert!(gamepad.axes[0] < -0.4 && gamepad.axes[0] > -0.6); // lx ≈ -0.5
        assert!(gamepad.axes[1] < -0.4 && gamepad.axes[1] > -0.6); // ly ≈ -0.5
    }

    #[test]
    fn test_sbus_parse() {
        let mut data = [0u8; 36];

        // Set first channel to 1000
        data[0..2].copy_from_slice(&1000i16.to_le_bytes());
        // Set signal loss flag
        data[34] = 1;

        let sbus = SbusData::parse(&data).unwrap();

        assert_eq!(sbus.channels[0], 1000);
        assert_eq!(sbus.signal_loss, true);
        assert_eq!(sbus.fail_safe, false);
    }

    #[test]
    fn test_battery_parse() {
        let data = [0x04, 0xE8, 0x03]; // 0x03E8 = 1000 mV = 1.0V

        let battery = BatteryVoltage::parse(&data).unwrap();

        assert_eq!(battery.voltage_mv, 1000);
        assert_eq!(battery.voltage_v(), 1.0);
    }
}
