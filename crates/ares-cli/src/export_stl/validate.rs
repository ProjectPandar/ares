use std::path::Path;

use ares_core::{UpwardMachineInput, UpwardMachineSource};

use crate::{
    CliFailure,
    diagnostics::DiagnosticLog,
    failure::StlExportFailure,
    preset_sources::{ExportPresets, as_load_settings_files},
};

impl ExportPresets {
    pub(super) fn saved_diagnostics(
        &self,
        input: &[u8],
        diagnostics: &mut DiagnosticLog,
    ) -> Result<Vec<String>, CliFailure> {
        let Some(source) =
            UpwardMachineSource::from_project(input).map_err(std::io::Error::other)?
        else {
            return Ok(Vec::new());
        };
        let resources = crate::installed_resources::resolve(None)?;
        diagnostics.startup_version();
        diagnostics.project_vendors(
            Some(&source),
            (
                &as_load_settings_files(&self.settings),
                // Vendor lookup indexes the original slots, including empty labels.
                &as_load_settings_files(&self.filaments),
            ),
            (None, None),
            Some(&resources),
        );
        let machine = crate::compatible_machine::read_machine_full(Some(&source), &resources)?;
        Ok(source
            .select(UpwardMachineInput::FetchOriginal(machine.as_deref()))
            .map_err(std::io::Error::other)?)
    }
}

pub(super) fn reject_unsupported(
    outputdir: &Path,
    options: &[(bool, &str)],
) -> Result<(), CliFailure> {
    if let Some((_, option)) = options.iter().find(|(present, _)| *present) {
        return Err(stl_failure(
            &outputdir.join("result.stl"),
            StlExportFailure::Unsupported,
            format!("unsupported STL export option {option}"),
        ));
    }
    Ok(())
}

pub(super) fn stl_failure(
    report_path: &Path,
    kind: StlExportFailure,
    detail: String,
) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = report_path;
    CliFailure::stl_export(
        #[cfg(target_os = "linux")]
        report_path,
        kind,
        detail,
    )
}
