//! MLLP (Minimal Lower Layer Protocol) framing utilities.
//!
//! MLLP wraps HL7 messages for transmission over TCP:
//!   <SB> + message + <EB><CR>
//! where SB = 0x0B, EB = 0x1C, CR = 0x0D
//!
//! Python equivalent concept: This is like writing a small protocol handler,
//! similar to how you'd frame messages with delimiters in a socket-based Python app.
//! Think of it like: b'\x0b' + message_bytes + b'\x1c\x0d'

// `const` is like a Python constant at module level (e.g., START_BYTE = 0x0B),
// but Rust enforces immutability at compile time. `u8` = unsigned 8-bit int (0–255).
const START_BYTE: u8 = 0x0B;
const END_BYTE: u8 = 0x1C;
const CARRIAGE_RETURN: u8 = 0x0D;

use thiserror::Error;

// `enum` in Rust is much more powerful than Python's Enum — each variant can hold data.
// The #[derive(Error, Debug)] macro auto-generates error trait implementations.
// Python equivalent: defining custom exception classes that inherit from Exception.
//
//   class MllpError(Exception): pass
//   class MissingStartByte(MllpError): ...
//   class MissingEndByte(MllpError): ...
//   class EmptyMessage(MllpError): ...
//
// The #[error("...")] attribute defines the string returned by `str(error)` / `__str__`.
#[derive(Error, Debug)]
pub enum MllpError {
    #[error("Message missing MLLP start byte (0x0B)")]
    MissingStartByte,
    #[error("Message missing MLLP end byte (0x1C) + CR (0x0D)")]
    MissingEndByte,
    #[error("Message contains no data between MLLP framing bytes")]
    EmptyMessage,
    #[error("Message contains invalid UTF-8")]
    InvalidEncoding,
}

/// Wrap a raw HL7 message string in MLLP framing bytes.
///
/// Python equivalent:
/// ```python
/// def wrap(message: str) -> bytes:
///     return b'\x0b' + message.encode('utf-8') + b'\x1c\x0d'
/// ```
//
// `pub` = public (accessible from other modules). Without `pub`, it's private by default.
// In Python everything is public; Rust defaults to private — you opt in to exposure.
//
// `&str` is a "string slice" — a borrowed, read-only view into string data owned by someone else.
// Python has no equivalent because Python strings are always reference-counted objects.
// Think of it as a lightweight pointer + length that lets you read the string without copying it.
// `Vec<u8>` is like Python's `bytearray` — a growable list of bytes you own and can return.
pub fn wrap(message: &str) -> Vec<u8> {
    // Vec::with_capacity pre-allocates memory for `n` elements but starts empty (length 0).
    // Python has no direct equivalent — it's like creating a list that won't need to resize.
    // Not required, but avoids repeated re-allocation as we push bytes.
    let mut frame = Vec::with_capacity(message.len() + 3);
    frame.push(START_BYTE);
    // extend_from_slice appends a slice of bytes — like bytearray.extend(message.encode())
    frame.extend_from_slice(message.as_bytes());
    frame.push(END_BYTE);
    frame.push(CARRIAGE_RETURN);
    frame
    // No `return` keyword needed — the last expression without a semicolon is returned.
    // This is idiomatic Rust. You *can* write `return frame;` but it's not the convention.
}

/// Unwrap an MLLP-framed message, returning the raw HL7 string.
///
/// Python equivalent:
/// ```python
/// def unwrap(data: bytes) -> str:
///     if not data or data[0] != 0x0b:
///         raise MissingStartByte()
///     end_pos = data.index(0x1c)  # raises ValueError if not found
///     return data[1:end_pos].decode('utf-8')
/// ```
//
// `&[u8]` is a "byte slice" — a borrowed view of bytes. Like receiving `bytes` in Python.
// `Result<String, MllpError>` is Rust's way of saying "this returns either a String or an error."
// Python equivalent: the function either returns a str or raises an MllpError exception.
// In Rust, errors are VALUES you return, not exceptions you throw. This forces callers
// to explicitly handle the error case — no silent unhandled exceptions.
pub fn unwrap(data: &[u8]) -> Result<String, MllpError> {
    if data.is_empty() || data[0] != START_BYTE {
        // `return Err(...)` is like `raise MissingStartByte()` in Python.
        return Err(MllpError::MissingStartByte);
    }

    // .iter().position(|&b| b == END_BYTE) — find the index of END_BYTE.
    // Like: next((i for i, b in enumerate(data) if b == END_BYTE), None)
    //
    // The |&b| b == END_BYTE part is a closure (lambda in Python): lambda b: b == END_BYTE
    // The & in |&b| is "pattern matching destructure" — it dereferences the byte.
    //
    // .ok_or(MllpError::MissingEndByte)? converts None → Err and unwraps Some → value.
    // The `?` operator is the key Rust pattern: if the Result is Err, return that error
    // immediately from this function. It's like writing:
    //   end_pos = find_end_byte(data)
    //   if end_pos is None: raise MissingEndByte()
    // ...but in one line.
    let end_pos = data.iter().position(|&b| b == END_BYTE)
        .ok_or(MllpError::MissingEndByte)?;

    if end_pos <= 1 {
        return Err(MllpError::EmptyMessage);
    }

    // &data[1..end_pos] is a slice — exactly like Python's data[1:end_pos]
    let hl7_bytes = &data[1..end_pos];

    // Convert raw bytes to a UTF-8 String. Like bytes.decode('utf-8') in Python.
    // .to_vec() copies the bytes (takes ownership), since String needs to own its data.
    // .map_err() converts the UTF-8 error into our MllpError type — like:
    //   try: return bytes.decode('utf-8')
    //   except UnicodeDecodeError: raise InvalidEncoding()
    String::from_utf8(hl7_bytes.to_vec())
        .map_err(|_| MllpError::InvalidEncoding)
}

// #[cfg(test)] means this module is only compiled when running `cargo test`.
// It's a compile-time conditional — the test code is stripped from release builds entirely.
// Python equivalent: like how pytest discovers test_*.py files, but enforced at compile time.
// `use super::*` imports everything from the parent module — like `from mllp import *`
#[cfg(test)]
mod tests {
    use super::*;

    // #[test] marks a function as a test case — like @pytest.mark or def test_...(self)
    #[test]
    fn test_wrap_and_unwrap_roundtrip() {
        let original = "MSH|^~\\&|SYS|FAC|REC|FAC|202301011200||ADT^A01|123|P|2.3";
        let wrapped = wrap(original);

        // assert_eq! is like Python's assert x == y, but with better error messages.
        assert_eq!(wrapped[0], START_BYTE);
        assert_eq!(wrapped[wrapped.len() - 2], END_BYTE);
        assert_eq!(wrapped[wrapped.len() - 1], CARRIAGE_RETURN);

        // .unwrap() on a Result panics if it's Err — like asserting no exception was raised.
        // Fine in tests, but avoid in production code (use `?` or `match` instead).
        let unwrapped = unwrap(&wrapped).unwrap();
        assert_eq!(unwrapped, original);
    }

    #[test]
    fn test_unwrap_missing_start_byte() {
        // b"..." creates a byte literal — like b"..." in Python.
        let bad_data = b"no start byte here";
        // .is_err() returns true if Result is Err — asserting an exception WOULD be raised.
        assert!(unwrap(bad_data).is_err());
    }

    #[test]
    fn test_unwrap_missing_end_byte() {
        // vec![...] creates a Vec<u8> — like bytearray([0x0b, ord('H'), ord('i')])
        let bad_data = vec![START_BYTE, b'H', b'i'];
        // &bad_data borrows the vec as a slice — passing by reference, not moving ownership.
        assert!(unwrap(&bad_data).is_err());
    }
}