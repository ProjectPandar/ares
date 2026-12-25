use std::path::Path;

use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slice_error_to_failure},
};

pub(crate) fn all_stl(args: &DirectSliceArgs) -> bool {
    args.inputs
        .iter()
        .all(|input| crate::input_extension(input).as_deref() == Some("stl"))
}

/// The info text of the STL inputs after `--orient 1`.
pub(crate) fn oriented_text(
    args: &mut DirectSliceArgs,
    orient: ares_core::OrientationDiagnostic<'_>,
) -> Result<String, CliFailure> {
    #[cfg(target_os = "linux")]
    let output = args.outputdir.clone().unwrap_or_default();
    crate::inspect_load::load_oriented(args, orient)?
        .print_info_text()
        .map_err(|error| {
            crate::cli_info::info_failure(
                error,
                #[cfg(target_os = "linux")]
                &output.join("result.json"),
            )
        })
}

pub(super) fn text(
    args: &mut DirectSliceArgs,
    output: &Path,
    (models, imported, single_input): (
        &[ares_core::CliModel],
        &Option<ares_core::ImportedStl>,
        &[u8],
    ),
    filename: &str,
) -> Result<String, CliFailure> {
    if args.orient == Some(1) {
        return oriented_text(args, &crate::orientation::print);
    }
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
