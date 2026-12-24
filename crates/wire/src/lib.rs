//! Version-one foundation slice. Decode a complete, bounded frame at a time.
mod coordination;
pub mod fixture;
pub mod local;
mod types;
pub use coordination::*;

pub use types::*;

pub const MAX_FRAME: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub enum CodecError {
    TooLarge,
    MissingDelimiter,
    InvalidFrame,
}

pub fn decode(line: &[u8]) -> Result<Frame, CodecError> {
    if line.len() > MAX_FRAME {
        return Err(CodecError::TooLarge);
    }
    let bytes = line
        .strip_suffix(b"\n")
        .ok_or(CodecError::MissingDelimiter)?;
    if bytes.contains(&b'\n') || bytes.contains(&b'\r') {
        return Err(CodecError::InvalidFrame);
    }
    // Decode directly into closed records. An intermediate JSON map would drop
    // duplicate fields before serde could reject them.
    serde_json::from_slice(bytes).map_err(|_| CodecError::InvalidFrame)
}

pub fn encode(frame: &Frame) -> Result<Vec<u8>, CodecError> {
    let mut buf = serde_json::to_vec(frame).map_err(|_| CodecError::InvalidFrame)?;
    buf.push(b'\n');
    if buf.len() > MAX_FRAME {
        return Err(CodecError::TooLarge);
    }
    Ok(buf)
}
