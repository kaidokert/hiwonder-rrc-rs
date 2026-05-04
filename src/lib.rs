#![no_std]

//! # JetAcker Protocol Library
//!
//! A no_std, Sans-IO implementation of the JetAcker STM32 robot controller protocol.
//!
//! ## Sans-IO Architecture
//!
//! This library follows the Sans-IO pattern, meaning it does NOT perform any I/O operations.
//! Instead, it processes byte slices and returns structured data or bytes to send.
//!
//! The caller is responsible for:
//! - Reading bytes from the serial port and feeding them to `PacketParser`
//! - Writing bytes returned by `encode_packet()` to the serial port
//!
//! ## Example Usage
//!
//! ```no_run
//! use jetacker::{PacketParser, Packet, PacketFunction};
//!
//! let mut parser = PacketParser::new();
//!
//! // Feed bytes from serial port
//! let incoming_bytes = [0xAA, 0x55, 0x06, 0x02, 0x01, 0x01, 0xDC];
//! for byte in incoming_bytes {
//!     if let Some(packet) = parser.feed(byte) {
//!         // Handle received packet
//!         match packet.function {
//!             PacketFunction::Key => { /* Handle button press */ }
//!             _ => {}
//!         }
//!     }
//! }
//! ```

pub mod commands;
mod crc8;
mod encoder;
mod packet;
mod parser;
mod protocol;

pub use commands::*;
pub use crc8::checksum_crc8;
pub use encoder::{encode_packet, encode_packet_array};
pub use packet::{Packet, PacketError, PacketFunction};
pub use parser::{PacketParser, ParserState};
pub use protocol::*;
