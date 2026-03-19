# HL7 Rust Integration Healthcare Demo

A lightweight HL7 v2.x message receiver and forwarder built in Rust. It listens for MLLP-framed HL7 messages over TCP, parses them into structured JSON, and forwards the payload to a REST API endpoint. A companion sender binary simulates an upstream clinical system for end-to-end testing.

## The Brief

This project was built in response to a Forward Deployed Software Engineer (FDE) technical challenge. The task was to build a local HL7 message sender and receiver that:

1. Creates an HL7 publisher to send messages to a receiver (simulating an upstream clinical system).
2. Listens for incoming HL7 messages over TCP using the MLLP (Minimal Lower Layer Protocol) framing.
3. Parses and transforms the HL7 message into a structured JSON payload.
4. Sends that JSON payload to a REST API endpoint (stubbed locally).
5. Demonstrates error handling and includes test cases.

If you're looking for a similar exercise to learn healthcare integration or Rust, this brief is a great starting point.

## Architecture

```
+----------------+       MLLP/TCP       +-------------------+       HTTP POST       +----------------+
|    Sender      | ------------------->  |     Receiver      | ------------------->  |   Stub REST    |
| (upstream sim) |   port 2575          | - MLLP unwrap     |   port 8080          |   API Server   |
|                | <-------------------  | - HL7 parse       | <-------------------  |                |
|                |       ACK            | - JSON transform   |       200 OK         |                |
+----------------+                      +-------------------+                       +----------------+
```

The receiver performs three steps on each incoming connection:

1. Strips the MLLP framing bytes to extract the raw HL7 message.
2. Parses the HL7 segments (MSH, PID, etc.) into a typed Rust struct.
3. Serialises the struct to JSON and POSTs it to the configured API endpoint.

An HL7 ACK (AA on success, AE on failure) is returned to the sender after processing.

## Project Structure

```
hl7-rust-integration-healthcare-demo/
  Cargo.toml            Dependencies and binary configuration
  Dockerfile            Multi-stage build for containerised deployment
  docker-compose.yml    Orchestrates receiver and sender containers
  README.md             This file
  src/
    main.rs             Receiver entry point (TCP listener, orchestration)
    sender.rs           Sender binary (simulates upstream system)
    mllp.rs             MLLP framing and unframing utilities
    parser.rs           HL7 to JSON transformation logic
    api_client.rs       HTTP client for forwarding JSON payloads
    api_server.rs       Stub REST API (Axum) that receives payloads
```

## Why Rust?

The brief that inspired this project suggests Python, Node, Go or another language of my choosing. I chose Rust both as a learning exercise to gain hands-on experience with the language, and because its strong type system and memory safety guarantees are well-suited for handling clinical data where correctness matters.

## Prerequisites

- **Rust** 1.85 or later (install via [rustup.rs](https://rustup.rs))
- **Docker** and Docker Compose (optional, for containerised usage)

## Running Locally

### With Cargo

Open two terminal windows, both in the project root.

Terminal 1 — start the receiver:

```bash
cargo run --bin receiver
```

Terminal 2 — send a test message:

```bash
cargo run --bin sender
```

The receiver will log the parsed message and the JSON payload forwarded to the stub API. The sender will display the ACK it receives back.

### With Docker

```bash
docker compose up --build
```

This starts the receiver, waits for it to be ready, then runs the sender — all in one command. The sender exits after sending its message; press `Ctrl+C` to stop the receiver, then:

```bash
docker compose down
```

### Running Tests

```bash
cargo test
```

This runs unit tests for MLLP framing and HL7 parsing.

## What You'll See

Running `docker compose up --build` produces the following output:

```
receiver-1  | INFO  Receiver starting...
receiver-1  | INFO  Stub API listening on http://0.0.0.0:8080
receiver-1  | INFO  MLLP listener ready on port 2575
receiver-1  | INFO  Waiting for HL7 messages...
sender-1    | HL7 Sender starting...
sender-1    |    Connecting to receiver at receiver:2575
sender-1    | Sending ADT^A01 message:
sender-1    | ─────────────────────────────────────
sender-1    |    MSH|^~\&|HISSYS|HOSPITAL|RECEIVER_APP|FACILITY|20230615120000||ADT^A01|MSG001|P|2.3
sender-1    |    EVN|A01|20230615120000
sender-1    |    PID|1||PAT12345^^^HOSP^MR||DOE^JOHN^Q||19850115|M|||...
sender-1    |    PV1|1|I|WARD1^ROOM2^BED3^^^^HOSP|E|||DR456^SMITH^JANE^^^DR|||...
sender-1    | ─────────────────────────────────────
receiver-1  | INFO  Received HL7 message (341 bytes)
receiver-1  | INFO  Parsed: ADT A01 (Patient: JOHN^Q DOE)
receiver-1  | INFO  Sending JSON payload to http://localhost:8080/api/v1/messages
receiver-1  | INFO  API responded with 200 OK
receiver-1  | INFO  Sent ACK (AA) for MSG001
sender-1    | Received ACK:
sender-1    |    MSH|^~\&|RECEIVER|FACILITY|SENDER|FACILITY|...|ACK|MSG001|P|2.3
sender-1    |    MSA|AA|MSG001
sender-1    | Done!
sender-1 exited with code 0
```

## Example HL7 Message

The sender transmits a sample ADT^A01 (patient admission) message:

```
MSH|^~\&|HISSYS|HOSPITAL|RECEIVER_APP|FACILITY|20230615120000||ADT^A01|MSG001|P|2.3
EVN|A01|20230615120000
PID|1||PAT12345^^^HOSP^MR||DOE^JOHN^Q||19850115|M|||123 MAIN ST^^LONDON^^NW1 4NR^GB||07700900000|||S
PV1|1|I|WARD1^ROOM2^BED3^^^^HOSP|E|||DR456^SMITH^JANE^^^DR|||MED||||1|||DR456^SMITH^JANE^^^DR|IN||||||||||||||||||HOSP|||||20230615120000
```

## Sample API Output

The stub API at `http://localhost:8080/api/v1/messages` receives the following JSON payload:

```json
{
  "message_type": "ADT",
  "message_trigger": "A01",
  "message_control_id": "MSG001",
  "patient_id": "PAT12345^^^HOSP^MR",
  "patient_first_name": "JOHN",
  "patient_last_name": "DOE",
  "date_of_birth": "19850115",
  "gender": "M",
  "sending_application": "HISSYS",
  "sending_facility": "HOSPITAL",
  "receiving_application": "RECEIVER_APP",
  "receiving_facility": "FACILITY",
  "message_timestamp": "20230615120000",
  "hl7_version": "2.3"
}
```

## Trade-offs

**HL7 parsing approach** — Uses the `hl7-parser` crate rather than a hand-rolled parser. Faster to implement and less error-prone, but the crate parses structure only — it does not validate message conformance against HL7 specifications.

**Single read per connection** — The receiver reads each MLLP message in a single `read` call. This works for typical HL7 messages (which are small), but could fail if a message is fragmented across multiple TCP packets. A production system would buffer until the MLLP end byte is found.

**In-process stub API** — The stub REST API runs inside the same process as the receiver. This simplifies the demo but would be a separate service in production.

**No TLS or persistence** — All traffic is plaintext and messages are processed and forgotten. Acceptable for a local demo, but production would need TLS on both MLLP and HTTP, plus durable storage for audit and replay.

## Production Improvements

**Message queue** — Place a durable queue (RabbitMQ, NATS, or Kafka) between the receiver and the API. This decouples ingestion from processing, provides backpressure, and allows replay on failure.

**Retry and dead-lettering** — Add exponential backoff with jitter when the downstream API is unavailable. Failed messages should be routed to a dead-letter queue for manual review.

**TLS everywhere** — Add TLS to the MLLP listener (`rustls` or `native-tls`) and enforce HTTPS on the API. Non-negotiable for real patient data.

**Audit logging** — Persist every received message and its processing outcome to a database — a regulatory requirement in most healthcare settings.