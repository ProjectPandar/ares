use std::{
    collections::HashSet,
    ffi::OsString,
    path::{Path, PathBuf},
    sync::OnceLock,
};

use ares_core::{OptionValueKind, option_cli_spellings, option_definition, option_metadata_table};

use super::fs_helpers::normalize_lexical;

const DIRECT_NO_VALUE_FLAGS: &[&str] = &[
    "inspect-mesh",
    "inspect-paint",
    "info",
    "export-stl",
    "allow-newer-file",
    "uptodate",
    "ensure-on-bed",
    "min-save",
    "export-statistics",
    "convert-unit",
    "strict",
    "no-check",
    "enable-timelapse",
    "repair",
    "load-defaultfila",
    "skip-modified-gcodes",
    "normative-check",
    "downward-check",
    "ground-largest-face",
    "allow-rotations",
    "align-to-y-axis",
    "avoid-extrusion-cali-region",
    "allow-multicolor-oneplate",
    "help",
    "version",
];

const DIRECT_VALUE_FLAGS: &[&str] = &[
    "slice",
    "repetitions",
    "skip-objects",
    "clone-objects",
    "datadir",
    "export-settings",
    "export-3mf",
    "export-stls",
    "uptodate-settings",
    "uptodate-filaments",
    "orient",
    "mtcpp",
    "mstpp",
    "outputdir",
    "pipe",
    "load-settings",
    "load-filaments",
    "load-filament-ids",
    "filament-map",
    "filament-nozzle-map",
    "filament-volume-map",
    "nozzle-volume-type",
    "load-custom-gcodes",
    "downward-settings",
    "metadata-name",
    "metadata-value",
    "makerlab-name",
    "makerlab-version",
    "scale",
    "rotate",
    "rotate-x",
    "rotate-y",
    "debug",
    "logfile",
    "ground-face-normal",
    "ground-face-point",
    "arrange",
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

fn option_takes_separate_value(token: &str) -> bool {
    if let Some(rest) = token.strip_prefix("--") {
        if rest.contains('=') {
            return false;
        }
        if DIRECT_NO_VALUE_FLAGS.contains(&rest) {
            return false;
        }
        if DIRECT_VALUE_FLAGS.contains(&rest) {
            return true;
        }
        return !print_bare_bool_flags().contains(rest);
    }
    token.strip_prefix('-') == Some("o")
}

pub(super) fn rewrite_input_paths(
    args: &[OsString],
    source_cwd: &Path,
    rewritten: &mut [OsString],
) -> HashSet<PathBuf> {
    let mut read_only_inputs = HashSet::new();
    let mut options_active = true;
    let mut index = 0;
    while index < args.len() {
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
        if !raw.is_empty() && !is_supported_open_protocol(raw) {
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
