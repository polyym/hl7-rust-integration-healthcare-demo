//! HL7 message parser — transforms raw HL7 into a structured JSON payload.
//!
//! This module is conceptually similar to a Python function that takes a raw HL7 string,
//! parses out fields using a library, and returns a dict (or dataclass) ready for json.dumps().

// `use` statements are like Python's `from module import Class`.
// `serde::Serialize` is a trait (like a Python Protocol/ABC) that lets a struct be
// converted to JSON automatically. No need to write a custom to_dict() method.
use serde::Serialize;
use thiserror::Error;

// Custom error types — same pattern as mllp.rs.
// The {0} in the error string is a format placeholder for the data inside the variant.
// `InvalidMessage(String)` means this variant HOLDS a String — like:
//   class InvalidMessage(ParseError):
//       def __init__(self, detail: str): self.detail = detail
#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Failed to parse HL7 message: {0}")]
    InvalidMessage(String),
    #[error("Missing required field: {0}")]
    MissingField(String),
}

/// The structured JSON payload we send to the REST API.
///
/// Python equivalent — a dataclass that can be serialised to JSON:
/// ```python
/// @dataclass
/// class Hl7Payload:
///     message_type: str
///     message_trigger: str
///     ...
/// ```
///
/// #[derive(...)] auto-generates trait implementations via macros:
///   - Debug  → like __repr__ — allows {:?} formatting for logging
///   - Serialize → auto-generates to_json() equivalent (via serde)
///   - Clone → like copy.deepcopy() — allows .clone() to duplicate the struct
//
// `pub struct` is like a public dataclass. Each field has a type annotation (always required
// in Rust — there's no type inference for struct fields, unlike Python's optional typing).
// `String` (capital S) is an owned, heap-allocated string — like Python's str.
#[derive(Debug, Serialize, Clone)]
pub struct Hl7Payload {
    pub message_type: String,
    pub message_trigger: String,
    pub message_control_id: String,
    pub patient_id: String,
    pub patient_first_name: String,
    pub patient_last_name: String,
    pub date_of_birth: String,
    pub gender: String,
    pub sending_application: String,
    pub sending_facility: String,
    pub receiving_application: String,
    pub receiving_facility: String,
    pub message_timestamp: String,
    pub hl7_version: String,
}

/// Parse a raw HL7 message string into a structured Hl7Payload.
///
/// Python equivalent:
/// ```python
/// def parse(raw: str) -> Hl7Payload:
///     message = hl7.parse(raw)  # raises ParseError on failure
///     ...
///     return Hl7Payload(message_type=..., patient_id=..., ...)
/// ```
pub fn parse(raw: &str) -> Result<Hl7Payload, ParseError> {
    // Parse the raw HL7 string using the hl7-parser crate.
    // .map_err(|e| ...)? is a common Rust pattern:
    //   1. If parsing fails, transform the library's error into OUR error type
    //   2. The `?` then returns that error to the caller (like `raise` in Python)
    //   3. If parsing succeeds, `message` holds the parsed value
    // format!("{:?}", e) is like f"{e!r}" in Python — debug representation.
    let message = hl7_parser::Message::parse(raw)
        .map_err(|e| ParseError::InvalidMessage(format!("{:?}", e)))?;

    // Closure (anonymous function) — exactly like a Python lambda, but can span multiple lines.
    // `|path: &str| -> String { ... }` is like `lambda path: ...` but with a body.
    // Captures `message` from the surrounding scope (like a Python closure).
    //
    // .map(|v| v.raw_value().to_string()) transforms Some(value) → Some(string).
    //   Like: result.raw_value() if result is not None else ""
    // .unwrap_or_default() returns "" (String's default) if the query returned None.
    //   Like: value or "" in Python.
    let query = |path: &str| -> String {
        message.query(path)
            .map(|v| v.raw_value().to_string())
            .unwrap_or_default()
    };

    // MSH segment fields — HL7 field numbering: MSH.3 = 3rd field in MSH segment
    let sending_app = query("MSH.3");
    let sending_facility = query("MSH.4");
    let receiving_app = query("MSH.5");
    let receiving_facility = query("MSH.6");
    let timestamp = query("MSH.7");
    let message_type_full = query("MSH.9");  // e.g. "ADT^A01"
    let control_id = query("MSH.10");
    let version = query("MSH.12");

    // Split message type (e.g., "ADT^A01" → type="ADT", trigger="A01")
    // .split_once('^') is like Python's str.split('^', 1) but returns Option<(left, right)>
    //   - Some(("ADT", "A01")) if '^' found → .map() transforms the tuple
    //   - None if '^' not found → .unwrap_or() provides fallback
    // .to_string() converts &str (borrowed) to String (owned) — needed because we're
    // returning these values in the struct, which must own its data.
    // .clone() makes a copy — needed because message_type_full is used in the fallback.
    let (msg_type, msg_trigger) = message_type_full
        .split_once('^')
        .map(|(t, e)| (t.to_string(), e.to_string()))
        .unwrap_or((message_type_full.clone(), String::new()));

    // PID segment fields
    let patient_id = query("PID.3");
    let patient_name = query("PID.5");  // e.g. "DOE^JOHN"
    let dob = query("PID.7");
    let gender = query("PID.8");

    // Same split pattern for patient name
    let (last_name, first_name) = patient_name
        .split_once('^')
        .map(|(l, f)| (l.to_string(), f.to_string()))
        .unwrap_or((patient_name.clone(), String::new()));

    if control_id.is_empty() {
        // .into() converts a &str literal to String — like str("...") but idiomatic Rust.
        return Err(ParseError::MissingField("MSH.10 (Message Control ID)".into()));
    }

    // Construct and return the payload struct.
    // Ok(...) wraps the value in the success variant of Result — the function succeeded.
    // Note the shorthand: `patient_id,` is the same as `patient_id: patient_id,`
    // when the variable name matches the field name. Python dicts can't do this,
    // but it's similar to JavaScript's { patient_id } shorthand.
    Ok(Hl7Payload {
        message_type: msg_type,
        message_trigger: msg_trigger,
        message_control_id: control_id,
        patient_id,
        patient_first_name: first_name,
        patient_last_name: last_name,
        date_of_birth: dob,
        gender,
        sending_application: sending_app,
        sending_facility,
        receiving_application: receiving_app,
        receiving_facility,
        message_timestamp: timestamp,
        hl7_version: version,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_hl7() -> String {
        // Note: HL7 segments are separated by \r (carriage return)
        [
            "MSH|^~\\&|HISSYS|HOSPITAL|RECEIVER|FACILITY|20230615120000||ADT^A01|MSG001|P|2.3",
            "PID|1||PAT12345^^^HOSP||DOE^JOHN||19850115|M",
        ]
        .join("\r")
    }

    #[test]
    fn test_parse_valid_message() {
        let payload = parse(&sample_hl7()).unwrap();

        assert_eq!(payload.message_type, "ADT");
        assert_eq!(payload.message_trigger, "A01");
        assert_eq!(payload.message_control_id, "MSG001");
        assert_eq!(payload.patient_last_name, "DOE");
        assert_eq!(payload.patient_first_name, "JOHN");
        assert_eq!(payload.date_of_birth, "19850115");
        assert_eq!(payload.gender, "M");
        assert_eq!(payload.sending_application, "HISSYS");
        assert_eq!(payload.hl7_version, "2.3");
    }

    #[test]
    fn test_parse_invalid_message() {
        let result = parse("this is not HL7");
        assert!(result.is_err());
    }
}