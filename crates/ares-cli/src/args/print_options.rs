use std::collections::{BTreeMap, HashSet};

use ares_core::{
    ConfigOverrides, OptionDefinition, OptionMetadata, OptionValueKind, option_cli_spellings,
    option_definition, option_metadata_table,
};
use clap::{
    Arg, ArgAction, ArgMatches, Command, Error,
    builder::{PossibleValuesParser, ValueParser},
    error::ErrorKind,
};

use super::{Cli, booleans::native_bool, points_groups, preset_lists, saved_transform};

const ID_PREFIX: &str = "print-option:";

fn is_int_vector(key: &str) -> bool {
    option_definition(key).is_some_and(|definition| {
        matches!(
            definition.kind,
            OptionValueKind::Ints | OptionValueKind::IntsNullable
        )
    })
}

pub(super) fn command() -> Command {
    let mut command = preset_lists::command();
    let owned_int_vectors: Vec<_> = command
        .get_arguments()
        .map(Arg::get_id)
        .filter(|id| is_int_vector(id.as_str()))
        .cloned()
        .collect();
    for id in owned_int_vectors {
        command = command.mut_arg(id, |arg| arg.action(ArgAction::Append));
    }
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
        let parser = match definition.kind {
            OptionValueKind::Float => ValueParser::new(parse_scalar_float_operand),
            OptionValueKind::Int => ValueParser::new(parse_scalar_int_operand),
            OptionValueKind::Percent => ValueParser::new(parse_scalar_percent_operand),
            OptionValueKind::FloatOrPercent => {
                ValueParser::new(parse_scalar_float_or_percent_operand)
            }
            OptionValueKind::Floats => ValueParser::new(parse_float_operand),
            OptionValueKind::FloatsOrPercents => ValueParser::new(parse_float_or_percent_operand),
            OptionValueKind::Percents => ValueParser::new(parse_percent_operand),
            OptionValueKind::Ints | OptionValueKind::IntsNullable => {
                let nullable = definition.kind == OptionValueKind::IntsNullable;
                ValueParser::new(move |operand: &str| parse_int_operand(operand, nullable))
            }
            OptionValueKind::Bool => ValueParser::new(parse_scalar_bool_operand),
            OptionValueKind::String => ValueParser::new(parse_scalar_string_operand),
            OptionValueKind::Bools => ValueParser::new(parse_bool_operand),
            OptionValueKind::BoolsNullable => ValueParser::new(parse_bool_nullable_operand),
            OptionValueKind::Enum => {
                let keys = enum_keys(definition, metadata);
                PossibleValuesParser::new(keys.iter().copied()).into()
            }
            OptionValueKind::EnumsNullable => {
                let keys = enum_keys(definition, metadata);
                ValueParser::new(move |operand: &str| parse_enum_nullable_operand(operand, keys))
            }
            OptionValueKind::Enums => {
                let keys = enum_keys(definition, metadata);
                ValueParser::new(move |operand: &str| parse_enum_operand(operand, keys))
            }
            OptionValueKind::Points => ValueParser::new(parse_points_operand),
            OptionValueKind::PointsGroups => ValueParser::new(points_groups::parse_operand),
            _ => continue,
        };
        let mut names =
            option_cli_spellings(metadata.key).filter(|name| owned.insert(name.clone()));
        if let Some(long) = names.next() {
            let arg = Arg::new(format!("{ID_PREFIX}{}", metadata.key))
                .long(long)
                .aliases(names)
                .hide(true)
                .action(ArgAction::Append)
                .value_parser(parser);
            // Config.cpp:1843-1849,1876-1879,1900-1905: a bare coBool/coBools
            // flag is true without consuming the next token. The bare nullable
            // form appends one true element upstream through a cast between
            // unrelated classes (Config.cpp:1879-1881, Config.hpp:2066-2067);
            // only that measured append is ported (ARD-0117), so nullable bool
            // vectors take the same optional attached operand, defaulting to 1.
            let bare_bool = matches!(
                definition.kind,
                OptionValueKind::Bool | OptionValueKind::Bools | OptionValueKind::BoolsNullable
            );
            command = command.arg(if bare_bool {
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

fn parse_scalar_float_operand(operand: &str) -> Result<String, String> {
    let token = operand.trim();
    token
        .parse::<f64>()
        .is_ok_and(f64::is_finite)
        .then(|| token.to_owned())
        .ok_or_else(|| "expected a single finite number".to_owned())
}

fn parse_scalar_int_operand(operand: &str) -> Result<String, String> {
    let token = operand.trim();
    token
        .parse::<i32>()
        .is_ok()
        .then(|| token.to_owned())
        .ok_or_else(|| "expected a single signed 32-bit integer".to_owned())
}

fn parse_scalar_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1253,1262-1273: an optional input suffix is always serialized as `%`.
    let token = operand.trim();
    let number = token.strip_suffix('%').unwrap_or(token).trim_end();
    number
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|_| format!("{number}%"))
        .ok_or_else(|| "expected a single finite percentage".to_owned())
}

fn parse_scalar_float_or_percent_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1371-1392: serialize appends `%` only for percent values;
    // deserialize streams the number and flags percent from a trailing `%`.
    let token = operand.trim();
    let (number, percent) = match token.strip_suffix('%') {
        Some(number) => (number.trim_end(), true),
        None => (token, false),
    };
    number
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .map(|_| {
            if percent {
                format!("{number}%")
            } else {
                number.to_owned()
            }
        })
        .ok_or_else(|| "expected a single finite number or percentage".to_owned())
}

fn parse_scalar_bool_operand(operand: &str) -> Result<String, String> {
    if operand.trim().is_empty() {
        return Ok("1".to_owned());
    }
    // Config.cpp:1758–1777: normalize the single operand before deserializing.
    native_bool(operand)
        .map(|value| if value { "1" } else { "0" }.to_owned())
        .map_err(str::to_owned)
}

fn parse_scalar_string_operand(operand: &str) -> Result<String, String> {
    // Config.cpp:1907-1910: a coString operand is stored verbatim, with
    // no unescaping and no comma splitting.
    Ok(operand.to_owned())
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

fn parse_int_operand(operand: &str, nullable: bool) -> Result<String, String> {
    operand
        .split(',')
        .map(str::trim)
        // Config.hpp:1083,1143–1150: INT_MAX is reserved for nil.
        .all(|token| {
            (nullable && token == "nil")
                || token.parse::<i32>().is_ok_and(|value| value != i32::MAX)
        })
        .then(|| operand.to_owned())
        .ok_or_else(|| {
            let suffix = if nullable { " or nil" } else { "" };
            format!("expected a comma-separated list of signed 32-bit integers (excluding INT_MAX){suffix}")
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

fn parse_bool_nullable_operand(operand: &str) -> Result<String, String> {
    // Config.cpp:1754–1782 normalizes each element before deserializing;
    // Config.hpp:2026-2028 additionally accepts the `nil` sentinel.
    parse_nullable_vector_operand(operand, true, |item| {
        native_bool(item)
            .map(|value| if value { "1" } else { "0" }.to_owned())
            .map_err(str::to_owned)
    })
}

fn parse_enum_nullable_operand(
    operand: &str,
    keys: &'static [&'static str],
) -> Result<String, String> {
    // Config.hpp:2267-2289: each element must be `nil` or an exact key-map entry.
    parse_nullable_vector_operand(operand, true, |item| {
        keys.contains(&item)
            .then(|| item.to_owned())
            .ok_or_else(|| "expected a comma-separated list of enum keys or nil".to_owned())
    })
}

fn parse_enum_operand(operand: &str, keys: &'static [&'static str]) -> Result<String, String> {
    // Config.hpp:2275-2279: `nil` into a non-nullable enum vector is an
    // invalid value, so only exact key-map entries are accepted.
    parse_nullable_vector_operand(operand, false, |item| {
        keys.contains(&item)
            .then(|| item.to_owned())
            .ok_or_else(|| "expected a comma-separated list of enum keys".to_owned())
    })
}

fn parse_points_operand(operand: &str) -> Result<String, String> {
    // Config.hpp:1623-1625: extended exclusion-volume syntax (`|`, `;` or
    // `..`) is rejected; every other operand passes verbatim to the lenient
    // core decode, which reads missing or non-numeric coordinates as zero.
    if operand.contains('|') || operand.contains(';') || operand.contains("..") {
        Err("expected comma-separated x/y points without extended syntax".to_owned())
    } else {
        Ok(operand.to_owned())
    }
}

fn parse_nullable_vector_operand(
    operand: &str,
    nullable: bool,
    element: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    // Config.hpp:2273: the comma split emits no trailing empty item, which
    // `split_terminator` mirrors, matching `resolve()` below.
    let items: Vec<&str> = operand.split_terminator(',').map(str::trim).collect();
    if items.is_empty() {
        return Err("expected a comma-separated list with at least one element".to_owned());
    }
    items
        .iter()
        .map(|item| {
            if nullable && *item == "nil" {
                Ok("nil".to_owned())
            } else {
                element(item)
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(","))
}

fn enum_keys(definition: &OptionDefinition, metadata: &OptionMetadata) -> &'static [&'static str] {
    definition.enum_type_keys.unwrap_or(metadata.enum_values)
}

fn saved_project_route(args: &super::DirectSliceArgs) -> bool {
    let saved_project = matches!(
        args.inputs.as_slice(),
        [input] if crate::input_extension(input).as_deref() == Some("3mf")
    );
    saved_project
        && (saved_transform::supports_saved_slice(args)
            || args.export_3mf.is_some()
            || args.export_settings.is_some())
}

pub(super) fn resolve(cli: &Cli, matches: &ArgMatches) -> ConfigOverrides {
    let args = &cli.direct;
    let direct_print = cli.command.is_none()
        && args.supports_single_loaded_stl_slice()
        && args.arrange.disabled()
        && !args.export_stl
        && !args.export_statistics
        && args.clone_objects.is_empty();
    let admitted = direct_print || (cli.command.is_none() && saved_project_route(args));
    // Config.cpp:1864–1916: accumulate each vector in argv order, replacing
    // the base vector once. For a scalar, only the last operand is applied.
    let mut entries: BTreeMap<&str, Vec<String>> = matches
        .ids()
        .filter_map(|id| {
            let key = id.as_str().strip_prefix(ID_PREFIX)?;
            let mut operands = matches.get_many::<String>(id.as_str())?;
            let values = if matches!(
                option_definition(key).unwrap().kind,
                OptionValueKind::Enum
                    | OptionValueKind::Float
                    | OptionValueKind::Int
                    | OptionValueKind::Percent
                    | OptionValueKind::FloatOrPercent
                    | OptionValueKind::Bool
                    | OptionValueKind::String
            ) {
                operands.next_back().cloned().into_iter().collect()
            } else if option_definition(key).unwrap().kind == OptionValueKind::PointsGroups {
                vec![points_groups::join_operands(operands)]
            } else {
                operands
                    .flat_map(|operand| operand.split_terminator(',').map(str::trim))
                    .map(str::to_owned)
                    .collect()
            };
            Some((key, values))
        })
        .collect();
    if direct_print {
        // Clap has already appended the comma-delimited elements of owned vectors.
        entries.extend(
            matches
                .ids()
                .map(clap::Id::as_str)
                .filter(|key| is_int_vector(key))
                .filter_map(|key| {
                    let values = matches.get_many::<i32>(key)?;
                    Some((key, values.map(i32::to_string).collect()))
                }),
        );
    }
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

    if !admitted {
        Error::raw(
            ErrorKind::ArgumentConflict,
            "print options require one STL with loaded presets, --slice 0, --arrange 0 and --outputdir, without export or cloning, or a saved 3MF print route",
        )
        .exit();
    }

    let json = serde_json::to_vec(&entries).expect("print option keys and values are strings");
    let overrides = ConfigOverrides::from_cli_json(&json)
        .unwrap_or_else(|error| Error::raw(ErrorKind::ValueValidation, error.to_string()).exit());
    crate::failure::validate_cli_config(&overrides);
    overrides
}
