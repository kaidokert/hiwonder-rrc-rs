use std::io::{self, Read, Write};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use clap::{Parser, Subcommand};
use jetacker::{
    BatteryVoltage, BusServoPosition, GamepadState, ImuData, MotorSpeed, Packet, PacketFunction,
    PacketParser, PwmServoPosition, bus_servo_disable_torque, bus_servo_enable_torque,
    bus_servo_set_position, bus_servo_stop, encode_packet, motor_set_speeds, motor_stop_all,
    pwm_servo_set_position,
};

#[cfg(feature = "tui")]
#[path = "tui_app.rs"]
mod tui_app;

#[derive(Parser)]
#[command(name = "jetacker-cli", about = "JetAcker robot controller CLI")]
struct Cli {
    /// Serial port path
    #[arg(long, default_value = "/dev/rrc")]
    port: String,

    /// Baud rate
    #[arg(long, default_value_t = 1_000_000)]
    baud: u32,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Stream IMU data (accelerometer + gyroscope)
    Imu,
    /// Stream battery voltage
    Battery,
    /// Stream gamepad input
    Gamepad,
    /// Control motors
    Motor {
        /// Set motor speeds as id:speed pairs (e.g. 1:0.5,2:-0.3). IDs are 1-indexed.
        #[arg(long)]
        speeds: Option<String>,
        /// Stop all motors
        #[arg(long)]
        stop: bool,
    },
    /// Control PWM servos
    PwmServo {
        /// Servo ID (1-4)
        #[arg(long)]
        id: u8,
        /// Pulse width in microseconds (500-2500)
        #[arg(long)]
        pulse: u16,
        /// Duration in milliseconds
        #[arg(long, default_value_t = 500)]
        duration: u16,
    },
    /// Live TUI dashboard showing all board data
    #[cfg(feature = "tui")]
    Tui,
    /// Control bus servos
    BusServo {
        /// Servo ID
        #[arg(long)]
        id: u8,
        /// Target position (0-1000)
        #[arg(long)]
        position: Option<u16>,
        /// Duration in milliseconds (for position commands)
        #[arg(long, default_value_t = 1000)]
        duration: u16,
        /// Enable or disable torque (on/off)
        #[arg(long)]
        torque: Option<String>,
        /// Stop the servo
        #[arg(long)]
        stop: bool,
    },
}

/// Parse "1:0.5,2:-0.3" into MotorSpeed vec (converts 1-indexed to 0-indexed)
fn parse_motor_speeds(s: &str) -> Result<Vec<MotorSpeed>, String> {
    s.split(',')
        .map(|pair| {
            let parts: Vec<&str> = pair.split(':').collect();
            if parts.len() != 2 {
                return Err(format!("invalid motor pair: {pair}"));
            }
            let id: u8 = parts[0]
                .parse()
                .map_err(|_| format!("invalid motor id: {}", parts[0]))?;
            if id == 0 {
                return Err("motor IDs are 1-indexed".to_string());
            }
            let speed: f32 = parts[1]
                .parse()
                .map_err(|_| format!("invalid speed: {}", parts[1]))?;
            Ok(MotorSpeed { id: id - 1, speed })
        })
        .collect()
}

/// Send a packet over serial
fn send_packet(port: &mut Box<dyn serialport::SerialPort>, pkt: &Packet) -> io::Result<()> {
    let mut buf = [0u8; 260];
    let len = encode_packet(pkt, &mut buf);
    port.write_all(&buf[..len])?;
    port.flush()
}

/// Spawn reader thread that feeds bytes into PacketParser and sends Packets over channel
fn spawn_reader(mut port: Box<dyn serialport::SerialPort>) -> mpsc::Receiver<Packet> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut parser = PacketParser::new();
        let mut byte = [0u8; 1];
        loop {
            match port.read(&mut byte) {
                Ok(1) => {
                    if let Some(pkt) = parser.feed(byte[0]) {
                        if tx.send(pkt).is_err() {
                            break;
                        }
                    }
                }
                Ok(_) => {}
                Err(ref e) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(_) => break,
            }
        }
    });
    rx
}

fn stream_imu(rx: &mpsc::Receiver<Packet>) {
    println!("Streaming IMU data (Ctrl+C to stop)...");
    for pkt in rx {
        if pkt.function == PacketFunction::Imu {
            if let Some(imu) = ImuData::parse(pkt.data()) {
                println!(
                    "accel: ({:+.3}, {:+.3}, {:+.3}) g  gyro: ({:+.1}, {:+.1}, {:+.1}) deg/s",
                    imu.ax, imu.ay, imu.az, imu.gx, imu.gy, imu.gz
                );
            }
        }
    }
}

fn stream_battery(rx: &mpsc::Receiver<Packet>) {
    println!("Streaming battery voltage (Ctrl+C to stop)...");
    for pkt in rx {
        if pkt.function == PacketFunction::Sys {
            if let Some(batt) = BatteryVoltage::parse(pkt.data()) {
                println!(
                    "battery: {:.2} V ({} mV)",
                    batt.voltage_v(),
                    batt.voltage_mv
                );
            }
        }
    }
}

fn stream_gamepad(rx: &mpsc::Receiver<Packet>) {
    println!("Streaming gamepad input (Ctrl+C to stop)...");
    for pkt in rx {
        if pkt.function == PacketFunction::Gamepad {
            if let Some(gp) = GamepadState::parse(pkt.data()) {
                let pressed: Vec<usize> = gp
                    .buttons
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v != 0)
                    .map(|(i, _)| i)
                    .collect();
                println!(
                    "axes: [{:+.2}, {:+.2}, {:+.2}, {:+.2}] hat: [{:+.1}, {:+.1}] buttons: {:?}",
                    gp.axes[0], gp.axes[1], gp.axes[2], gp.axes[3], gp.axes[6], gp.axes[7], pressed,
                );
            }
        }
    }
}

fn main() {
    let cli = Cli::parse();

    match &cli.command {
        // TX-only commands: open port, send, exit
        Command::Motor { speeds, stop } => {
            let pkt = if *stop {
                motor_stop_all().expect("failed to build stop packet")
            } else if let Some(s) = speeds {
                let parsed = parse_motor_speeds(s).unwrap_or_else(|e| {
                    eprintln!("Error: {e}");
                    std::process::exit(1);
                });
                motor_set_speeds(&parsed).expect("failed to build motor packet")
            } else {
                eprintln!("Error: specify --speeds or --stop");
                std::process::exit(1);
            };

            let mut port = serialport::new(&cli.port, cli.baud)
                .timeout(Duration::from_millis(100))
                .open()
                .unwrap_or_else(|e| {
                    eprintln!("Failed to open {}: {e}", cli.port);
                    std::process::exit(1);
                });
            send_packet(&mut port, &pkt).expect("failed to send");
            println!("Sent motor command");
        }

        Command::PwmServo {
            id,
            pulse,
            duration,
        } => {
            let pkt = pwm_servo_set_position(
                *duration,
                &[PwmServoPosition {
                    id: *id,
                    pulse: *pulse,
                }],
            )
            .expect("failed to build PWM servo packet");

            let mut port = serialport::new(&cli.port, cli.baud)
                .timeout(Duration::from_millis(100))
                .open()
                .unwrap_or_else(|e| {
                    eprintln!("Failed to open {}: {e}", cli.port);
                    std::process::exit(1);
                });
            send_packet(&mut port, &pkt).expect("failed to send");
            println!("Sent PWM servo command: id={id} pulse={pulse} duration={duration}ms");
        }

        Command::BusServo {
            id,
            position,
            duration,
            torque,
            stop,
        } => {
            let pkt = if *stop {
                bus_servo_stop(&[*id]).expect("failed to build bus servo stop packet")
            } else if let Some(t) = torque {
                match t.as_str() {
                    "on" => {
                        bus_servo_enable_torque(*id).expect("failed to build enable torque packet")
                    }
                    "off" => bus_servo_disable_torque(*id)
                        .expect("failed to build disable torque packet"),
                    _ => {
                        eprintln!("Error: --torque must be 'on' or 'off'");
                        std::process::exit(1);
                    }
                }
            } else if let Some(pos) = position {
                bus_servo_set_position(
                    *duration,
                    &[BusServoPosition {
                        id: *id,
                        position: *pos,
                    }],
                )
                .expect("failed to build bus servo position packet")
            } else {
                eprintln!("Error: specify --position, --torque, or --stop");
                std::process::exit(1);
            };

            let mut port = serialport::new(&cli.port, cli.baud)
                .timeout(Duration::from_millis(100))
                .open()
                .unwrap_or_else(|e| {
                    eprintln!("Failed to open {}: {e}", cli.port);
                    std::process::exit(1);
                });
            send_packet(&mut port, &pkt).expect("failed to send");
            println!("Sent bus servo command");
        }

        // TUI dashboard: open port, split into reader + writer, run TUI
        #[cfg(feature = "tui")]
        Command::Tui => {
            let port = serialport::new(&cli.port, cli.baud)
                .timeout(Duration::from_millis(100))
                .open()
                .unwrap_or_else(|e| {
                    eprintln!("Failed to open {}: {e}", cli.port);
                    std::process::exit(1);
                });

            let tx_port = port.try_clone().unwrap_or_else(|e| {
                eprintln!("Failed to clone serial port: {e}");
                std::process::exit(1);
            });

            let rx = spawn_reader(port);
            let mut app = tui_app::TuiApp::new();
            app.run(rx, tx_port).unwrap_or_else(|e| {
                eprintln!("TUI error: {e}");
                std::process::exit(1);
            });
        }

        // Streaming commands: open port, clone for reader thread, stream
        Command::Imu | Command::Battery | Command::Gamepad => {
            let port = serialport::new(&cli.port, cli.baud)
                .timeout(Duration::from_millis(100))
                .open()
                .unwrap_or_else(|e| {
                    eprintln!("Failed to open {}: {e}", cli.port);
                    std::process::exit(1);
                });

            let rx = spawn_reader(port);

            match &cli.command {
                Command::Imu => stream_imu(&rx),
                Command::Battery => stream_battery(&rx),
                Command::Gamepad => stream_gamepad(&rx),
                _ => unreachable!(),
            }
        }
    }
}
