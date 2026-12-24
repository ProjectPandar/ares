#[derive(Clone, Debug, PartialEq)]
pub enum PresetFileFailure {
    Message(String),
    /// Native writes this reason only to its log.
    Logged(String),
    NoNewline(String),
}

impl PresetFileFailure {
    pub fn text(&self) -> &str {
        match self {
            Self::Message(message) | Self::NoNewline(message) | Self::Logged(message) => message,
        }
    }
}
