use std::io::{self, Write};
use std::sync::mpsc;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{self, EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Gauge, Paragraph};

use jetacker::{
    BatteryVoltage, GamepadState, ImuData, KeyState, MotorSpeed, Packet, PacketFunction, SbusData,
    encode_packet, motor_set_speeds, motor_stop_all,
};

pub struct TuiApp {
    imu: Option<ImuData>,
    gamepad: Option<GamepadState>,
    battery: Option<BatteryVoltage>,
    keys: [Option<KeyState>; 2],
    sbus: Option<SbusData>,
    motor_speeds: [f32; 4],
    selected_motor: usize,
    should_quit: bool,
}

impl TuiApp {
    pub fn new() -> Self {
        Self {
            imu: None,
            gamepad: None,
            battery: None,
            keys: [None; 2],
            sbus: None,
            motor_speeds: [0.0; 4],
            selected_motor: 0,
            should_quit: false,
        }
    }

    pub fn run(
        &mut self,
        rx: mpsc::Receiver<Packet>,
        mut tx_port: Box<dyn serialport::SerialPort>,
    ) -> io::Result<()> {
        terminal::enable_raw_mode()?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen)?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend)?;

        let result = self.event_loop(&mut terminal, &rx, &mut tx_port);

        terminal::disable_raw_mode()?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
        terminal.show_cursor()?;

        result
    }

    fn event_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
        rx: &mpsc::Receiver<Packet>,
        tx_port: &mut Box<dyn serialport::SerialPort>,
    ) -> io::Result<()> {
        loop {
            // Drain all available packets
            while let Ok(pkt) = rx.try_recv() {
                self.dispatch_packet(&pkt);
            }

            terminal.draw(|frame| self.render(frame))?;

            // Poll for keyboard events with ~30fps timeout
            if event::poll(Duration::from_millis(33))? {
                if let Event::Key(key) = event::read()? {
                    if key.kind == KeyEventKind::Press {
                        if let Some(pkt) = self.handle_key(key.code) {
                            let mut buf = [0u8; 260];
                            let len = encode_packet(&pkt, &mut buf);
                            let _ = tx_port.write_all(&buf[..len]);
                            let _ = tx_port.flush();
                        }
                    }
                }
            }

            if self.should_quit {
                return Ok(());
            }
        }
    }

    fn dispatch_packet(&mut self, pkt: &Packet) {
        match pkt.function {
            PacketFunction::Imu => {
                if let Some(imu) = ImuData::parse(pkt.data()) {
                    self.imu = Some(imu);
                }
            }
            PacketFunction::Sys => {
                if let Some(batt) = BatteryVoltage::parse(pkt.data()) {
                    self.battery = Some(batt);
                }
            }
            PacketFunction::Gamepad => {
                if let Some(gp) = GamepadState::parse(pkt.data()) {
                    self.gamepad = Some(gp);
                }
            }
            PacketFunction::Key => {
                if let Some(ks) = KeyState::parse(pkt.data()) {
                    let idx = ks.key_id.saturating_sub(1) as usize;
                    if idx < 2 {
                        self.keys[idx] = Some(ks);
                    }
                }
            }
            PacketFunction::Sbus => {
                if let Some(sbus) = SbusData::parse(pkt.data()) {
                    self.sbus = Some(sbus);
                }
            }
            _ => {}
        }
    }

    /// Handle a key press. Returns Some(Packet) if a TX command should be sent.
    fn handle_key(&mut self, code: KeyCode) -> Option<Packet> {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => {
                self.should_quit = true;
                None
            }
            KeyCode::Char('1') => {
                self.selected_motor = 0;
                None
            }
            KeyCode::Char('2') => {
                self.selected_motor = 1;
                None
            }
            KeyCode::Char('3') => {
                self.selected_motor = 2;
                None
            }
            KeyCode::Char('4') => {
                self.selected_motor = 3;
                None
            }
            KeyCode::Up => {
                self.motor_speeds[self.selected_motor] =
                    (self.motor_speeds[self.selected_motor] + 0.1).min(1.0);
                self.build_motor_packet()
            }
            KeyCode::Down => {
                self.motor_speeds[self.selected_motor] =
                    (self.motor_speeds[self.selected_motor] - 0.1).max(-1.0);
                self.build_motor_packet()
            }
            KeyCode::Char('s') => {
                self.motor_speeds = [0.0; 4];
                motor_stop_all().ok()
            }
            _ => None,
        }
    }

    fn build_motor_packet(&self) -> Option<Packet> {
        let speeds: Vec<MotorSpeed> = self
            .motor_speeds
            .iter()
            .enumerate()
            .filter(|&(_, &s)| s != 0.0)
            .map(|(i, &speed)| MotorSpeed { id: i as u8, speed })
            .collect();
        if speeds.is_empty() {
            motor_stop_all().ok()
        } else {
            motor_set_speeds(&speeds).ok()
        }
    }

    fn render(&self, frame: &mut Frame) {
        let outer = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(0), Constraint::Length(3)])
            .split(frame.area());

        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
            .split(outer[0]);

        let left = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(5),
                Constraint::Length(5),
                Constraint::Min(4),
            ])
            .split(top[0]);

        let right = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(5),
                Constraint::Length(5),
                Constraint::Min(0),
            ])
            .split(top[1]);

        self.render_imu(frame, left[0]);
        self.render_gamepad(frame, left[1]);
        self.render_motors(frame, outer[1]);
        self.render_battery(frame, right[0]);
        self.render_keys(frame, right[1]);
        self.render_sbus(frame, right[2]);
    }

    fn render_imu(&self, frame: &mut Frame, area: Rect) {
        let text = if let Some(ref imu) = self.imu {
            format!(
                " Accel: {:+8.3}g {:+8.3}g {:+8.3}g\n Gyro:  {:+8.1}°/s {:+8.1}°/s {:+8.1}°/s",
                imu.ax, imu.ay, imu.az, imu.gx, imu.gy, imu.gz
            )
        } else {
            " Waiting for data...".to_string()
        };
        let block = Block::default().title(" IMU ").borders(Borders::ALL);
        let paragraph = Paragraph::new(text).block(block);
        frame.render_widget(paragraph, area);
    }

    fn render_gamepad(&self, frame: &mut Frame, area: Rect) {
        let text = if let Some(ref gp) = self.gamepad {
            let pressed: Vec<&str> = [
                (0, "X"),
                (1, "O"),
                (3, "[]"),
                (4, "/\\"),
                (6, "L1"),
                (7, "R1"),
                (8, "L2"),
                (9, "R2"),
                (10, "Sel"),
                (11, "Str"),
                (13, "L3"),
                (14, "R3"),
            ]
            .iter()
            .filter(|(i, _)| gp.buttons[*i] != 0)
            .map(|(_, name)| *name)
            .collect();
            let btn_str = if pressed.is_empty() {
                "none".to_string()
            } else {
                pressed.join(" ")
            };
            format!(
                " L: {:+.2}, {:+.2}  R: {:+.2}, {:+.2}\n Btns: [{}]  Hat: {:+.0},{:+.0}",
                gp.axes[0], gp.axes[1], gp.axes[2], gp.axes[3], btn_str, gp.axes[6], gp.axes[7]
            )
        } else {
            " Waiting for data...".to_string()
        };
        let block = Block::default().title(" Gamepad ").borders(Borders::ALL);
        let paragraph = Paragraph::new(text).block(block);
        frame.render_widget(paragraph, area);
    }

    fn render_battery(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default().title(" Battery ").borders(Borders::ALL);
        if let Some(ref batt) = self.battery {
            let volts = batt.voltage_v();
            // Assume 2S LiPo: 6.0V empty, 8.4V full
            let pct = ((volts - 6.0) / 2.4 * 100.0).clamp(0.0, 100.0) as u16;
            let label = format!("{:.2} V ({}%)", volts, pct);
            let gauge = Gauge::default()
                .block(block)
                .gauge_style(Style::default().fg(if pct > 20 { Color::Green } else { Color::Red }))
                .percent(pct)
                .label(label);
            frame.render_widget(gauge, area);
        } else {
            let paragraph = Paragraph::new(" Waiting for data...").block(block);
            frame.render_widget(paragraph, area);
        }
    }

    fn render_keys(&self, frame: &mut Frame, area: Rect) {
        let k1 = self.keys[0]
            .map(|k| format!("{:?}", k.event))
            .unwrap_or_else(|| "--".to_string());
        let k2 = self.keys[1]
            .map(|k| format!("{:?}", k.event))
            .unwrap_or_else(|| "--".to_string());
        let text = format!(" K1: {}  K2: {}", k1, k2);
        let block = Block::default().title(" Keys ").borders(Borders::ALL);
        let paragraph = Paragraph::new(text).block(block);
        frame.render_widget(paragraph, area);
    }

    fn render_sbus(&self, frame: &mut Frame, area: Rect) {
        let text = if let Some(ref sbus) = self.sbus {
            let ch: Vec<String> = sbus.channels[..8]
                .iter()
                .enumerate()
                .map(|(i, &v)| format!("ch{}: {}", i + 1, v))
                .collect();
            let flags = format!(
                "sig:{} fs:{}",
                if sbus.signal_loss { "LOST" } else { "ok" },
                if sbus.fail_safe { "ON" } else { "off" },
            );
            format!(" {}\n {}", ch.join(" "), flags)
        } else {
            " Waiting for data...".to_string()
        };
        let block = Block::default().title(" SBUS ").borders(Borders::ALL);
        let paragraph = Paragraph::new(text).block(block);
        frame.render_widget(paragraph, area);
    }

    fn render_motors(&self, frame: &mut Frame, area: Rect) {
        let motors: Vec<String> = self
            .motor_speeds
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                if i == self.selected_motor {
                    format!("[M{}:{:+.1}]", i + 1, s)
                } else {
                    format!(" M{}:{:+.1} ", i + 1, s)
                }
            })
            .collect();
        let text = format!(
            " {}  [1-4] select  [Up/Dn] speed  [s] stop  [q] quit",
            motors.join(" ")
        );
        let block = Block::default().title(" Motors ").borders(Borders::ALL);
        let paragraph = Paragraph::new(text).block(block);
        frame.render_widget(paragraph, area);
    }
}
