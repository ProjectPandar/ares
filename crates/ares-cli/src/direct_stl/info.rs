use std::path::Path;

use crate::failure::{CliFailure, slice_error_to_failure};

pub(super) fn info_text(
    output: &Path,
    models: &[ares_core::CliModel],
    imported: &Option<ares_core::ImportedStl>,
    single_input: &[u8],
    filename: &str,
) -> Result<String, CliFailure> {
    if !models.is_empty() {
        return models
            .iter()
            .rev()
            .map(|model| match model {
                ares_core::CliModel::Stl(stl) => stl.print_info_text(),
                ares_core::CliModel::Obj(..)
                | ares_core::CliModel::Amf(..)
                | ares_core::CliModel::Drc(..)
                | ares_core::CliModel::Plain(..)
                | ares_core::CliModel::Saved(_) => {
                    unreachable!("positional OBJ, AMF, DRC and 3MF slicing excludes --info")
                }
            })
            .collect::<Result<String, _>>()
            .map_err(|error| {
                crate::cli_info::info_failure(
                    error,
                    #[cfg(target_os = "linux")]
                    output,
                )
            });
    }
    if let Some(imported) = imported {
        return imported.print_info_text().map_err(|error| {
            crate::cli_info::info_failure(
                error,
                #[cfg(target_os = "linux")]
                output,
            )
        });
    }
    if single_input.is_empty() {
        return Ok(String::new());
    }
    let mut project =
        ares_core::load_cli_inspect_project(&[(single_input, filename)], None, &[], &[]).map_err(
            |error| {
                slice_error_to_failure(
                    error,
                    output,
                    #[cfg(target_os = "linux")]
                    0,
                )
            },
        )?;
    project.add_default_instances();
    project.print_info_text().map_err(|error| {
        crate::cli_info::info_failure(
            error,
            #[cfg(target_os = "linux")]
            output,
        )
    })
}
