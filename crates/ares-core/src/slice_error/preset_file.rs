use std::fmt;

use crate::options::LexicalError;

/// One typed preset-option failure. `EmptyNumericElement` is the Ares-only
/// typed refusal (stderr + exit 1); the other lexical errors are Native
/// exceptions (logged, silent stderr, exit 251).
#[derive(Clone, Debug, PartialEq)]
pub struct PresetOptionFailure {
    pub key: String,
    pub file: String,
    pub error: LexicalError,
}

impl PresetOptionFailure {
    pub fn is_refusal(&self) -> bool {
        matches!(self.error, LexicalError::EmptyNumericElement)
    }

    pub fn log_reason(&self) -> String {
        match &self.error {
            LexicalError::NonNullableNil(_) => {
                "Deserializing nil into a non-nullable object".to_owned()
            }
            LexicalError::Invalid(message) => message.clone(),
            LexicalError::ScalarOverflow => self.error.to_string(),
            LexicalError::EmptyNumericElement => self.error.to_string(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PresetFileFailure {
    Message(String),
    /// Native writes this reason only to its log.
    Logged(String),
    NoMessage,
    NoNewline(String),
    PresetOption(PresetOptionFailure),
}

impl PresetFileFailure {
    pub fn text(&self) -> String {
        match self {
            Self::Message(message) | Self::NoNewline(message) | Self::Logged(message) => {
                message.clone()
            }
            Self::NoMessage => String::new(),
            Self::PresetOption(failure) => failure.to_string(),
        }
    }
}

impl fmt::Display for PresetOptionFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_refusal() {
            return write!(
                f,
                "option {} has an empty numeric element; Native reads an uninitialized value (undefined behaviour)",
                self.key
            );
        }
        if self.key.is_empty() {
            write!(f, "profile option JSON is invalid: {}", self.error)
        } else {
            write!(
                f,
                "profile option JSON is invalid: invalid Orca option {}: {}",
                self.key, self.error
            )
        }
    }
}

impl fmt::Display for PresetFileFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) | Self::NoNewline(message) | Self::Logged(message) => {
                f.write_str(message)
            }
            Self::NoMessage => Ok(()),
            Self::PresetOption(failure) => fmt::Display::fmt(failure, f),
        }
    }
}
