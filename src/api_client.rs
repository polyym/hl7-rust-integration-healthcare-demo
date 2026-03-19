//! HTTP client — POSTs the transformed JSON payload to the REST API.
//!
//! Python equivalent concept: this is like a small wrapper around `requests.post()`.
//! ```python
//! def send_payload(url: str, payload: dict) -> None:
//!     response = requests.post(url, json=payload)
//!     response.raise_for_status()
//! ```

// `crate::parser::Hl7Payload` imports from our own project — `crate` means "this project".
// Like: `from myproject.parser import Hl7Payload`
use crate::parser::Hl7Payload;
use thiserror::Error;
use tracing::info;

// #[from] on RequestFailed auto-generates conversion from reqwest::Error → ApiError.
// This means the `?` operator can automatically convert reqwest errors for us.
// Python equivalent: having an except block that wraps one exception type in another.
#[derive(Error, Debug)]
pub enum ApiError {
    #[error("HTTP request failed: {0}")]
    RequestFailed(#[from] reqwest::Error),
    #[error("API returned error status: {0}")]
    BadStatus(u16),  // u16 = unsigned 16-bit integer (holds HTTP status codes like 404, 500)
}

/// POST the HL7 payload as JSON to the given API URL.
///
/// `async fn` is like Python's `async def` — this function must be awaited.
/// `&Hl7Payload` = borrowed reference — we read the payload without taking ownership.
/// Like receiving a parameter in Python: the caller keeps their copy.
/// `Result<(), ApiError>` = returns either nothing (success) or an ApiError.
/// The `()` is Rust's "unit type" — like Python's `None` as a return value.
pub async fn send_payload(url: &str, payload: &Hl7Payload) -> Result<(), ApiError> {
    // reqwest::Client is like requests.Session() — manages connection pooling.
    // NOTE: Creating a new Client per request is suboptimal (like creating a new
    // requests.Session() each time instead of reusing one). In production, you'd
    // create one client and share it.
    let client = reqwest::Client::new();

    info!("Sending JSON payload to {}", url);

    // Method chaining like requests: client.post(url).json(payload).send()
    // .json(payload) automatically serialises the struct to JSON using serde
    // (because Hl7Payload derives Serialize) — like requests.post(url, json=payload.__dict__)
    // `.await` is like Python's `await` — yields control until the HTTP call completes.
    // The `?` at the end propagates any reqwest error as ApiError::RequestFailed
    // (thanks to the #[from] attribute above).
    let response = client
        .post(url)
        .json(payload)
        .send()
        .await?;

    let status = response.status();
    if status.is_success() {
        info!("API responded with {}", status);
        Ok(())  // Return success (the "nothing" value wrapped in Ok)
    } else {
        Err(ApiError::BadStatus(status.as_u16()))
    }
}