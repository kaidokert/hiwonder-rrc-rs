//! Integration tests using JSONL fixtures from Python test suite

use jetacker::{PacketFunction, PacketParser};
use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Deserialize, Serialize)]
struct JsonlPacket {
    ts: f64,
    dir: String,
    data: String,
}

/// Parse hex string to bytes
fn hex_to_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

/// Load JSONL fixture file and return packets
fn load_fixture(name: &str) -> Vec<JsonlPacket> {
    let path = Path::new("../tests/integration/fixtures").join(format!("{}.jsonl", name));
    let file = File::open(&path).expect(&format!("Failed to open fixture: {:?}", path));
    let reader = BufReader::new(file);

    reader
        .lines()
        .map(|line| {
            let line = line.unwrap();
            serde_json::from_str(&line).unwrap()
        })
        .collect()
}

#[test]
fn test_button_press() {
    let packets = load_fixture("button_press");
    assert_eq!(packets.len(), 2);

    let mut parser = PacketParser::new();

    // First packet: button press
    let bytes = hex_to_bytes(&packets[0].data);
    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Key);
    assert_eq!(packet.data_len, 2);
    assert_eq!(packet.data()[0], 1); // Key ID 1
    assert_eq!(packet.data()[1], 1); // Pressed event

    // Second packet: button release
    let bytes = hex_to_bytes(&packets[1].data);
    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Key);
    assert_eq!(packet.data()[1], 0x00); // Event data (0x00 in fixture)
}

#[test]
fn test_button_sequence() {
    let packets = load_fixture("button_sequence");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        assert_eq!(jsonl_packet.dir, "RX");

        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::Key);
                assert_eq!(packet.data_len, 2);
            }
        }
    }

    assert!(parsed_count > 0, "Should parse at least one packet");
}

#[test]
fn test_gamepad_input() {
    let packets = load_fixture("gamepad_input");
    assert_eq!(packets.len(), 1);

    let mut parser = PacketParser::new();
    let bytes = hex_to_bytes(&packets[0].data);

    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Gamepad);
    assert_eq!(packet.data_len, 7);
}

#[test]
fn test_gamepad_all_buttons() {
    let packets = load_fixture("gamepad_all_buttons");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::Gamepad);
            }
        }
    }

    assert_eq!(parsed_count, packets.len());
}

#[test]
fn test_imu_stream() {
    let packets = load_fixture("imu_stream");
    assert_eq!(packets.len(), 10);

    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::Imu);
                assert_eq!(packet.data_len, 24); // 6 floats
            }
        }
    }

    assert_eq!(parsed_count, 10);
}

#[test]
fn test_battery_voltage() {
    let packets = load_fixture("battery_voltage");
    let mut parser = PacketParser::new();

    let bytes = hex_to_bytes(&packets[0].data);
    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Sys);
}

#[test]
fn test_sbus_data() {
    let packets = load_fixture("sbus_data");
    let mut parser = PacketParser::new();

    let bytes = hex_to_bytes(&packets[0].data);
    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Sbus);
    assert_eq!(packet.data_len, 36); // 16 channels + flags
}

#[test]
fn test_sbus_signal_loss() {
    let packets = load_fixture("sbus_signal_loss");
    let mut parser = PacketParser::new();

    let bytes = hex_to_bytes(&packets[0].data);
    let mut parsed = None;
    for byte in bytes {
        if let Some(p) = parser.feed(byte) {
            parsed = Some(p);
        }
    }

    assert!(parsed.is_some());
    let packet = parsed.unwrap();
    assert_eq!(packet.function, PacketFunction::Sbus);

    // Parse SBUS data to check signal loss flag
    use jetacker::SbusData;
    let sbus = SbusData::parse(packet.data()).unwrap();
    assert!(sbus.signal_loss, "Signal loss flag should be set");
}

#[test]
fn test_pwm_servo_response() {
    let packets = load_fixture("pwm_servo_response");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::PwmServo);
            }
        }
    }

    assert_eq!(parsed_count, packets.len());
}

#[test]
fn test_bus_servo_response() {
    let packets = load_fixture("bus_servo_response");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::BusServo);
            }
        }
    }

    assert_eq!(parsed_count, packets.len());
}

#[test]
fn test_bus_servo_advanced_response() {
    let packets = load_fixture("bus_servo_advanced_response");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::BusServo);
            }
        }
    }

    assert_eq!(parsed_count, packets.len());
}

#[test]
fn test_gamepad_buttons() {
    let packets = load_fixture("gamepad_buttons");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(packet) = parser.feed(byte) {
                parsed_count += 1;
                assert_eq!(packet.function, PacketFunction::Gamepad);
            }
        }
    }

    assert_eq!(parsed_count, packets.len());
}

#[test]
fn test_queue_overflow() {
    let packets = load_fixture("queue_overflow");
    let mut parser = PacketParser::new();
    let mut parsed_count = 0;

    for jsonl_packet in &packets {
        let bytes = hex_to_bytes(&jsonl_packet.data);
        for byte in bytes {
            if let Some(_packet) = parser.feed(byte) {
                parsed_count += 1;
            }
        }
    }

    // Should successfully parse all packets (queue overflow is a SDK issue, not parser)
    assert!(parsed_count > 0);
}
