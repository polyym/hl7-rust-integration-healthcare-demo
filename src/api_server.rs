//! Stub REST API — receives the transformed JSON payload.
//!
//! This module is like a minimal Flask/FastAPI app that receives JSON POST requests.
//! Python equivalent:
//! ```python
//! from fastapi import FastAPI
//! app = FastAPI()
//!
//! @app.post("/api/v1/messages")
//! def receive_message(payload: IncomingPayload):
//!     print(payload)
//!     return {"status": "ok"}
//! ```

// Axum is Rust's equivalent of FastAPI.
// `extract::Json` auto-deserialises the request body, like FastAPI's Pydantic models.
use axum::{extract::Json, http::StatusCode, routing::post, Router};
// Deserialize is the opposite of Serialize — it converts JSON → struct.
// Serialize = to_dict()/json.dumps(), Deserialize = from_dict()/json.loads()
use serde::Deserialize;
use tracing::info;

/// Incoming JSON structure — like a Pydantic model or @dataclass for request validation.
///
/// #[serde(flatten)] on `extra` captures any additional JSON fields not explicitly listed,
/// into a catch-all Value. Like **kwargs in Python, or Pydantic's `model_config = ConfigDict(extra='allow')`.
/// This means we validate the fields we care about but don't reject unknown fields.
#[derive(Debug, Deserialize)]
pub struct IncomingPayload {
    pub message_type: String,
    pub message_control_id: String,
    pub patient_id: String,
    pub patient_first_name: String,
    pub patient_last_name: String,
    #[serde(flatten)]
    pub extra: serde_json::Value,
}

/// Route handler — like a FastAPI/Flask route function.
///
/// The parameter `Json(payload): Json<IncomingPayload>` uses Rust's pattern matching
/// in the function signature to extract and deserialise the JSON body in one step.
/// Axum handles the "if JSON is invalid, return 400" automatically — like FastAPI's
/// validation with Pydantic models.
async fn receive_message(Json(payload): Json<IncomingPayload>) -> StatusCode {
    info!("Received JSON payload:");
    info!("   Message Type:  {}", payload.message_type);
    info!("   Control ID:    {}", payload.message_control_id);
    info!("   Patient:       {} {}", payload.patient_first_name, payload.patient_last_name);
    info!("   Patient ID:    {}", payload.patient_id);
    info!("   Full payload:  {:?}", payload.extra);

    StatusCode::OK
}

/// Build the API router — like defining Flask's url_map or FastAPI's app.include_router().
/// `Router::new().route(path, handler)` is like `@app.post("/api/v1/messages")`.
pub fn router() -> Router {
    Router::new()
        .route("/api/v1/messages", post(receive_message))
}

/// Start the stub API server on the given port.
/// Like `uvicorn.run(app, host="0.0.0.0", port=8080)` in Python.
pub async fn start(port: u16) {
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    info!("Stub API listening on http://{}", addr);
    axum::serve(listener, router()).await.unwrap();
}