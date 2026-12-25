use std::{collections::BTreeMap, fs, path::Path};

use ares_core::{Assembly, AssemblyError, AssemblyFile, AssemblyList, Placement};

use crate::{
    CliFailure, SliceArgs,
    preset_sources::sources_for_slice,
    preset_sources::{as_load_settings_files, read_preset_list, resolve_obj_mtl},
    report_success, slice_error_to_failure,
    slice_plates::output_directory,
    split_native_list,
};

const LOAD_ASSEMBLE_LIST_CONFLICT: &str = "load_assemble_list should not be used with input model files to load and should not be sued with transforms";

pub(super) fn requested(args: &SliceArgs) -> bool {
    args.assemble
        || args.load_assemble_list.is_some()
        || args.assemble_list.is_some()
        || args.arrange.is_some()
        || !args.clone_objects.is_empty()
        || !args.load_filament_ids.is_empty()
}

fn validate(args: &SliceArgs) -> Result<(), AssemblyError> {
    let invalid = |message: &str| AssemblyError::Invalid(message.into());
    let count = args.inputs.len();
    for (label, values) in [
        ("clone_objects", &args.clone_objects),
        ("loaded_filament_ids", &args.load_filament_ids),
    ] {
        if !values.is_empty() {
            if values.len() != count {
                return Err(AssemblyError::Invalid(format!(
                    "{label} size {} should be the same with input files size {count}",
                    values.len()
                )));
            }
            if args.load_filaments.is_none() {
                return Err(AssemblyError::Invalid(format!(
                    "{label} should be used with load_filaments together"
                )));
            }
        }
    }
    if args.load_assemble_list.is_some() {
        if args.assemble || count != 0 || args.arrange.is_some() || args.orient.is_some() {
            return Err(invalid(LOAD_ASSEMBLE_LIST_CONFLICT));
        }
    } else if args.assemble {
        let first_is_3mf = args
            .inputs
            .first()
            .and_then(|path| path.extension())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"));
        if !args.clone_objects.is_empty() {
            if first_is_3mf {
                return Err(invalid(
                    "can not load 3mf when set loaded_filament_ids or clone_objects",
                ));
            }
            if let Some((index, value)) = args
                .clone_objects
                .iter()
                .copied()
                .enumerate()
                .find(|&(_, value)| value > 512)
            {
                return Err(AssemblyError::Invalid(format!(
                    "invalid clone count {value} at index {}, max 512",
                    index + 1
                )));
            }
            return Err(invalid(
                "Invalid params: can not set assemble and clone_objects together.",
            ));
        }
        if first_is_3mf && !args.load_filament_ids.is_empty() {
            return Err(invalid(
                "can not load 3mf when set loaded_filament_ids or clone_objects",
            ));
        }
        if let Some(filaments) = &args.load_filaments {
            let max = split_native_list(filaments).len() as i32;
            if let Some((index, id)) = args
                .load_filament_ids
                .iter()
                .copied()
                .enumerate()
                .find(|&(_, id)| id > max)
            {
                return Err(AssemblyError::Invalid(format!(
                    "invalid filament_id {id} at index {}, max {max}",
                    index + 1
                )));
            }
        }
        if count == 0 {
            return Err(invalid(
                "Invalid params: --assemble needs at least one input model.",
            ));
        }
    } else {
        return Err(invalid(
            "assembly parameters require --assemble or --load-assemble-list",
        ));
    }
    if args.options.is_some()
        || args.dump_moves.is_some()
        || args.overrides.is_some()
        || args.project_preset_catalog.is_some()
    {
        return Err(invalid(
            "assembly does not support adapter options, move export, overrides or preset catalog refresh",
        ));
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, AssemblyError> {
    fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            AssemblyError::Missing(format!("No such file: {}", path.display()))
        }
        _ => AssemblyError::Data(format!("{}: {error}", path.display())),
    })
}

fn read_list(path: &Path) -> Result<AssemblyList, AssemblyError> {
    let bytes = read(path).map_err(|error| match error {
        AssemblyError::Data(detail) => AssemblyError::Config(detail),
        error => error,
    })?;
    AssemblyList::from_json(&bytes)
}

pub(super) async fn slice(
    args: &SliceArgs,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), CliFailure> {
    if args.assemble_list.is_some() {
        eprintln!("Invalid option --assemble-list");
        std::process::exit(-2);
    }
    // OrcaSlicer.cpp:5051–5066 forces arrangement after volumes are assembled.
    let outputdir = output_directory(args);
    let directory = outputdir.filter(|_| {
        args.assemble
            && args.arrange == Some(1)
            && args.selection == Some(0)
            && args.inputs.iter().all(|path| {
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
            })
    });
    let destination_path = outputdir.map(|directory| directory.join("plate_1.gcode"));
    let destination = destination_path.as_deref().unwrap_or_else(|| args.output());
    let failure = |error| {
        CliFailure::assembly(
            error,
            #[cfg(target_os = "linux")]
            destination,
        )
    };
    validate(args).map_err(|error| {
        if matches!(
            &error,
            AssemblyError::Invalid(message) if message == LOAD_ASSEMBLE_LIST_CONFLICT
        ) {
            diagnostics.error(format_args!("{LOAD_ASSEMBLE_LIST_CONFLICT}"));
            return failure(error).with_stderr(String::new());
        }
        failure(error)
    })?;
    if let Some(directory) = directory.filter(|directory| !directory.exists()) {
        fs::create_dir(directory)?;
    }
    let list = args
        .load_assemble_list
        .as_deref()
        .map(read_list)
        .transpose()
        .map_err(failure)?;
    let mut files = BTreeMap::new();
    let paths = list.as_ref().map_or_else(
        || {
            args.inputs
                .iter()
                .map(|path| path.to_string_lossy())
                .collect::<Vec<_>>()
        },
        |list| list.paths().map(std::borrow::Cow::Borrowed).collect(),
    );
    // Read once per name but preserve order and duplicates in the positional model stream.
    for path in &paths {
        if !files.contains_key(path) {
            files.insert(path, read(Path::new(path.as_ref())).map_err(failure)?);
        }
    }
    let inputs = paths
        .iter()
        .map(|path| AssemblyFile {
            path,
            bytes: &files[path],
        })
        .collect::<Vec<_>>();
    let assembly = match &list {
        Some(list) => Assembly::from_list_with_mtl(list, &inputs, |path, mtl| {
            resolve_obj_mtl(Path::new(path), mtl)
        }),
        None => Assembly::from_models_with_mtl(&inputs, &args.load_filament_ids, |path, mtl| {
            resolve_obj_mtl(Path::new(path), mtl)
        }),
    }
    .map_err(|error| {
        if let AssemblyError::Invalid(message) | AssemblyError::Data(message) = &error
            && message.starts_with("construct_assemble_list: ")
        {
            // OrcaSlicer.cpp:823-1094 logs errors and returns a failure code without stderr.
            diagnostics.error(format_args!("{message}"));
            return failure(error).with_stderr(String::new());
        }
        failure(error)
    })?
    .with_arrange_options(
        args.allow_rotations,
        args.align_to_y_axis,
        args.allow_multicolor_oneplate,
        args.avoid_extrusion_cali_region,
    );
    let saved = assembly
        .archive()
        .is_some_and(|archive| ares_core::is_bbl_family_3mf_input(archive.bytes));
    // OrcaSlicer.cpp:2042-2046 slices every plate of the other inputs.
    let selected = args.plate.or_else(|| {
        let selection = args.selection.filter(|&selection| saved && selection > 0);
        selection.map(|selection| selection as u32)
    });
    let destination_path =
        outputdir.map(|directory| directory.join(format!("plate_{}.gcode", selected.unwrap_or(1))));
    let destination = destination_path.as_deref().unwrap_or(destination);
    let repetitions = args.repetitions.unwrap_or(1);
    // A Bambu or Orca 3MF keeps its placement by default (`OrcaSlicer.cpp:1768,5051-5066,5325`).
    let arrange = match args.arrange {
        Some(0) => false,
        Some(1) => true,
        _ => !saved,
    };
    let arrange = args.assemble && (arrange || repetitions > 1);
    let assembly = assembly.with_selected_plate(selected, repetitions, arrange);
    let placement = if arrange {
        Placement::Arrange
    } else {
        Placement::None
    };
    if let Some(archive) = assembly.archive() {
        crate::check_positional_project_version(
            archive.bytes,
            args.allow_newer_file,
            args.output(),
        )?;
    }
    let plate = selected.unwrap_or(1);
    let source = match assembly.archive() {
        Some(archive) => {
            ares_core::UpwardMachineSource::from_project(archive.bytes).map_err(|error| {
                slice_error_to_failure(
                    error,
                    destination,
                    #[cfg(target_os = "linux")]
                    plate,
                )
            })?
        }
        None => None,
    };
    let upward_report = match source.as_ref() {
        Some(source) => source
            .select(ares_core::UpwardMachineInput::Embedded)
            .map_err(|error| {
                slice_error_to_failure(
                    error,
                    destination,
                    #[cfg(target_os = "linux")]
                    plate,
                )
            })?,
        None => Vec::new(),
    };
    if repetitions > 1 && selected.is_none() {
        diagnostics.error(format_args!(
            "Invalid params: can not set repetitions when slice all."
        ));
        return Err(CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            destination,
            String::new(),
        )
        .with_upward_report(upward_report));
    }
    let settings_files = read_preset_list(args.load_settings.as_deref())?;
    let filament_files = read_preset_list(args.load_filaments.as_deref())?;
    let settings = as_load_settings_files(&settings_files);
    let filaments = as_load_settings_files(&filament_files);
    let loaded_sources = if placement == Placement::Arrange {
        Some(sources_for_slice(
            args.datadir.as_deref(),
            (&settings, &filaments),
            None,
            destination,
            #[cfg(target_os = "linux")]
            0,
        )?)
    } else {
        None
    };
    let mut sliced_plate = ares_core::SlicedPlate::default();
    let mut progress = |status: &ares_core::SlicingStatus<'_>| {
        eprintln!("Percent {}: {}", status.percent, status.text)
    };
    let mut context = ares_core::SlicerContext::new(0)
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    if args.progress {
        context.set_status_callback(&mut progress);
    }
    let retained_catalog = if saved && settings.is_empty() && filaments.is_empty() {
        let resources = crate::installed_resources::resolve(None)?;
        crate::project_presets::retained_printer_catalog(
            &resources,
            args.datadir.as_deref(),
            source.as_ref(),
            false,
        )?
    } else {
        None
    };
    let output = ares_core::slice_assembly(
        &assembly,
        ares_core::LoadSettingsSliceRequest {
            filename: assembly
                .archive()
                .map_or("Assembly", |archive| archive.path),
            settings: &settings,
            filaments: &filaments,
            catalog_json: None,
            loaded_sources: loaded_sources.as_ref(),
            uptodate: false,
            plate: selected,
            overrides: &args.print_overrides,
            placement,
            orient: args.orient == Some(1) && args.orient_after_assemble,
            sliced_plate: &mut sliced_plate,
        },
        retained_catalog.as_ref(),
        ares_core::GenerationMetadata::default(),
        context,
    )
    .await
    .map_err(|error| {
        diagnostics.volume_error(plate, &error);
        slice_error_to_failure(
            error,
            destination,
            #[cfg(target_os = "linux")]
            plate,
        )
        .with_upward_report(upward_report.clone())
    })?;
    fs::write(destination, output)?;
    let input = assembly.archive();
    report_success(
        input.map_or("Assembly", |file| file.path),
        input.map_or_else(Vec::new, |file| crate::substitutions(file.bytes)),
        #[cfg(target_os = "linux")]
        crate::result_json::Success {
            strict_mode: false,
            output: destination,
            plate,
            plate_index: selected.unwrap_or(args.selection.unwrap_or(0) as u32),
            sliced_plate,
            upward_machines: &upward_report,
            downward_machines: &[],
        },
    );
    Ok(())
}
