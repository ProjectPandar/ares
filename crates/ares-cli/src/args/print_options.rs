use std::collections::{BTreeMap, HashSet};

use ares_core::{
    ConfigOverrides, OptionValueKind, option_cli_spellings, option_definition,
    option_metadata_table,
};
use clap::{Arg, ArgAction, ArgMatches, Command, Error, error::ErrorKind};

use super::{Cli, booleans::native_bool, preset_lists};

const ID_PREFIX: &str = "print-option:";

pub(super) fn command() -> Command {
    let mut command = preset_lists::command();
    let mut owned: HashSet<String> = command
        .get_arguments()
        .flat_map(|arg| {
            arg.get_long()
                .into_iter()
                .chain(arg.get_all_aliases().into_iter().flatten())
        })
        .map(str::to_owned)
        .collect();

    for metadata in option_metadata_table() {
        let Some(definition) = option_definition(metadata.key) else {
            continue;
        };
        let parse: fn(&str) -> Result<String, String> = match definition.kind {
            OptionValueKind::Floats => parse_float_operand,
            OptionValueKind::FloatsOrPercents => parse_float_or_percent_operand,
            OptionValueKind::Percents => parse_percent_operand,
            OptionValueKind::Ints => parse_int_operand,
            OptionValueKind::Bools => parse_bool_operand,
            _ => continue,
        };
        if metadata.nullable && definition.kind != OptionValueKind::FloatsOrPercents {
            continue;
        }
        let mut names =
            option_cli_spellings(metadata.key).filter(|name| owned.insert(name.clone()));
        if let Some(long) = names.next() {
            let arg = Arg::new(format!("{ID_PREFIX}{}", metadata.key))
                .long(long)
                .aliases(names)
                .hide(true)
                .action(ArgAction::Append)
                .value_parser(parse);
            // Config.cpp:1843–1849,1876–1879: a bare coBools appends true
            // without consuming the next token.
            command = command.arg(if definition.kind == OptionValueKind::Bools {
                arg.num_args(0..=1)
                    .require_equals(true)
                    .default_missing_value("1")
            } else {
                arg.allow_hyphen_values(true)
            });
        }
    }
    command
}

fn parse_float_operand(operand: &str) -> Result<String, String> {
    operand
        .split(',')
        .all(|token| token.trim().parse::<f64>().is_ok_and(f64::is_finite))
        .then(|| operand.to_owned())
        .ok_or_else(|| "expected a comma-separated list of finite numbers".to_owned())
}

fn parse_float_or_percent_operand(operand: &str) -> Result<String, String> {
    ares_core::decode_float_or_percent_vector(operand).map(|values| values.join(","))
}

fn parse_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1298–1329: an optional input suffix is always serialized as `%`.
    operand
        .split(',')
        .map(|token| {
            let token = token.trim();
            let number = token.strip_suffix('%').unwrap_or(token).trim_end();
            number
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())?;
            Some(format!("{number}%"))
        })
        .collect::<Option<Vec<_>>>()
        .map(|values| values.join(","))
        .ok_or_else(|| "expected a comma-separated list of finite percentages".to_owned())
}

fn parse_int_operand(operand: &str) -> Result<String, String> {
    operand
        .split(',')
        // Config.hpp:1083,1143–1150: INT_MAX is reserved for nil.
        .all(|token| {
            token
                .trim()
                .parse::<i32>()
                .is_ok_and(|value| value != i32::MAX)
        })
        .then(|| operand.to_owned())
        .ok_or_else(|| {
            "expected a comma-separated list of signed 32-bit integers, excluding INT_MAX"
                .to_owned()
        })
}

fn parse_bool_operand(operand: &str) -> Result<String, String> {
    if operand.is_empty() {
        return Ok("1".to_owned());
    }
    // Config.cpp:1754–1782 normalizes each element before deserializing.
    operand
        .split(',')
        .map(|item| native_bool(item).map(|value| if value { "1" } else { "0" }))
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(","))
        .map_err(str::to_owned)
}

pub(super) fn resolve(cli: &Cli, matches: &ArgMatches) -> ConfigOverrides {
    // Config.cpp:1864–1894: the first occurrence clears defaults; every
    // occurrence then appends its elements in order.
    let entries: BTreeMap<&str, Vec<&str>> = matches
        .ids()
        .filter_map(|id| {
            let key = id.as_str().strip_prefix(ID_PREFIX)?;
            let operands = matches.get_many::<String>(id.as_str())?;
            let values = operands.flat_map(|operand| operand.split_terminator(',').map(str::trim));
            Some((key, values.collect()))
        })
        .collect();
    if entries.is_empty() {
        return ConfigOverrides::default();
    }
    if let Some((key, _)) = entries.iter().find(|(_, values)| values.is_empty()) {
        Error::raw(
            ErrorKind::ValueValidation,
            format!("{key}: float-or-percent vector override must contain at least one element"),
        )
        .exit();
    }
    // Config.cpp:715–735 and GCodeWriter.cpp:1683–1689 propagate and cast NaN.
    if entries
        .get("initial_layer_travel_speed")
        .is_some_and(|values| values.first() == Some(&"nil"))
    {
        Error::raw(
            ErrorKind::ValueValidation,
            "initial_layer_travel_speed: first element must not be nil",
        )
        .exit();
    }

    let args = &cli.direct;
    if cli.command.is_some()
        || !args.supports_single_loaded_stl_slice()
        || !args.arrange.disabled()
        || args.export_stl
        || args.export_statistics
        || !args.clone_objects.is_empty()
    {
        Error::raw(
            ErrorKind::ArgumentConflict,
            "print options require one STL with loaded presets, --slice 0, --arrange 0 and --outputdir, without export or cloning",
        )
        .exit();
    }

    let json = serde_json::to_vec(&entries).expect("print option keys and values are strings");
    ConfigOverrides::from_json(&json)
        .and_then(|overrides| {
            overrides.validate_cli_config()?;
            Ok(overrides)
        })
        .unwrap_or_else(|error| Error::raw(ErrorKind::ValueValidation, error.to_string()).exit())
}
