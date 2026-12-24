use std::{fs, io, path::Path};

use ares_core::{CliSavedProjectTransform, ImportedStl, LoadSettingsFile};

use crate::args::DirectSliceArgs;
use crate::failure::CliFailure;
use crate::preset_sources::{PresetReadContext, ReadPresetFile, read_stl_preset_files};

pub(super) fn selects_single_stl(args: &DirectSliceArgs) -> bool {
    args.selection.is_some()
        && matches!(args.inputs.as_slice(), [input]
            if crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn slice_selection(
    args: &DirectSliceArgs,
    output: &Path,
) -> Result<u32, (CliFailure, Option<i32>)> {
    if args.selection.is_some() && args.datadir.is_some() {
        if args.selection != Some(0) || !selects_single_stl(args) {
            return Err((
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--datadir requires a saved 3MF project or a single STL with --slice 0 and explicit presets",
                )
                .into(),
                None,
            ));
        }
        crate::data_dir::ensure(args.datadir.as_deref());
    }
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let selection = args.selection.unwrap_or_default();
    let all_stl = args
        .inputs
        .iter()
        .all(|path| crate::input_extension(path).as_deref() == Some("stl"));
    match u32::try_from(selection) {
        Ok(selection) => Ok(selection),
        Err(_) => {
            if all_stl {
                Err((
                    CliFailure::invalid_slice_selection(
                        #[cfg(target_os = "linux")]
                        output,
                    ),
                    Some(selection),
                ))
            } else {
                Err((
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "expected a nonnegative --slice",
                    )
                    .into(),
                    None,
                ))
            }
        }
    }
}

pub(super) fn read(path: &Path, output: &Path) -> Result<Vec<u8>, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    match fs::read(path) {
        Ok(bytes) => Ok(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(CliFailure::missing_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
        Err(_) => Err(CliFailure::invalid_model_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )),
    }
}

pub(super) fn import_stl(
    bytes: &[u8],
    name: &str,
    (path, output): (&Path, &Path),
    convert_unit: bool,
) -> Result<ImportedStl, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let mut model = ImportedStl::read(bytes, name).map_err(|_| {
        CliFailure::invalid_model_input(
            path,
            #[cfg(target_os = "linux")]
            output,
        )
    })?;
    if convert_unit && let Some(unit) = model.infer_unit() {
        model.convert_to_millimeters(unit);
    }
    Ok(model)
}

fn apply_transforms(
    models: &mut [ImportedStl],
    transforms: &[CliSavedProjectTransform],
    output: &Path,
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> Result<(), CliFailure> {
    super::ground::apply_ordered(models, transforms).map_err(|error| match error {
        ares_core::SliceError::GroundFacePointMiss => {
            super::ground::point_miss_failure(output, Some(diagnostics))
        }
        error => CliFailure::invalid_parameters(
            #[cfg(target_os = "linux")]
            output,
            format!("{error}\n"),
        ),
    })
}

enum StagedModel {
    Ready(ares_core::CliModel),
    Stl,
}

pub(super) struct LoadedModels {
    pub(super) models: Vec<ares_core::CliModel>,
    pub(super) imported: Option<ImportedStl>,
    pub(super) single_input: Vec<u8>,
    pub(super) mesh: bool,
    pub(super) filename: String,
}

pub(super) fn load_models(
    args: &mut DirectSliceArgs,
    output: &Path,
    plate_batch: bool,
    filament_ids: &super::filament_ids::FilamentIds,
) -> Result<LoadedModels, CliFailure> {
    let multiple = args.inputs.len() > 1;
    let ensure_on_bed = args.ensure_on_bed == Some(true);
    let transforms = args.saved_transform.ordered();
    let skip_fresh_stl = super::skip_objects::matches_fresh_stl(&args.skip_objects);
    let stl_actions = args.convert_unit
        || ensure_on_bed
        || !transforms.is_empty()
        || args.ground.requested()
        || args.repair == Some(true)
        || super::repetitions::active(args.repetitions)
        || filament_ids.requested()
        || skip_fresh_stl;
    let needs_import = plate_batch || stl_actions;
    // Model.cpp:357–360,467–472 reads each input before the action selects plates.
    let fresh = !args.info
        && args.selection.is_some()
        && args.load_settings.is_some() == args.load_filaments.is_some();
    let model_loading = fresh || args.convert_unit;
    let mut models = Vec::new();
    let mut imported = None;
    let mut staged = Vec::new();
    let mut stl_models = Vec::new();
    let mut single_input = Vec::new();
    let mut filename = String::new();
    for (index, path) in args.inputs.iter().enumerate() {
        let ext = crate::input_extension(path);
        if index == 0
            && ext.as_deref() == Some("3mf")
            && path.exists()
            && (filament_ids.requested() || !args.clone_objects.is_empty())
        {
            args.diagnostics.error(format_args!(
                "can not load 3mf when set loaded_filament_ids or clone_objects"
            ));
            return Err(CliFailure::invalid_parameters(
                #[cfg(target_os = "linux")]
                output,
                String::new(),
            ));
        }
        if path
            .to_string_lossy()
            .to_ascii_lowercase()
            .ends_with(".amf.xml")
        {
            return Err(CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                output,
            )
            .with_stderr(format!(
                "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
                path.display()
            )));
        }
        if let Some(error) = ext.as_deref().and_then(crate::unsupported_model_format) {
            return Err(CliFailure::Legacy(Box::new(error)));
        }
        let is_cad = ext.as_deref().is_some_and(crate::is_cad_extension);
        let read_obj = model_loading && ext.as_deref() == Some("obj");
        let read_drc = model_loading && ext.as_deref() == Some("drc");
        let read_archive =
            model_loading && (multiple || args.convert_unit) && ext.as_deref() == Some("3mf");
        let read_amf = model_loading && ext.as_deref() == Some("amf");
        if !read_obj
            && !read_drc
            && !read_archive
            && !read_amf
            && !matches!(ext.as_deref(), Some("stl" | "step" | "stp"))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected .stl, .step, or .stp input",
            )
            .into());
        }
        if is_cad && args.convert_unit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "--convert-unit requires STL input",
            )
            .into());
        }
        if is_cad && multiple {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "multiple direct inputs require STL files",
            )
            .into());
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid model filename"))?;
        if filename.is_empty() {
            filename.push_str(name);
        }
        let bytes = read(path, output)?;
        if let Some(ext) = ext.as_deref() {
            crate::ensure_cad_bytes_match(
                ext,
                &bytes,
                path,
                #[cfg(target_os = "linux")]
                output,
            )?;
        }
        let cli_slot = filament_ids.slot(index, output)?;
        if read_archive {
            let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
            let archive =
                ares_core::CliModel::plain_3mf_selected(&bytes, name, index == 0, selection)
                    .map_err(|error| match error {
                        error @ ares_core::SliceError::EmptySelectedPlate => {
                            CliFailure::empty_selected_import(path, output, error)
                        }
                        ares_core::SliceError::ModelRead(_) => CliFailure::invalid_model_input(
                            path,
                            #[cfg(target_os = "linux")]
                            output,
                        ),
                        ares_core::SliceError::FileListInvalidOrder => {
                            CliFailure::invalid_file_list_order(output)
                        }
                        error => io::Error::other(error).into(),
                    })?
                    .with_cli_filament_slot(cli_slot);
            staged.push(StagedModel::Ready(archive));
        } else if read_obj {
            let model = ares_core::CliModel::obj_with_mtl(&bytes, name, |_, mtl| {
                crate::preset_sources::resolve_obj_mtl(path, mtl)
            })
            .map_err(|error| {
                args.diagnostics.obj_load_error(path, &error);
                CliFailure::invalid_model_input(
                    path,
                    #[cfg(target_os = "linux")]
                    output,
                )
                .with_stderr(format!("{}: {error}\n", path.display()))
            })?
            .with_cli_filament_slot(cli_slot);
            staged.push(StagedModel::Ready(model));
        } else if read_amf {
            let (model, _use_inches) = ares_core::CliModel::amf_with_diagnostic(&bytes, name)
                .map_err(|error| {
                    args.diagnostics.amf_load_error(&error);
                    CliFailure::invalid_model_input(
                        path,
                        #[cfg(target_os = "linux")]
                        output,
                    )
                    .with_stderr(format!("{}: {error}\n", path.display()))
                })?;
            staged.push(StagedModel::Ready(model.with_cli_filament_slot(cli_slot)));
        } else if read_drc {
            let model = ares_core::CliModel::drc(&bytes, name)
                .map_err(|error| {
                    CliFailure::invalid_model_input(
                        path,
                        #[cfg(target_os = "linux")]
                        output,
                    )
                    .with_stderr(format!("{}: {error}\n", path.display()))
                })?
                .with_cli_filament_slot(cli_slot);
            staged.push(StagedModel::Ready(model));
        } else if !is_cad && needs_import {
            let mut model = import_stl(&bytes, name, (path, output), args.convert_unit)?
                .with_cli_ensure_on_bed(ensure_on_bed)
                .with_cli_skip_fresh_stl(skip_fresh_stl)
                .with_cli_filament_slot(cli_slot);
            if plate_batch {
                model =
                    model.with_cli_clone_count(super::clone_objects::count(args, index, output)?);
            }
            stl_models.push(model);
            staged.push(StagedModel::Stl);
        }
        // STL inputs carry no config, so the first input supplies export settings for any count.
        if !read_obj && !read_drc && (!multiple || index == 0) {
            single_input = bytes;
        }
    }
    for model in &mut staged {
        if let StagedModel::Ready(model) = model {
            model.ensure_on_bed();
            if args.convert_unit {
                model.convert_cli_units();
            }
        }
    }
    if !stl_models.is_empty() {
        apply_transforms(&mut stl_models, transforms, output, &mut args.diagnostics)?;
    }
    let mut stl_models = stl_models.into_iter();
    for model in staged {
        match model {
            StagedModel::Ready(model) => models.push(model),
            StagedModel::Stl => {
                let model = stl_models.next().expect("staged STL model");
                if plate_batch {
                    models.push(model.into());
                } else {
                    imported = Some(model);
                }
            }
        }
    }
    Ok(LoadedModels {
        mesh: matches!(
            models.as_slice(),
            [ares_core::CliModel::Obj(..)
                | ares_core::CliModel::Drc(..)
                | ares_core::CliModel::Amf(..)
                | ares_core::CliModel::Plain(..)]
        ),
        models,
        imported,
        single_input,
        filename,
    })
}

/// `--load-defaultfila` fills the empty slots with the first loaded filament.
pub(super) fn fill_default_filaments(
    filaments: &mut [LoadSettingsFile<'_>],
    output: &Path,
) -> Result<(), CliFailure> {
    let first = filaments
        .iter()
        .copied()
        .find(|file| !file.label.is_empty())
        .ok_or_else(|| CliFailure::invalid_preset_file(output))?;
    for file in filaments.iter_mut().filter(|file| file.label.is_empty()) {
        *file = first;
    }
    Ok(())
}

pub(super) fn read_presets(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> Result<(Vec<ReadPresetFile>, Vec<ReadPresetFile>), CliFailure> {
    let mut ctx = PresetReadContext::new(output, Some(&mut args.diagnostics), Some(warnings));
    read_stl_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
        args.load_filaments.as_deref().unwrap_or_default(),
        &mut args.print_overrides,
        &mut ctx,
    )
}
