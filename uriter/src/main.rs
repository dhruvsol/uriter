use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Write};
use std::net::UdpSocket;
use std::path::Path;

const HISTORY_FILE: &str = "packet_history.json";
const BIND_ADDRESS: &str = "0.0.0.0:8080";
const BUFFER_SIZE: usize = 65535;

#[derive(Debug, Serialize, Deserialize)]
struct PacketRecord {
    timestamp: DateTime<Utc>,
    source_address: String,
    raw_data_base64: String,
    size_bytes: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct PacketHistory {
    packets: Vec<PacketRecord>,
}

impl PacketHistory {
    fn new() -> Self {
        PacketHistory {
            packets: Vec::new(),
        }
    }

    fn load_from_file<P: AsRef<Path>>(path: P) -> Self {
        if path.as_ref().exists() {
            match File::open(&path) {
                Ok(file) => {
                    let reader = BufReader::new(file);
                    match serde_json::from_reader(reader) {
                        Ok(history) => return history,
                        Err(e) => {
                            eprintln!("Failed to parse history file, starting fresh: {}", e);
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Failed to open history file, starting fresh: {}", e);
                }
            }
        }
        PacketHistory::new()
    }

    fn save_to_file<P: AsRef<Path>>(&self, path: P) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)?;
        file.write_all(json.as_bytes())?;
        Ok(())
    }

    fn add_packet(&mut self, record: PacketRecord) {
        self.packets.push(record);
    }
}

fn main() -> std::io::Result<()> {
    println!("UDP Packet Receiver");
    println!("===================");
    println!("Binding to {}...", BIND_ADDRESS);

    let socket = UdpSocket::bind(BIND_ADDRESS)?;
    println!("Listening for UDP packets on {}", BIND_ADDRESS);
    println!("History will be saved to: {}", HISTORY_FILE);
    println!("Press Ctrl+C to stop.\n");

    let mut history = PacketHistory::load_from_file(HISTORY_FILE);
    println!(
        "Loaded {} existing packet(s) from history.\n",
        history.packets.len()
    );

    let mut buffer = [0u8; BUFFER_SIZE];

    loop {
        match socket.recv_from(&mut buffer) {
            Ok((size, src_addr)) => {
                let raw_bytes = &buffer[..size];
                let raw_data_base64 = BASE64.encode(raw_bytes);

                let record = PacketRecord {
                    timestamp: Utc::now(),
                    source_address: src_addr.to_string(),
                    raw_data_base64: raw_data_base64.clone(),
                    size_bytes: size,
                };

                println!(
                    "[{}] Received {} bytes from {}",
                    record.timestamp.format("%Y-%m-%d %H:%M:%S"),
                    size,
                    src_addr
                );

                history.add_packet(record);

                if let Err(e) = history.save_to_file(HISTORY_FILE) {
                    eprintln!("Failed to save history: {}", e);
                } else {
                    println!(
                        "  Saved to history (total: {} packets)\n",
                        history.packets.len()
                    );
                }
            }
            Err(e) => {
                eprintln!("Error receiving packet: {}", e);
            }
        }
    }
}
