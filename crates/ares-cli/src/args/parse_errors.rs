use std::io::Write;

use clap::error::{ContextKind, ErrorKind};

const QUOTED_STRING_ERRORS: [&str; 3] = [
    "expected semicolon after quoted Orca string",
    "trailing escape in quoted Orca string",
    "unterminated quoted Orca string",
];

pub(crate) fn option_token(key: &str) -> String {
    ares_core::option_cli_spellings(key)
        .next()
        .unwrap_or_else(|| key.replace('_', "-"))
}

pub(super) fn exit(error: clap::Error) -> ! {
    if let Some(message) = direct_message(&error) {
        report(&message);
    }
    error.exit()
}

pub(crate) fn is_value_error(error: &clap::Error) -> bool {
    matches!(
        error.kind(),
        ErrorKind::InvalidValue | ErrorKind::ValueValidation
    )
}

pub(crate) fn report_unknown_option(token: &str) -> ! {
    report(&format!("Invalid option --{token}"));
}

pub(crate) fn report_missing_value(token: &str) -> ! {
    report(&format!("Need values for option --{token}"));
}

pub(crate) fn report_invalid_value(token: &str) -> ! {
    report(&format!("Invalid value for option --{token}"));
}

pub(crate) fn report_cli_string_error(error: &ares_core::SliceError) {
    let ares_core::SliceError::InvalidInput(message) = error else {
        return;
    };
    let Some(token) = message.lines().find_map(|line| {
        let (key, reason) = line.split_once(": ")?;
        QUOTED_STRING_ERRORS
            .contains(&reason.trim())
            .then(|| option_token(key))
    }) else {
        return;
    };
    report_invalid_value(&token);
}

fn report(message: &str) -> ! {
    eprintln!("{message}");
    eprintln!();
    eprintln!("setup params error");
    super::print_help();
    let _ = std::io::stdout().flush();
    std::process::exit(254);
}

fn direct_message(error: &clap::Error) -> Option<String> {
    if subcommand_error(error) {
        return None;
    }
    match error.kind() {
        ErrorKind::UnknownArgument => {
            option_token_from_error(error).map(|token| format!("Invalid option --{token}"))
        }
        ErrorKind::InvalidValue => option_token_from_error(error)
            .map(|token| format!("Invalid value for option --{token}")),
        ErrorKind::ValueValidation => option_token_from_error(error)
            .map(|token| format!("Invalid value for option --{token}")),
        _ => None,
    }
}

fn option_token_from_error(error: &clap::Error) -> Option<String> {
    let raw = error.get(ContextKind::InvalidArg)?.to_string();
    let token = raw
        .strip_prefix("--")
        .or_else(|| raw.strip_prefix('-'))
        .unwrap_or(&raw);
    let token = token
        .split(|character: char| character.is_whitespace() || matches!(character, '=' | '<' | '['))
        .next()
        .unwrap_or(token);
    (!token.is_empty()).then(|| token.to_owned())
}

fn subcommand_error(error: &clap::Error) -> bool {
    let usage = error
        .get(ContextKind::Usage)
        .map(|value| value.to_string())
        .unwrap_or_default();
    usage.lines().any(|line| {
        let line = line.trim_start();
        line.starts_with("Usage: ares slice") || line.starts_with("Usage: ares ares-slice-session")
    })
}
