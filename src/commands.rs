//! TX command builders for the JetAcker protocol
//!
//! Each function builds a `Packet` ready for encoding with `encode_packet()`.

use crate::packet::{Packet, PacketError, PacketFunction};

/// Motor speed parameter (id is 0-indexed on the wire)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotorSpeed {
    /// Motor ID (0-indexed)
    pub id: u8,
    /// Speed as a float (-1.0 to 1.0 typical)
    pub speed: f32,
}

/// PWM servo position parameter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PwmServoPosition {
    /// Servo ID (1-4)
    pub id: u8,
    /// Pulse width in microseconds (500-2500 typical)
    pub pulse: u16,
}

/// Bus servo position parameter
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusServoPosition {
    /// Servo ID
    pub id: u8,
    /// Position (0-1000 typical)
    pub position: u16,
}

/// Build a motor set speeds command.
///
/// Wire format: `[0x01, count, {id(u8), speed(f32 LE)}...]`
/// PacketFunction: Motor (0x03)
pub fn motor_set_speeds(speeds: &[MotorSpeed]) -> Result<Packet, PacketError> {
    let mut buf = [0u8; 255];
    buf[0] = 0x01;
    buf[1] = speeds.len() as u8;
    let mut offset = 2;
    for s in speeds {
        buf[offset] = s.id;
        offset += 1;
        let bytes = s.speed.to_le_bytes();
        buf[offset..offset + 4].copy_from_slice(&bytes);
        offset += 4;
    }
    Packet::new(PacketFunction::Motor, &buf[..offset])
}

/// Build a motor stop all command.
///
/// Wire format: `[0x03, 0x04, 0x00, 0x01, 0x02, 0x03]` (stop motors 0-3)
/// PacketFunction: Motor (0x03)
pub fn motor_stop_all() -> Result<Packet, PacketError> {
    let data = [0x03, 0x04, 0x00, 0x01, 0x02, 0x03];
    Packet::new(PacketFunction::Motor, &data)
}

/// Build a PWM servo set position command.
///
/// Wire format: `[0x01, dur_lo, dur_hi, count, {id(u8), pulse(u16 LE)}...]`
/// PacketFunction: PwmServo (0x04)
pub fn pwm_servo_set_position(
    duration_ms: u16,
    positions: &[PwmServoPosition],
) -> Result<Packet, PacketError> {
    let mut buf = [0u8; 255];
    buf[0] = 0x01;
    buf[1] = (duration_ms & 0xFF) as u8;
    buf[2] = (duration_ms >> 8) as u8;
    buf[3] = positions.len() as u8;
    let mut offset = 4;
    for p in positions {
        buf[offset] = p.id;
        offset += 1;
        let bytes = p.pulse.to_le_bytes();
        buf[offset..offset + 2].copy_from_slice(&bytes);
        offset += 2;
    }
    Packet::new(PacketFunction::PwmServo, &buf[..offset])
}

/// Build a bus servo set position command.
///
/// Wire format: `[0x01, dur_lo, dur_hi, count, {id(u8), pos(u16 LE)}...]`
/// PacketFunction: BusServo (0x05)
pub fn bus_servo_set_position(
    duration_ms: u16,
    positions: &[BusServoPosition],
) -> Result<Packet, PacketError> {
    let mut buf = [0u8; 255];
    buf[0] = 0x01;
    buf[1] = (duration_ms & 0xFF) as u8;
    buf[2] = (duration_ms >> 8) as u8;
    buf[3] = positions.len() as u8;
    let mut offset = 4;
    for p in positions {
        buf[offset] = p.id;
        offset += 1;
        let bytes = p.position.to_le_bytes();
        buf[offset..offset + 2].copy_from_slice(&bytes);
        offset += 2;
    }
    Packet::new(PacketFunction::BusServo, &buf[..offset])
}

/// Build a bus servo enable torque command.
///
/// Wire format: `[0x0B, id]`
/// PacketFunction: BusServo (0x05)
pub fn bus_servo_enable_torque(id: u8) -> Result<Packet, PacketError> {
    Packet::new(PacketFunction::BusServo, &[0x0B, id])
}

/// Build a bus servo disable torque command.
///
/// Wire format: `[0x0C, id]`
/// PacketFunction: BusServo (0x05)
pub fn bus_servo_disable_torque(id: u8) -> Result<Packet, PacketError> {
    Packet::new(PacketFunction::BusServo, &[0x0C, id])
}

/// Build a bus servo stop command.
///
/// Wire format: `[0x03, count, ids...]`
/// PacketFunction: BusServo (0x05)
pub fn bus_servo_stop(ids: &[u8]) -> Result<Packet, PacketError> {
    let mut buf = [0u8; 255];
    buf[0] = 0x03;
    buf[1] = ids.len() as u8;
    buf[2..2 + ids.len()].copy_from_slice(ids);
    Packet::new(PacketFunction::BusServo, &buf[..2 + ids.len()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoder::encode_packet_array;
    use crate::parser::PacketParser;

    #[test]
    fn test_motor_set_speeds_single() {
        let pkt = motor_set_speeds(&[MotorSpeed { id: 0, speed: 0.5 }]).unwrap();
        assert_eq!(pkt.function, PacketFunction::Motor);
        let d = pkt.data();
        assert_eq!(d[0], 0x01); // sub-command
        assert_eq!(d[1], 1); // count
        assert_eq!(d[2], 0); // motor id
        assert_eq!(&d[3..7], &0.5f32.to_le_bytes());
    }

    #[test]
    fn test_motor_set_speeds_multiple() {
        let pkt = motor_set_speeds(&[
            MotorSpeed { id: 0, speed: 1.0 },
            MotorSpeed { id: 1, speed: -1.0 },
        ])
        .unwrap();
        let d = pkt.data();
        assert_eq!(d[0], 0x01);
        assert_eq!(d[1], 2);
        assert_eq!(d[2], 0);
        assert_eq!(&d[3..7], &1.0f32.to_le_bytes());
        assert_eq!(d[7], 1);
        assert_eq!(&d[8..12], &(-1.0f32).to_le_bytes());
    }

    #[test]
    fn test_motor_stop_all() {
        let pkt = motor_stop_all().unwrap();
        assert_eq!(pkt.function, PacketFunction::Motor);
        assert_eq!(pkt.data(), &[0x03, 0x04, 0x00, 0x01, 0x02, 0x03]);
    }

    #[test]
    fn test_pwm_servo_set_position() {
        let pkt = pwm_servo_set_position(500, &[PwmServoPosition { id: 1, pulse: 1500 }]).unwrap();
        assert_eq!(pkt.function, PacketFunction::PwmServo);
        let d = pkt.data();
        assert_eq!(d[0], 0x01);
        // 500 = 0x01F4
        assert_eq!(d[1], 0xF4);
        assert_eq!(d[2], 0x01);
        assert_eq!(d[3], 1); // count
        assert_eq!(d[4], 1); // servo id
        // 1500 = 0x05DC
        assert_eq!(d[5], 0xDC);
        assert_eq!(d[6], 0x05);
    }

    #[test]
    fn test_pwm_servo_multiple() {
        let pkt = pwm_servo_set_position(
            1000,
            &[
                PwmServoPosition { id: 1, pulse: 1500 },
                PwmServoPosition { id: 2, pulse: 1000 },
            ],
        )
        .unwrap();
        let d = pkt.data();
        assert_eq!(d[3], 2); // count
        assert_eq!(d[4], 1); // servo 1
        assert_eq!(u16::from_le_bytes([d[5], d[6]]), 1500);
        assert_eq!(d[7], 2); // servo 2
        assert_eq!(u16::from_le_bytes([d[8], d[9]]), 1000);
    }

    #[test]
    fn test_bus_servo_set_position() {
        let pkt = bus_servo_set_position(
            1000,
            &[BusServoPosition {
                id: 1,
                position: 500,
            }],
        )
        .unwrap();
        assert_eq!(pkt.function, PacketFunction::BusServo);
        let d = pkt.data();
        assert_eq!(d[0], 0x01);
        // 1000 = 0x03E8
        assert_eq!(d[1], 0xE8);
        assert_eq!(d[2], 0x03);
        assert_eq!(d[3], 1);
        assert_eq!(d[4], 1);
        assert_eq!(u16::from_le_bytes([d[5], d[6]]), 500);
    }

    #[test]
    fn test_bus_servo_enable_torque() {
        let pkt = bus_servo_enable_torque(5).unwrap();
        assert_eq!(pkt.function, PacketFunction::BusServo);
        assert_eq!(pkt.data(), &[0x0B, 0x05]);
    }

    #[test]
    fn test_bus_servo_disable_torque() {
        let pkt = bus_servo_disable_torque(5).unwrap();
        assert_eq!(pkt.function, PacketFunction::BusServo);
        assert_eq!(pkt.data(), &[0x0C, 0x05]);
    }

    #[test]
    fn test_bus_servo_stop() {
        let pkt = bus_servo_stop(&[1, 3, 5]).unwrap();
        assert_eq!(pkt.function, PacketFunction::BusServo);
        assert_eq!(pkt.data(), &[0x03, 0x03, 0x01, 0x03, 0x05]);
    }

    #[test]
    fn test_motor_roundtrip() {
        let pkt = motor_set_speeds(&[MotorSpeed { id: 0, speed: 0.75 }]).unwrap();
        let (encoded, len) = encode_packet_array(&pkt);

        let mut parser = PacketParser::new();
        let mut parsed = None;
        for byte in &encoded[..len] {
            if let Some(p) = parser.feed(*byte) {
                parsed = Some(p);
            }
        }
        let parsed = parsed.unwrap();
        assert_eq!(parsed.function, PacketFunction::Motor);
        assert_eq!(parsed.data(), pkt.data());
    }

    #[test]
    fn test_bus_servo_roundtrip() {
        let pkt = bus_servo_set_position(
            500,
            &[
                BusServoPosition {
                    id: 1,
                    position: 500,
                },
                BusServoPosition {
                    id: 2,
                    position: 250,
                },
            ],
        )
        .unwrap();
        let (encoded, len) = encode_packet_array(&pkt);

        let mut parser = PacketParser::new();
        let mut parsed = None;
        for byte in &encoded[..len] {
            if let Some(p) = parser.feed(*byte) {
                parsed = Some(p);
            }
        }
        let parsed = parsed.unwrap();
        assert_eq!(parsed.function, PacketFunction::BusServo);
        assert_eq!(parsed.data(), pkt.data());
    }
}
