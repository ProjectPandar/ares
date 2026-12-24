#[derive(Clone, Debug, PartialEq)]
pub enum PresetFileFailure {
    Message(String),
    NoMessage,
    NoNewline(String),
}

impl PresetFileFailure {
    pub fn text(&self) -> &str {
        match self {
            Self::Message(message) | Self::NoNewline(message) => message,
            Self::NoMessage => "",
        }
    }
}
