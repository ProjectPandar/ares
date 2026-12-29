use std::collections::{BTreeMap, HashSet};

use ares_core::{
    ConfigOverrides, OptionDefinition, OptionMetadata, OptionValueKind, cli_scalar_uses_legacy,
    option_cli_spellings, option_definition, option_definitions, option_metadata_table,
};
use clap::{
    Arg, ArgAction, ArgMatches, Command, Error,
    builder::{PossibleValuesParser, TypedValueParser, ValueParser},
    error::ErrorKind,
};

use super::{Cli, points_groups, preset_lists, strings};
use legacy_scalar::{LegacyScalarParser, ScalarOperand};
pub(super) use operands::parse_nozzle_volume_type;
use operands::*;

mod legacy_scalar;
mod operands;

const ID_PREFIX: &str = "print-option:";

fn is_int_vector(key: &str) -> bool {
    option_definition(key).is_some_and(|definition| {
        matches!(
            definition.kind,
            OptionValueKind::Ints | OptionValueKind::IntsNullable
        )
    })
}

fn allows_empty_vector(key: &str) -> bool {
    option_definition(key).is_some_and(|definition| {
        matches!(
            definition.kind,
            OptionValueKind::Ints
                | OptionValueKind::IntsNullable
                | OptionValueKind::Points
                | OptionValueKind::Enums
                | OptionValueKind::EnumsNullable
        ) || (definition.kind == OptionValueKind::FloatsOrPercents
            && key != "internal_bridge_speed")
    })
}

fn legacy_scalar_parser<P>(key: &'static str, kind: OptionValueKind, inner: P) -> ValueParser
where
    P: TypedValueParser<Value = String>,
{
    ValueParser::new(LegacyScalarParser::new(key, kind, inner))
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

    let metadata_keys: HashSet<&str> = option_metadata_table()
        .iter()
        .map(|metadata| metadata.key)
        .collect();
    let extra_metadata: Vec<OptionMetadata> = option_definitions()
        .iter()
        .filter(|definition| !metadata_keys.contains(definition.key))
        .map(|definition| OptionMetadata {
            key: definition.key,
            enum_values: definition.enum_type_keys.unwrap_or(&[]),
            min: None,
            max: None,
            nullable: matches!(
                definition.kind,
                OptionValueKind::FloatsNullable
                    | OptionValueKind::IntsNullable
                    | OptionValueKind::BoolsNullable
                    | OptionValueKind::EnumsNullable
                    | OptionValueKind::PercentsNullable
            ),
        })
        .collect();
    for metadata in option_metadata_table().iter().chain(extra_metadata.iter()) {
        let Some(definition) = option_definition(metadata.key) else {
            continue;
        };
        let parser = match definition.kind {
            OptionValueKind::Float => {
                legacy_scalar_parser(metadata.key, definition.kind, parse_scalar_float_operand)
            }
            OptionValueKind::Int => {
                legacy_scalar_parser(metadata.key, definition.kind, parse_scalar_int_operand)
            }
            OptionValueKind::Percent => {
                legacy_scalar_parser(metadata.key, definition.kind, parse_scalar_percent_operand)
            }
            OptionValueKind::FloatOrPercent => legacy_scalar_parser(
                metadata.key,
                definition.kind,
                parse_scalar_float_or_percent_operand,
            ),
            OptionValueKind::Floats
            | OptionValueKind::FloatsNullable
            | OptionValueKind::Percents
            | OptionValueKind::PercentsNullable => {
                let percent = matches!(
                    definition.kind,
                    OptionValueKind::Percents | OptionValueKind::PercentsNullable
                );
                let nullable = matches!(
                    definition.kind,
                    OptionValueKind::FloatsNullable | OptionValueKind::PercentsNullable
                );
                ValueParser::new(move |operand: &str| {
                    ares_core::decode_numeric_vector(operand, percent, nullable)
                        .map(|values| values.join(","))
                })
            }
            OptionValueKind::FloatsOrPercents => ValueParser::new(parse_float_or_percent_operand),
            OptionValueKind::Ints | OptionValueKind::IntsNullable => {
                let nullable = definition.kind == OptionValueKind::IntsNullable;
                ValueParser::new(move |operand: &str| parse_int_operand(operand, nullable))
            }
            OptionValueKind::Bool => ValueParser::new(parse_scalar_bool_operand),
            OptionValueKind::String => ValueParser::new(parse_scalar_string_operand),
            OptionValueKind::Point => {
                legacy_scalar_parser(metadata.key, definition.kind, parse_scalar_point_operand)
            }
            OptionValueKind::Bools => ValueParser::new(parse_bool_operand),
            OptionValueKind::BoolsNullable => ValueParser::new(parse_bool_nullable_operand),
            OptionValueKind::Enum => {
                let keys = enum_keys(definition, metadata);
                if keys.is_empty() {
                    ValueParser::new(parse_scalar_string_operand)
                } else {
                    legacy_scalar_parser(
                        metadata.key,
                        definition.kind,
                        PossibleValuesParser::new(keys.iter().copied()),
                    )
                }
            }
            OptionValueKind::EnumsNullable => {
                let keys = enum_keys(definition, metadata);
                if keys.is_empty() {
                    ValueParser::new(parse_scalar_string_operand)
                } else {
                    nullable_enum_parser(keys)
                }
            }
            OptionValueKind::Enums => {
                let keys = enum_keys(definition, metadata);
                if keys.is_empty() {
                    ValueParser::new(parse_scalar_string_operand)
                } else {
                    ValueParser::new(move |operand: &str| parse_enum_operand(operand, keys))
                }
            }
            OptionValueKind::Points => ValueParser::new(points_groups::parse_points_operand),
            OptionValueKind::PointsGroups => ValueParser::new(points_groups::parse_operand),
            OptionValueKind::Strings => strings::parser(metadata.key),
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
            // only that measured append is ported (ARD-0117).
            command = command.arg(arg);
        }
    }
    command.args_override_self(true)
}

fn enum_keys(definition: &OptionDefinition, metadata: &OptionMetadata) -> &'static [&'static str] {
    definition.enum_type_keys.unwrap_or(metadata.enum_values)
}

fn nullable_enum_parser(keys: &'static [&'static str]) -> ValueParser {
    ValueParser::new(move |operand: &str| parse_enum_nullable_operand(operand, keys))
}

pub(super) fn resolve(cli: &Cli, matches: &ArgMatches) -> ConfigOverrides {
    let direct_print = cli.command.is_none();
    // Config.cpp:1864–1916: accumulate each vector in argv order, replacing
    // the base vector once. For a scalar, only the last operand is applied.
    let mut entries: BTreeMap<String, Vec<String>> = matches
        .ids()
        .filter_map(|id| {
            let key = id.as_str().strip_prefix(ID_PREFIX)?;
            let definition = option_definition(key).unwrap();
            if cli_scalar_uses_legacy(definition.kind) {
                let operands = matches.get_many::<ScalarOperand>(id.as_str())?;
                let mut cleared = false;
                let resolved = operands.rev().find_map(|operand| match operand {
                    ScalarOperand::Value { key, value } => Some((key.clone(), vec![value.clone()])),
                    ScalarOperand::Cleared => {
                        cleared = true;
                        None
                    }
                });
                return resolved.or_else(|| {
                    cleared.then(|| (key.to_owned(), vec![definition.default_value.to_owned()]))
                });
            }
            let mut operands = matches.get_many::<String>(id.as_str())?;
            let values = if matches!(
                definition.kind,
                OptionValueKind::Bool | OptionValueKind::String
            ) {
                operands.next_back().cloned().into_iter().collect()
            } else if definition.kind == OptionValueKind::PointsGroups {
                vec![points_groups::join_operands(operands)]
            } else if definition.kind == OptionValueKind::Strings {
                vec![strings::join_operands(operands)]
            } else {
                operands
                    .flat_map(|operand| operand.split_terminator(',').map(str::trim))
                    .map(str::to_owned)
                    .collect()
            };
            Some((key.to_owned(), values))
        })
        .collect();
    if direct_print {
        entries.extend(
            matches
                .ids()
                .map(clap::Id::as_str)
                .filter(|key| is_int_vector(key))
                .filter_map(|key| {
                    let values =
                        if let Ok(Some(maps)) = matches.try_get_many::<super::CliIntMap>(key) {
                            maps.flat_map(|map| map.values.iter().map(i32::to_string))
                                .collect()
                        } else {
                            matches.get_many::<i32>(key)?.map(i32::to_string).collect()
                        };
                    Some((key.to_owned(), values))
                }),
        );
        if let Some(operands) = matches.get_many::<String>("nozzle_volume_type") {
            entries.insert(
                "nozzle_volume_type".to_owned(),
                flatten_enum_operands(operands),
            );
        }
    }
    if entries.is_empty() {
        return ConfigOverrides::default();
    }
    if let Some((key, _)) = entries
        .iter()
        .find(|(key, values)| values.is_empty() && !allows_empty_vector(key))
    {
        super::parse_errors::report_invalid_value(&super::parse_errors::option_token(key));
    }

    let json = serde_json::to_vec(&entries).expect("print option keys and values are strings");
    let overrides = ConfigOverrides::from_cli_json(&json)
        .unwrap_or_else(|error| Error::raw(ErrorKind::ValueValidation, error.to_string()).exit());
    crate::failure::validate_cli_config(&overrides);
    overrides
}
