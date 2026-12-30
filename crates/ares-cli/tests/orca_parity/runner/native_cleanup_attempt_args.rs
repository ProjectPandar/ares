use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use ares_core::{OptionValueKind, option_cli_spellings, option_definition, option_metadata_table};

use super::fs_helpers::normalize_lexical;

// Complete live coBool flags from PrintConfig.cpp:
// CLIActionsConfigDef (12757-12873), CLITransformConfigDef (12946-13004),
// CLIMiscConfigDef (13108-13252), including help|h at 12787-12790.
// Block-commented definitions (export_svg, help_sla, single_instance) are not
// live and stay out of this set.
const CLI_CONFIG_BOOL_FLAGS: &[&str] = &[
    // CLIActionsConfigDef
    "export-stl",
    "help",
    "h",
    "uptodate",
    "load-defaultfila",
    "min-save",
    "no-check",
    "strict",
    "normative-check",
    "info",
    "inspect-mesh",
    "inspect-paint",
    // CLITransformConfigDef
    "ensure-on-bed",
    "assemble",
    "convert-unit",
    "repair",
    "ground-largest-face",
    // CLIMiscConfigDef
    "downward-check",
    "export-statistics",
    "enable-timelapse",
    "allow-multicolor-oneplate",
    "allow-rotations",
    "align-to-y-axis",
    "avoid-extrusion-cali-region",
    "skip-modified-gcodes",
    "allow-newer-file",
    "allow-mix-temp",
];

fn is_supported_open_protocol(value: &str) -> bool {
    [
        "orcaslicer://open",
        "prusaslicer://open",
        "bambustudio://open",
        "bambustudioopen://",
        "cura://open",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix))
}

fn collect_print_bare_bool_flags() -> HashSet<String> {
    option_metadata_table()
        .iter()
        .filter_map(|metadata| {
            let definition = option_definition(metadata.key)?;
            Some((metadata.key, definition.kind))
        })
        .filter(|(_, kind)| {
            matches!(
                kind,
                OptionValueKind::Bool | OptionValueKind::Bools | OptionValueKind::BoolsNullable
            )
        })
        .flat_map(|(key, _)| option_cli_spellings(key))
        .map(|name| name.to_string())
        .collect()
}

fn print_bare_bool_flags() -> &'static HashSet<String> {
    static FLAGS: OnceLock<HashSet<String>> = OnceLock::new();
    FLAGS.get_or_init(collect_print_bare_bool_flags)
}

fn is_bare_bool_flag(flag: &str) -> bool {
    CLI_CONFIG_BOOL_FLAGS.contains(&flag) || print_bare_bool_flags().contains(flag)
}

// ConfigBase::read_cli parses --key=value inline (Config.cpp:1813-1821) and
// only non-boolean options take the next token (Config.cpp:1849-1855).
fn option_takes_separate_value(token: &str) -> bool {
    if let Some(rest) = token.strip_prefix("--") {
        if rest.contains('=') {
            return false;
        }
        return !is_bare_bool_flag(rest);
    }
    token.strip_prefix('-') == Some("o")
}

fn is_mode_token(raw: &str) -> bool {
    matches!(raw, "slice" | "process" | "project" | "geometry")
        || raw
            .strip_prefix("mask:")
            .is_some_and(|mask| !mask.is_empty() && mask.bytes().all(|byte| byte.is_ascii_digit()))
}

fn is_input_token(raw: &str, input: &Path, source_cwd: &Path) -> bool {
    if is_supported_open_protocol(raw) || is_mode_token(raw) {
        return false;
    }
    if input.is_absolute() {
        return true;
    }
    input.exists() || source_cwd.join(input).exists() || input.extension().is_some()
}

pub(super) fn rewrite_input_paths(
    args: &[OsString],
    source_cwd: &Path,
    output_value_indices: &HashSet<usize>,
    rewritten: &mut [OsString],
) -> HashSet<PathBuf> {
    let mut read_only_inputs = HashSet::new();
    let mut options_active = true;
    let mut index = 0;
    while index < args.len() {
        if output_value_indices.contains(&index) {
            index += 1;
            continue;
        }
        let text = args[index].to_string_lossy();
        if options_active && text == "--" {
            options_active = false;
            index += 1;
            continue;
        }
        if options_active && text.starts_with('-') {
            if option_takes_separate_value(&text) {
                index += 2;
            } else {
                index += 1;
            }
            continue;
        }
        let raw = text.as_ref();
        if !raw.is_empty() && is_input_token(raw, Path::new(args[index].as_os_str()), source_cwd) {
            let input = Path::new(args[index].as_os_str());
            let canonical = if input.is_absolute() {
                normalize_lexical(input)
            } else {
                let canonical = normalize_lexical(&source_cwd.join(input));
                rewritten[index] = canonical.clone().into_os_string();
                canonical
            };
            if let Ok(relative) = canonical.strip_prefix(source_cwd)
                && !relative.as_os_str().is_empty()
            {
                read_only_inputs.insert(relative.to_path_buf());
            }
        }
        index += 1;
    }
    read_only_inputs
}

pub(super) fn option_value_path_pieces(
    args: &[OsString],
    output_flags: &HashSet<&str>,
    output_value_indices: &HashSet<usize>,
) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut options_active = true;
    let mut index = 0;
    while index < args.len() {
        if output_value_indices.contains(&index) {
            index += 1;
            continue;
        }
        let text = args[index].to_string_lossy();
        if options_active && text == "--" {
            options_active = false;
            index += 1;
            continue;
        }
        if !options_active || !text.starts_with('-') {
            index += 1;
            continue;
        }
        let (flag, inline) = match text.split_once('=') {
            Some((flag, value)) if flag.starts_with('-') => (flag, Some(value)),
            _ => (text.as_ref(), None),
        };
        if output_flags.contains(flag) {
            index += 1;
            continue;
        }
        let value = if let Some(value) = inline {
            Some(value.to_owned())
        } else if option_takes_separate_value(&text) {
            index += 1;
            args.get(index)
                .map(|arg| arg.to_string_lossy().into_owned())
        } else {
            None
        };
        if let Some(value) = value {
            pieces.extend(
                value
                    .split(';')
                    .filter(|piece| !piece.is_empty() && !Path::new(piece).is_absolute())
                    .map(str::to_owned),
            );
        }
        index += 1;
    }
    pieces
}
