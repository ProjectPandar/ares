use crate::SliceError;

mod read;
mod write;

impl super::WindowSliceSnapshot {
    /// Encodes the window slice facts into one versioned little-endian hand-over buffer.
    pub fn to_handover_bytes(&self) -> Result<Vec<u8>, SliceError> {
        write::encode(self)
    }

    /// Decodes a buffer written by `to_handover_bytes`.
    pub fn from_handover_bytes(bytes: &[u8]) -> Result<Self, SliceError> {
        read::decode(bytes)
    }
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(format!("slice hand-over: {}", message.into()))
}
