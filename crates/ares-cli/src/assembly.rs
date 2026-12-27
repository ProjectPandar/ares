mod actions;
mod export_3mf;
mod slice;
pub(crate) use actions::{check_direct_list_conflict, run_direct_list};
use slice::slice_loaded_assembly;

use std::{collections::BTreeMap, fs, path::Path};

use ares_core::{Assembly, AssemblyError, AssemblyFile, AssemblyList, Placement};

use crate::{
    CliFailure, SliceArgs, preset_sources::resolve_obj_mtl, slice_plates::output_directory,
    split_native_list,
};

pub(super) const LOAD_ASSEMBLE_LIST_CONFLICT: &str = "load_assemble_list should not be used with input model files to load and should not be sued with transforms";

pub(super) fn requested(args: &SliceArgs) -> bool {
    let single_3mf =
        args.inputs.len() == 1 && crate::input_extension(&args.inputs[0]).as_deref() == Some("3mf");
    args.assemble
        || args.load_assemble_list.is_some()
        || args.assemble_list.is_some()
        || (args.arrange.is_some() && !single_3mf)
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
        if args.assemble
            || count != 0
            || args.arrange.is_some()
            || args.orient.is_some()
            || args.convert_unit
            || args.repair.is_some()
        {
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
        if args.orient.is_some() {
            return Err(invalid(
                "positional assembly requires --arrange 0 and no other transforms",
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

pub(super) fn read(path: &Path) -> Result<Vec<u8>, AssemblyError> {
    fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            AssemblyError::Missing(format!("No such file: {}", path.display()))
        }
        _ => AssemblyError::Data(format!("{}: {error}", path.display())),
    })
}

pub(super) fn read_list(path: &Path) -> Result<AssemblyList, AssemblyError> {
    let display = path.to_string_lossy();
    let bytes = fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => {
            AssemblyError::Missing(format!("directory {display} not exist."))
        }
        _ => AssemblyError::Config(format!("{display}: {error}")),
    })?;
    AssemblyList::from_json_named(&bytes, &display)
}

pub(super) fn log_and_silence(
    error: AssemblyError,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
    failure: impl FnOnce(AssemblyError) -> CliFailure,
) -> CliFailure {
    diagnostics.error(format_args!("{error}"));
    failure(error).with_stderr(String::new())
}

pub(super) fn read_list_files<'a>(
    paths: &[std::borrow::Cow<'a, str>],
    files: &mut BTreeMap<std::borrow::Cow<'a, str>, Vec<u8>>,
) -> Result<(), AssemblyError> {
    for path in paths {
        if files.contains_key(path) {
            continue;
        }
        match fs::read(Path::new(path.as_ref())) {
            Ok(bytes) => {
                files.insert(path.clone(), bytes);
            }
            // OrcaSlicer.cpp:866 checks each object file inside construct_assemble_list.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(AssemblyError::Data(format!("{path}: {error}"))),
        }
    }
    Ok(())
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
    #[cfg(target_os = "linux")]
    let destination_path = outputdir.map(|directory| directory.join("plate_1.gcode"));
    #[cfg(target_os = "linux")]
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
    let list = args
        .load_assemble_list
        .as_deref()
        .map(read_list)
        .transpose()
        .map_err(|error| log_and_silence(error, diagnostics, failure))?;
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
    if list.is_some() {
        read_list_files(&paths, &mut files).map_err(failure)?;
    } else {
        // Read once per name but preserve order and duplicates in the positional model stream.
        for path in &paths {
            if !files.contains_key(path) {
                files.insert(
                    path.clone(),
                    read(Path::new(path.as_ref())).map_err(failure)?,
                );
            }
        }
    }
    // OrcaSlicer.cpp:1744,1767,1919: only Bambu/Orca 3MFs disable default arrange.
    let first_saved_3mf = paths.first().is_some_and(|path| {
        files
            .get(path)
            .is_some_and(|bytes| ares_core::is_bbl_family_3mf_input(bytes))
    });
    let placement = if directory.is_some()
        || (args.assemble
            && (args.arrange == Some(1) || (args.arrange != Some(0) && !first_saved_3mf)))
    {
        Placement::Arrange
    } else {
        Placement::None
    };
    let inputs = paths
        .iter()
        .filter_map(|path| {
            files.get(path).map(|bytes| AssemblyFile {
                path,
                bytes: bytes.as_slice(),
            })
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
        if matches!(
            &error,
            AssemblyError::Missing(message)
                | AssemblyError::Invalid(message)
                | AssemblyError::Data(message)
                | AssemblyError::Config(message)
                if message.starts_with("construct_assemble_list: ")
        ) {
            // OrcaSlicer.cpp:823-1094 logs errors and returns a failure code without stderr.
            return log_and_silence(error, diagnostics, failure);
        }
        failure(error)
    })?
    .with_arrange_options(
        args.allow_rotations,
        args.align_to_y_axis,
        args.allow_multicolor_oneplate,
        args.avoid_extrusion_cali_region,
    );
    slice_loaded_assembly(
        &assembly,
        args,
        slice::SliceExecution {
            placement,
            no_check: false,
            #[cfg(target_os = "linux")]
            strict_mode: false,
        },
        diagnostics,
    )
    .await
}
