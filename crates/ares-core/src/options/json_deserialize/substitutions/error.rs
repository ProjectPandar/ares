/// Errors from the embedded `load_from_json` pass: a JSON/parse failure keeps
/// the existing nonfatal empty-config recovery, while a typed refusal stands in
/// for an upstream undefined-behaviour read.
#[derive(Debug)]
pub(crate) enum EmbeddedLoadError {
    Parse(String),
    Refusal(String),
}

impl std::fmt::Display for EmbeddedLoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(message) | Self::Refusal(message) => f.write_str(message),
        }
    }
}

impl EmbeddedLoadError {
    pub(crate) fn into_slice_error(self) -> crate::SliceError {
        crate::SliceError::InvalidInput(self.to_string())
    }
}
