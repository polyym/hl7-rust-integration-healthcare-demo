//! HL7 Sender — simulates an upstream clinical system sending an ADT^A01 message.
//!
//! This is a standalone binary (separate executable from the receiver).
//! Think of it as a simple Python script that opens a TCP socket, sends a message,
//! and waits for a response — like a test client.

// `#[path = "mllp.rs"]` tells Rust to load mllp.rs directly by file path.
// Normally `mod mllp;` would look for mllp.rs relative to this file's module hierarchy,
// but since sender.rs is a separate binary (not part of main.rs's module tree), we need
// to point to the file explicitly. Like adding a sys.path hack in Python to import
// from a sibling script: `sys.path.insert(0, '.'); import mllp`
#[path = "mllp.rs"]
mod mllp;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

// Default address when running locally with `cargo run`.
// In Docker, the RECEIVER_ADDR env var overrides this to use the container hostname
// (e.g., "receiver:2575") since containers can't reach each other via 127.0.0.1.
// std::env::var() is like os.environ.get() in Python.
const DEFAULT_RECEIVER_ADDR: &str = "127.0.0.1:2575";

/// Build a sample ADT^A01 (patient admission) HL7 message.
///
/// HL7 messages are pipe-delimited strings separated by \r (carriage return).
/// ADT^A01 = "Admit/Discharge/Transfer, type A01 (Patient Admission)".
/// This is a realistic message a hospital system (HIS) would send when admitting a patient.
///
/// Python equivalent:
/// ```python
/// def sample_adt_a01() -> str:
///     return '\r'.join([
///         "MSH|^~\\&|HISSYS|HOSPITAL|...",
///         "EVN|A01|...",
///         "PID|1||PAT12345...",
///         "PV1|1|I|WARD1...",
///     ])
/// ```
fn sample_adt_a01() -> String {
    // Array of string literals joined by \r — exactly like '\r'.join([...]) in Python.
    [
        "MSH|^~\\&|HISSYS|HOSPITAL|RECEIVER_APP|FACILITY|20230615120000||ADT^A01|MSG001|P|2.3",
        "EVN|A01|20230615120000",
        "PID|1||PAT12345^^^HOSP^MR||DOE^JOHN^Q||19850115|M|||123 MAIN ST^^LONDON^^NW1 4NR^GB||07700900000|||S",
        "PV1|1|I|WARD1^ROOM2^BED3^^^^HOSP|E|||DR456^SMITH^JANE^^^DR|||MED||||1|||DR456^SMITH^JANE^^^DR|IN||||||||||||||||||HOSP|||||20230615120000",
    ]
    .join("\r")
}

#[tokio::main]
async fn main() {
    // Read the receiver address from env var, falling back to the default.
    // .unwrap_or_else() provides a fallback if the env var isn't set — like:
    //   addr = os.environ.get("RECEIVER_ADDR", "127.0.0.1:2575")
    let receiver_addr = std::env::var("RECEIVER_ADDR")
        .unwrap_or_else(|_| DEFAULT_RECEIVER_ADDR.to_string());

    // println! = print() in Python. eprintln! = print(..., file=sys.stderr).
    println!("HL7 Sender starting...");
    println!("   Connecting to receiver at {}\n", receiver_addr);

    // Connect to the MLLP receiver — like:
    //   reader, writer = await asyncio.open_connection('127.0.0.1', 2575)
    // `match` handles success/failure explicitly (no try/except in Rust).
    let mut stream = match TcpStream::connect(&receiver_addr).await {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to connect to receiver: {}", e);
            eprintln!("   Is the receiver running? Start it with: cargo run --bin receiver");
            return;
        }
    };

    // Build and send the MLLP-wrapped message
    let hl7_message = sample_adt_a01();
    println!("Sending ADT^A01 message:");
    println!("─────────────────────────────────────");
    // .split('\r') and for loop — same as: for segment in hl7_message.split('\r'):
    for segment in hl7_message.split('\r') {
        println!("   {}", segment);
    }
    println!("─────────────────────────────────────\n");

    // Wrap the message in MLLP framing and send it over TCP.
    // write_all ensures ALL bytes are sent — like Python's socket.sendall().
    let mllp_frame = mllp::wrap(&hl7_message);
    if let Err(e) = stream.write_all(&mllp_frame).await {
        eprintln!("Failed to send message: {}", e);
        return;
    }

    // Wait for ACK response from the receiver
    let mut ack_buf = vec![0u8; 4096];
    match stream.read(&mut ack_buf).await {
        Ok(0) => println!("Connection closed without ACK"),
        Ok(n) => {
            let ack_data = &ack_buf[..n];
            // Nested match: unwrap the MLLP framing from the ACK response
            match mllp::unwrap(ack_data) {
                Ok(ack) => {
                    println!("✅ Received ACK:");
                    for segment in ack.split('\r') {
                        println!("   {}", segment);
                    }
                }
                Err(e) => eprintln!("ACK parse error: {}", e),
            }
        }
        Err(e) => eprintln!("Failed to read ACK: {}", e),
    }

    println!("\nDone!");
}