use std::{collections::BTreeMap, fs, io::Write, path::Path};

use ares_core::{Assembly, AssemblyError, AssemblyFile, Placement};

use crate::{
    CliFailure,
    args::{Action, DirectSliceArgs},
    diagnostics::DiagnosticLog,
    failure::slice_error_to_failure,
    preset_sources::{
        as_load_settings_files, read_preset_list, resolve_obj_mtl, sources_for_slice,
    },
};

use super::{
    LOAD_ASSEMBLE_LIST_CONFLICT, log_and_silence, read_list, read_list_files, slice_loaded_assembly,
};

pub(crate) fn check_direct_list_conflict(
    direct: &mut DirectSliceArgs,
    report: &Path,
) -> Result<(), CliFailure> {
    if direct.load_assemble_list.is_some()
        && (!direct.inputs.is_empty() || direct.has_cli_transform())
    {
        direct
            .diagnostics
            .error(format_args!("{LOAD_ASSEMBLE_LIST_CONFLICT}"));
        #[cfg(not(target_os = "linux"))]
        let _ = report;
        return Err(CliFailure::assembly(
            AssemblyError::Invalid(LOAD_ASSEMBLE_LIST_CONFLICT.into()),
            #[cfg(target_os = "linux")]
            report,
        )
        .with_stderr(String::new()));
    }
    Ok(())
}

pub(crate) async fn run_direct_list(mut direct: DirectSliceArgs) -> Result<(), CliFailure> {
    let report = direct
        .outputdir
        .as_deref()
        .unwrap_or(Path::new("."))
        .join("result.json");
    let mut diagnostics = std::mem::replace(&mut direct.diagnostics, DiagnosticLog::silent());
    let failure = |error| {
        #[cfg(not(target_os = "linux"))]
        let _ = &report;
        CliFailure::assembly(
            error,
            #[cfg(target_os = "linux")]
            &report,
        )
    };
    let list_path = direct
        .load_assemble_list
        .as_deref()
        .expect("load_assemble_list checked by caller");
    let list =
        read_list(list_path).map_err(|error| log_and_silence(error, &mut diagnostics, failure))?;
    let mut files = BTreeMap::new();
    let paths: Vec<_> = list.paths().map(std::borrow::Cow::Borrowed).collect();
    read_list_files(&paths, &mut files).map_err(failure)?;
    let inputs = paths
        .iter()
        .filter_map(|path| {
            files.get(path).map(|bytes| AssemblyFile {
                path,
                bytes: bytes.as_slice(),
            })
        })
        .collect::<Vec<_>>();
    let assembly = Assembly::from_list_with_mtl(&list, &inputs, |path, mtl| {
        resolve_obj_mtl(Path::new(path), mtl)
    })
    .map_err(|error| {
        if matches!(
            &error,
            AssemblyError::Missing(message)
                | AssemblyError::Invalid(message)
                | AssemblyError::Data(message)
                | AssemblyError::Config(message)
                if message.starts_with("construct_assemble_list: ")
        ) {
            return log_and_silence(error, &mut diagnostics, failure);
        }
        failure(error)
    })?
    .with_arrange_options(
        direct.arrange.allow_rotations,
        direct.arrange.align_to_y_axis,
        direct.arrange.allow_multicolor_oneplate,
        direct.arrange.avoid_extrusion_cali_region,
    );

    let actions: Vec<Action> = direct.actions.ordered().collect();
    let mut slice_ran = false;
    let mut report_written = false;
    let mut export_3mf = false;
    let outputdir = direct
        .outputdir
        .clone()
        .filter(|path| !path.as_os_str().is_empty());
    let export_3mf_output = direct.export_3mf.clone();
    let selection = direct.selection;
    let min_save = direct.min_save;
    let no_check = direct.slice_no_check();
    let allow_mix_temp = direct.allow_mix_temp;
    let mtcpp = direct.mtcpp.unwrap_or_default();
    let model_metadata = direct.model_metadata();
    #[cfg(target_os = "linux")]
    let strict_mode = direct.strict_enabled();

    let slice_args = direct.into_slice_args();
    for action in actions {
        match action {
            Action::Help => crate::args::print_help(),
            Action::Info => {
                let text = assembly.print_info().map_err(|error| {
                    slice_error_to_failure(
                        error,
                        &report,
                        #[cfg(target_os = "linux")]
                        0,
                    )
                })?;
                crate::cli_info::print_text(&text)?;
            }
            Action::ExportStl | Action::ExportStls => {
                let target_dir = if action == Action::ExportStls {
                    slice_args
                        .export_stls
                        .as_deref()
                        .filter(|path| !path.as_os_str().is_empty())
                        .map(Path::to_path_buf)
                } else {
                    None
                }
                .unwrap_or_else(|| outputdir.as_deref().unwrap_or(Path::new(".")).join("stl"));
                export_list_stls(
                    &assembly,
                    &slice_args,
                    &target_dir,
                    &report,
                    &mut diagnostics,
                )?;
                if !slice_ran {
                    write_action_success(
                        &report,
                        #[cfg(target_os = "linux")]
                        strict_mode,
                    );
                    report_written = true;
                }
            }
            Action::Slice => {
                slice_loaded_assembly(
                    &assembly,
                    &slice_args,
                    super::slice::SliceExecution {
                        placement: Placement::None,
                        no_check,
                        #[cfg(target_os = "linux")]
                        strict_mode,
                    },
                    &mut diagnostics,
                )
                .await?;
                slice_ran = true;
                report_written = true;
            }
            Action::Export3mf => export_3mf = true,
            Action::Uptodate
            | Action::LoadDefaultFila
            | Action::MinSave
            | Action::Mtcpp
            | Action::Mstpp
            | Action::NoCheck
            | Action::Strict
            | Action::NormativeCheck
            | Action::Pipe
            | Action::ExportSlicedata
            | Action::LoadSlicedata
            | Action::ExportSettings => {}
            Action::InspectMesh | Action::InspectPaint => unreachable!(),
        }
    }
    if export_3mf && let Some(output) = export_3mf_output.as_deref() {
        super::export_3mf::run(
            &assembly,
            &slice_args,
            super::export_3mf::ListExportOptions {
                output,
                outputdir: outputdir.as_deref(),
                report: &report,
                selection: slice_ran.then_some(selection).flatten(),
                min_save,
                no_check,
                allow_mix_temp,
                mtcpp,
                model_metadata: &model_metadata,
                #[cfg(target_os = "linux")]
                strict_mode,
            },
            &mut diagnostics,
        )?;
        report_written = true;
    }
    if !report_written {
        write_action_success(
            &report,
            #[cfg(target_os = "linux")]
            strict_mode,
        );
    }
    Ok(())
}

fn export_list_stls(
    assembly: &Assembly<'_>,
    args: &crate::SliceArgs,
    target_dir: &Path,
    report: &Path,
    diagnostics: &mut DiagnosticLog,
) -> Result<(), CliFailure> {
    let settings_files = read_preset_list(args.load_settings.as_deref())?;
    let filament_files = read_preset_list(args.load_filaments.as_deref())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = if !settings.is_empty() || !filaments.is_empty() {
        Some(sources_for_slice(
            args.datadir.as_deref(),
            (&settings, &filaments),
            Some(diagnostics),
            report,
            #[cfg(target_os = "linux")]
            0,
        )?)
    } else {
        None
    };
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let artifacts = ares_core::export_assembly_stls(
        assembly,
        ares_core::LoadSettingsSliceRequest {
            filename: "Assembly",
            settings: &settings,
            filaments: &filaments,
            catalog_json: None,
            loaded_sources: loaded_sources.as_ref(),
            uptodate: false,
            plate: None,
            overrides: &args.print_overrides,
            placement: Placement::None,
            orient: false,
            sliced_plate: &mut sliced_plate,
        },
    )
    .map_err(|error| {
        slice_error_to_failure(
            error,
            report,
            #[cfg(target_os = "linux")]
            0,
        )
    })?;
    if !artifacts.is_empty() {
        fs::create_dir_all(target_dir)?;
    }
    for artifact in artifacts {
        let path = target_dir.join(artifact.filename);
        let Ok(mut file) = fs::File::create(&path) else {
            let filename = path.strip_prefix(".").unwrap_or(&path);
            diagnostics.error(format_args!(
                "its_write_stl_binary: Couldn't open {} for writing",
                filename.display()
            ));
            continue;
        };
        file.write_all(&artifact.bytes)?;
    }
    Ok(())
}

fn write_action_success(report: &Path, #[cfg(target_os = "linux")] strict_mode: bool) {
    #[cfg(not(target_os = "linux"))]
    let _ = report;
    #[cfg(target_os = "linux")]
    crate::result_json::write_action_result(report, (0, "Success."), (0, strict_mode), &[], &[]);
}
