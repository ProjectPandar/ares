use std::path::{Component, Path, PathBuf};

use ares_core::ConfigSubstitution;

#[derive(Default)]
pub(super) struct PositionalWarnings {
    sealed: bool,
    #[cfg(target_os = "linux")]
    report: Option<(PathBuf, Vec<crate::result_json::CliWarning>)>,
}

impl PositionalWarnings {
    /// Prevent duplicate stderr and `result.json` emission when a multi-action
    /// command (`--info` + export) re-opens inputs or presets after reporting once
    /// (`OrcaSlicer.cpp:1992,2263,6330-6340`).
    pub(super) fn seal(&mut self) {
        self.sealed = true;
    }

    /// OrcaSlicer.cpp:1992: report the admitted positional project's load substitutions
    /// before any action runs. Linux keeps the same ordered records for the exit report.
    pub(super) fn record(
        &mut self,
        input: &Path,
        output: &Path,
        substitutions: &[ConfigSubstitution],
    ) {
        if self.sealed || substitutions.is_empty() {
            return;
        }
        let path = resolve_input(input);
        let file = path.to_string_lossy();
        eprint!(
            "{}",
            crate::failure::substitution_warnings(&file, substitutions)
        );
        self.record_substitutions(&file, output, substitutions);
    }

    /// `OrcaSlicer.cpp:2263`: report one resolved preset file's substitutions once.
    pub(super) fn record_preset(
        &mut self,
        file: &str,
        output: &Path,
        substitutions: &[ConfigSubstitution],
    ) {
        self.record_preset_inner(file, output, substitutions, true);
    }

    /// Action-time preset reads (`--downward-settings`) happen after the
    /// preflight seal but still report each file's substitutions
    /// (`OrcaSlicer.cpp:2263`).
    pub(super) fn record_action_preset(
        &mut self,
        file: &str,
        output: &Path,
        substitutions: &[ConfigSubstitution],
    ) {
        self.record_preset_inner(file, output, substitutions, false);
    }

    fn record_preset_inner(
        &mut self,
        file: &str,
        output: &Path,
        substitutions: &[ConfigSubstitution],
        respect_seal: bool,
    ) {
        if (respect_seal && self.sealed) || substitutions.is_empty() {
            return;
        }
        eprint!(
            "{}",
            crate::failure::substitution_warnings(file, substitutions)
        );
        self.record_substitutions_inner(file, output, substitutions, respect_seal);
    }

    pub(super) fn record_substitutions(
        &mut self,
        file: &str,
        output: &Path,
        substitutions: &[ConfigSubstitution],
    ) {
        self.record_substitutions_inner(file, output, substitutions, true);
    }

    fn record_substitutions_inner(
        &mut self,
        file: &str,
        output: &Path,
        substitutions: &[ConfigSubstitution],
        respect_seal: bool,
    ) {
        if (respect_seal && self.sealed) || substitutions.is_empty() {
            return;
        }
        #[cfg(target_os = "linux")]
        {
            let (_, warnings) = self
                .report
                .get_or_insert_with(|| (output.to_owned(), Vec::new()));
            warnings.extend(crate::result_json::substitution_records(
                file,
                substitutions.iter().cloned(),
            ));
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (file, output);
        }
    }

    /// `sliced_info.warnings` accumulates across actions (`OrcaSlicer.cpp:513-518,573`):
    /// every result write reports the same load records, so copying keeps them
    /// available to a later action's result.
    #[cfg(target_os = "linux")]
    pub(super) fn take(&mut self) -> Vec<crate::result_json::CliWarning> {
        self.report
            .as_ref()
            .map_or_else(Vec::new, |(_, records)| records.clone())
    }

    #[cfg(target_os = "linux")]
    pub(super) fn attach(self, failure: crate::CliFailure, strict_mode: bool) -> crate::CliFailure {
        match self.report {
            Some((output, warnings)) => failure.with_load_warnings(output, warnings, strict_mode),
            None => failure,
        }
    }
}

pub(super) fn report_mixed_load_warning(warning: Option<String>) {
    if let Some(warning) = warning {
        eprint!("{warning}");
    }
}

// resolve_cli_input_path (libslic3r/utils.cpp:1577–1588): preserve empty,
// open-protocol, and absolute arguments; otherwise complete against the
// invocation directory and collapse relative components without filesystem access.
pub(super) fn resolve_input(input: &Path) -> PathBuf {
    if input.as_os_str().is_empty() || is_supported_open_protocol(input) || input.is_absolute() {
        return input.to_owned();
    }
    let Ok(directory) = std::env::current_dir() else {
        return input.to_owned();
    };
    let mut result = PathBuf::new();
    for component in directory.join(input).components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                result.pop();
            }
            _ => result.push(component),
        }
    }
    result
}

fn is_supported_open_protocol(input: &Path) -> bool {
    input.to_str().is_some_and(|url| {
        [
            "orcaslicer://open",
            "prusaslicer://open",
            "bambustudio://open",
            "bambustudioopen://",
            "cura://open",
        ]
        .iter()
        .any(|prefix| url.starts_with(prefix))
    })
}
