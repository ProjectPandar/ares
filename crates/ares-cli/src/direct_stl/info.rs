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

pub(super) fn info_text(
    args: &mut DirectSliceArgs,
    output: &Path,
    models: &[ares_core::CliModel],
    imported: &Option<ares_core::ImportedStl>,
    single_input: &[u8],
) -> Result<String, CliFailure> {
    if args.orient == Some(1) {
        return oriented_text(args, &crate::orientation::print);
    }
    let filename = |input: &Path| {
        let name = input.file_name().and_then(|name| name.to_str());
        name.unwrap_or("input.stl").to_owned()
    };
    if !models.is_empty() {
        let mut infos = Vec::new();
        for (model, input) in models.iter().zip(&args.inputs) {
            infos.extend(model.object_infos(&filename(input)).map_err(|error| {
                crate::cli_info::info_failure(
                    error,
                    #[cfg(target_os = "linux")]
                    output,
                )
            })?);
        }
        let dir = args.outputdir.clone().unwrap_or_default();
        return crate::cli_info::arranged_text(args, &dir, None, (models.to_vec(), infos));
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
    let filename = filename(&args.inputs[0]);
    let mut project =
        ares_core::load_cli_inspect_project(&[(single_input, &filename)], None, &[], &[]).map_err(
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
