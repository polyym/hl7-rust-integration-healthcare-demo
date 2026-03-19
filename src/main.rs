//! HL7 Integration Receiver
//!
//! Listens for MLLP-framed HL7 messages on TCP, parses them to JSON,
//! and forwards them to a REST API endpoint.
//!
//! This is the main entry point — equivalent to Python's `if __name__ == "__main__":`.
//! The overall flow is like a Python asyncio TCP server:
//!
//! ```python
//! async def main():
//!     server = await asyncio.start_server(handle_connection, '0.0.0.0', 2575)
//!     await server.serve_forever()
//! ```

// `mod` declarations tell Rust to include other source files as submodules.
// Like Python's implicit imports: when you have parser.rs, `mod parser;` makes it
// available as `parser::parse()` — similar to `from . import parser` in __init__.py.
mod mllp;
mod parser;
mod api_client;
mod api_server;

// `use` brings specific items into scope — like `from module import thing`.
// AsyncReadExt/AsyncWriteExt are "extension traits" that add .read()/.write_all()
// methods to TcpStream. In Python these methods would just be on the class directly,
// but Rust uses traits to add capabilities modularly (like mixins).
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tracing::{error, info};

// `const` = compile-time constants. `&str` is a string slice (borrowed, static lifetime).
// `&'static str` means this string lives for the entire program — it's baked into the binary.
const MLLP_PORT: u16 = 2575;
const API_PORT: u16 = 8080;
const API_URL: &str = "http://localhost:8080/api/v1/messages";

/// Build an HL7 ACK response message.
/// `format!()` is like Python's f-string: f"MSH|...|{timestamp}||ACK|{control_id}|..."
fn build_ack(control_id: &str, ack_code: &str) -> String {
    format!(
        "MSH|^~\\&|RECEIVER|FACILITY|SENDER|FACILITY|{}||ACK|{}|P|2.3\rMSA|{}|{}",
        chrono::Utc::now().format("%Y%m%d%H%M%S"),
        control_id,
        ack_code,
        control_id
    )
}

/// Handle a single TCP connection carrying an MLLP-framed HL7 message.
///
/// This is the core pipeline — each connection goes through 4 steps:
///   1. MLLP unwrap → 2. HL7 parse → 3. HTTP POST → 4. Send ACK
///
/// `async fn` = like Python's `async def` — runs on the tokio async runtime.
/// `mut stream` = mutable TCP stream. In Rust, variables are immutable by default;
/// `mut` opts in to mutability. We need `mut` because reading/writing changes the stream's state.
/// In Python, everything is mutable by default, so you'd never think about this.
async fn handle_connection(mut stream: tokio::net::TcpStream, addr: std::net::SocketAddr) {
    info!("New connection from {}", addr);

    // Allocate a 64KB buffer for reading. `vec![0u8; 65536]` creates a Vec of 65536 zero bytes.
    // Like: buffer = bytearray(65536) in Python.
    let mut buffer = vec![0u8; 65536];

    // `match` is Rust's pattern matching — like a more powerful if/elif/else or Python's match/case.
    // `stream.read(&mut buffer).await` reads bytes into the buffer asynchronously.
    // Returns Ok(n) where n is bytes read, or Err(e) on failure.
    //
    // Note: `&mut buffer` passes a mutable reference — the function can write INTO our buffer
    // without taking ownership. Like passing a bytearray to a function in Python that fills it.
    let n = match stream.read(&mut buffer).await {
        Ok(0) => {
            // 0 bytes read = connection closed (like recv() returning b"" in Python sockets)
            info!("Connection closed by {}", addr);
            return;
        }
        Ok(n) => n,  // n bytes read — the match expression evaluates to `n`
        Err(e) => {
            error!("Failed to read from {}: {}", addr, e);
            return;
        }
    };

    // Slice the buffer to only the bytes we actually received — like buffer[:n] in Python.
    let data = &buffer[..n];

    // Step 1: Unwrap MLLP framing
    // `match` on the Result: Ok(msg) = success, Err(e) = failure.
    // This is the explicit version of the `?` operator — used here because we want
    // to log different things on success vs failure before continuing.
    let raw_hl7 = match mllp::unwrap(data) {
        Ok(msg) => {
            info!("Received HL7 message ({} bytes)", msg.len());
            msg  // This value gets assigned to `raw_hl7`
        }
        Err(e) => {
            error!("MLLP unwrap failed: {}", e);
            return;  // Early return — like `return` after logging in Python
        }
    };

    // Step 2: Parse HL7 → structured payload
    // &raw_hl7 borrows the string — parser reads it without taking ownership.
    let payload = match parser::parse(&raw_hl7) {
        Ok(p) => {
            info!("Parsed: {} {} (Patient: {} {})",
                p.message_type, p.message_trigger,
                p.patient_first_name, p.patient_last_name);
            p
        }
        Err(e) => {
            error!("HL7 parse failed: {}", e);
            // On parse failure, send a NACK (negative acknowledgement) back.
            // `let _ = ...` discards the Result — we don't care if the NACK send fails.
            // Like: `try: stream.write(...) except: pass` in Python.
            let nack = build_ack("UNKNOWN", "AE");
            let _ = stream.write_all(&mllp::wrap(&nack)).await;
            return;
        }
    };

    // Step 3: Forward to REST API
    // &payload borrows the payload so we can still use it for the ACK in step 4.
    // If we passed `payload` (without &), ownership would move and we couldn't use it again.
    let ack_code = match api_client::send_payload(API_URL, &payload).await {
        Ok(()) => "AA",  // Application Accept — HL7 success acknowledgement
        Err(e) => {
            error!("API forwarding failed: {}", e);
            "AE"  // Application Error — HL7 error acknowledgement
        }
    };

    // Step 4: Send ACK back to sender
    let ack = build_ack(&payload.message_control_id, ack_code);
    // `if let Err(e) = ...` is shorthand for match when you only care about ONE variant.
    // Like: `try: ... except Exception as e: log(e)` but without a full match block.
    if let Err(e) = stream.write_all(&mllp::wrap(&ack)).await {
        error!("Failed to send ACK: {}", e);
    } else {
        info!("Sent ACK ({}) for {}", ack_code, payload.message_control_id);
    }
}

// #[tokio::main] is a macro that sets up the async runtime. Without it, you can't
// use `await` in main(). It transforms the async fn into a synchronous entry point
// that creates a tokio runtime and blocks on the async code.
// Python equivalent: `asyncio.run(main())`
#[tokio::main]
async fn main() {
    // Initialize structured logging — like `logging.basicConfig(level=logging.INFO)`.
    tracing_subscriber::fmt()
        .with_target(false)   // Don't show module path in log lines
        .with_level(true)     // Show log level (INFO, ERROR, etc.)
        .init();

    info!("HL7 Integration Receiver starting...");

    // `tokio::spawn` launches a background async task — like `asyncio.create_task()`.
    // The API server runs concurrently in the same process (not a separate thread/process).
    tokio::spawn(async {
        api_server::start(API_PORT).await;
    });

    // Give the API server a moment to bind — like `await asyncio.sleep(0.5)`.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // Start the MLLP/TCP listener — like `await asyncio.start_server(...)`.
    // .expect("...") unwraps the Result or panics with the message — like assert in Python.
    // Use .expect() when failure is truly unrecoverable (can't listen = can't run).
    let listener = TcpListener::bind(format!("0.0.0.0:{}", MLLP_PORT))
        .await
        .expect("Failed to bind MLLP listener");

    info!("MLLP listener ready on port {}", MLLP_PORT);
    info!("Stub API ready on port {}", API_PORT);
    info!("Waiting for HL7 messages...\n");

    // Infinite loop accepting connections — like asyncio server's serve_forever().
    // Each connection is handled in its own spawned task (like asyncio.create_task per client).
    // This means multiple HL7 messages can be processed concurrently.
    loop {
        match listener.accept().await {
            Ok((stream, addr)) => {
                // Spawn a new async task for each connection — non-blocking.
                // Like: asyncio.create_task(handle_connection(reader, writer))
                tokio::spawn(handle_connection(stream, addr));
            }
            Err(e) => {
                error!("Failed to accept connection: {}", e);
            }
        }
    }
}