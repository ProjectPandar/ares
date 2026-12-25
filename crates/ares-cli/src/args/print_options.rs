use std::collections::{BTreeMap, HashSet};

use ares_core::{
    ConfigOverrides, OptionDefinition, OptionMetadata, OptionValueKind, cli_scalar_uses_legacy,
    option_cli_spellings, option_definition, option_metadata_table,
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
        )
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

    for metadata in option_metadata_table() {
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
                legacy_scalar_parser(
                    metadata.key,
                    definition.kind,
                    PossibleValuesParser::new(keys.iter().copied()),
                )
            }
            OptionValueKind::EnumsNullable => {
                let keys = enum_keys(definition, metadata);
                ValueParser::new(move |operand: &str| parse_enum_nullable_operand(operand, keys))
            }
            OptionValueKind::Enums => {
                let keys = enum_keys(definition, metadata);
                ValueParser::new(move |operand: &str| parse_enum_operand(operand, keys))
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
    command.args_override_self(true)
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
        && ((args.selection.is_some_and(|plate| plate >= 0) && args.outputdir.is_some())
            || (args.selection.is_some_and(|plate| plate > 0)
                && !args.uptodate
                && !args.arrange.requested()
                && !args.convert_unit
                && args.mtcpp.is_none())
            || args.export_3mf.is_some()
            || args.export_settings.is_some())
}

/// `OrcaSlicer.cpp:1355,4246-4262`: with STL input `--printer-technology` only seeds the
/// technology state. `FFF` changes nothing; `SLA` exits at the late check, which loaded-preset
/// routes run after the filament, compatibility and palette stages, and which the no-preset
/// routes below run once their models load.
fn stl_technology_route(args: &super::DirectSliceArgs, technology: &[String]) -> bool {
    let stl = !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"));
    let presets = args.load_settings.is_some() || args.load_filaments.is_some();
    let loaded = presets
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && (args.selection.is_some()
            || args.info
            || args.export_3mf.is_some()
            || args.export_settings.is_some()
            || args.export_stl
            || args.export_stls.is_some());
    let bare_action = !presets
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_settings.is_none()
        && (args.selection.is_some() || args.info || args.export_3mf.is_some() || args.export_stl);
    stl && match technology.last().map(String::as_str) {
        Some("FFF") => true,
        Some("SLA") => loaded || bare_action,
        _ => false,
    }
}

fn all_stl_inputs(args: &super::DirectSliceArgs) -> bool {
    !args.inputs.is_empty()
        && args
            .inputs
            .iter()
            .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}

fn stl_slice_route(args: &super::DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.selection.is_some()
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
}

fn stl_metadata_route(args: &super::DirectSliceArgs) -> bool {
    let actions = usize::from(args.info)
        + usize::from(args.inspect_mesh.is_some())
        + usize::from(args.inspect_paint.is_some());
    all_stl_inputs(args)
        && args.selection.is_none()
        && args.export_3mf.is_none()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
        && actions == 1
}

fn stl_model_export_route(args: &super::DirectSliceArgs) -> bool {
    let actions = usize::from(args.export_stl)
        + usize::from(args.export_stls.is_some())
        + usize::from(args.export_3mf.is_some());
    all_stl_inputs(args)
        && args.selection.is_none()
        && args.export_settings.is_none()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && actions == 1
}

fn stl_export_settings_route(args: &super::DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.export_settings.is_some()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && args.export_3mf.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
}

fn stl_sliced_export_3mf_route(args: &super::DirectSliceArgs) -> bool {
    all_stl_inputs(args)
        && args.export_3mf.is_some()
        && args.export_settings.is_none()
        && !args.export_stl
        && args.export_stls.is_none()
        && !args.info
        && args.inspect_mesh.is_none()
        && args.inspect_paint.is_none()
        && match args.inputs.len() {
            1 => matches!(args.selection, Some(0 | 1)),
            _ => args.selection == Some(0) && args.arrange.forced(),
        }
}

fn export_stl_or_inspect_route(args: &super::DirectSliceArgs) -> bool {
    args.export_stl || args.export_stls.is_some() || args.info || args.inspect_mesh.is_some()
}

pub(super) fn resolve(cli: &Cli, matches: &ArgMatches) -> ConfigOverrides {
    let args = &cli.direct;
    let direct_print = cli.command.is_none()
        && (args.assemble
            || args.load_assemble_list.is_some()
            || stl_slice_route(args)
            || stl_metadata_route(args)
            || stl_model_export_route(args)
            || stl_export_settings_route(args)
            || stl_sliced_export_3mf_route(args));
    let admitted = direct_print
        || (cli.command.is_none()
            && (saved_project_route(args) || export_stl_or_inspect_route(args)));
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
        // Clap has already appended the comma-delimited elements of owned vectors.
        entries.extend(
            matches
                .ids()
                .map(clap::Id::as_str)
                .filter(|key| is_int_vector(key))
                .filter_map(|key| {
                    let values = matches.get_many::<i32>(key)?;
                    Some((key.to_owned(), values.map(i32::to_string).collect()))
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

    let technology_only = cli.command.is_none()
        && entries.len() == 1
        && entries
            .get("printer_technology")
            .is_some_and(|values| stl_technology_route(args, values));
    if !admitted && !technology_only {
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
