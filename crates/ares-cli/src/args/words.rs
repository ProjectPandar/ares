use std::{any::TypeId, collections::HashMap, ffi::OsString};

use ares_core::{OptionValueKind, option_definition};
use clap::{Arg, Command};

pub(crate) struct Normalized {
    pub(crate) argv: Vec<OsString>,
    pub(crate) error: Option<WordError>,
}

pub(crate) enum WordError {
    Unknown(String),
    MissingValue(String),
}

#[derive(Clone, Copy)]
struct OptionInfo {
    boolean: bool,
}

fn option_info(arg: &Arg) -> OptionInfo {
    let boolean = match arg.get_id().as_str().strip_prefix("print-option:") {
        Some(key) => option_definition(key).is_some_and(|definition| {
            matches!(
                definition.kind,
                OptionValueKind::Bool | OptionValueKind::Bools | OptionValueKind::BoolsNullable
            )
        }),
        None => arg.get_value_parser().type_id() == TypeId::of::<bool>(),
    };
    OptionInfo { boolean }
}

fn option_table(command: &Command) -> HashMap<String, OptionInfo> {
    let mut table = HashMap::new();
    for arg in command.get_arguments() {
        let info = option_info(arg);
        for name in arg
            .get_long()
            .into_iter()
            .chain(arg.get_all_aliases().into_iter().flatten())
        {
            table.insert(name.to_owned(), info);
        }
        if let Some(short) = arg.get_short() {
            table.insert(short.to_string(), info);
        }
    }
    table
}

pub(crate) fn int_vector_element(value: &str) -> Result<i32, String> {
    ares_core::cli_int_vector_element(value)
}

fn is_subcommand(argv: &[OsString]) -> bool {
    argv.get(1)
        .and_then(|word| word.to_str())
        .is_some_and(|word| matches!(word, "slice" | "ares-slice-session"))
}

fn split_word(token: &str) -> (&str, Option<&str>) {
    let body = token
        .strip_prefix("--")
        .unwrap_or_else(|| token.strip_prefix('-').unwrap_or(token));
    match body.split_once('=') {
        Some((name, value)) => (name, Some(value)),
        None => (body, None),
    }
}

pub(crate) fn normalize(command: &Command, argv: &[OsString]) -> Normalized {
    if is_subcommand(argv) {
        return Normalized {
            argv: argv.to_vec(),
            error: None,
        };
    }
    let table = option_table(command);
    let mut options = Vec::new();
    let mut inputs = Vec::new();
    let mut parse_options = true;
    let mut index = 1;
    let mut error = None;
    while index < argv.len() {
        let token = &argv[index];
        let text = token.to_str();
        let starts_dash = token
            .as_encoded_bytes()
            .first()
            .is_some_and(|byte| *byte == b'-');
        if !parse_options || !starts_dash {
            inputs.push(token.clone());
            index += 1;
            continue;
        }
        #[cfg(target_os = "macos")]
        if text.is_some_and(|word| word.starts_with("-psn_")) {
            index += 1;
            continue;
        }
        let Some(text) = text else {
            error = Some(WordError::Unknown(token.to_string_lossy().into_owned()));
            break;
        };
        if text == "--" {
            parse_options = false;
            index += 1;
            continue;
        }
        let (name, attached) = split_word(text);
        let Some(info) = table.get(name) else {
            error = Some(WordError::Unknown(name.to_owned()));
            break;
        };
        if info.boolean {
            let value = attached.filter(|value| !value.is_empty()).unwrap_or("1");
            options.push(OsString::from(format!("--{name}={value}")));
            index += 1;
            continue;
        }
        let value = match attached.filter(|value| !value.is_empty()) {
            Some(value) => OsString::from(value),
            None => {
                if index + 1 == argv.len() {
                    error = Some(WordError::MissingValue(name.to_owned()));
                    break;
                }
                index += 1;
                argv[index].clone()
            }
        };
        if value.is_empty()
            && matches!(name, "skip-objects" | "clone-objects" | "load-filament-ids")
        {
            index += 1;
            continue;
        }
        let mut option = OsString::from(format!("--{name}="));
        option.push(value);
        options.push(option);
        index += 1;
    }
    if !inputs.is_empty() {
        options.push(OsString::from("--"));
        options.extend(inputs);
    }
    Normalized {
        argv: std::iter::once(argv[0].clone()).chain(options).collect(),
        error,
    }
}
