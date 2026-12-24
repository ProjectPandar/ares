use std::{io, path::Path, sync::Arc};

use ares_core::{CliSavedProjectTransform, ImportedStl};

use crate::args::DirectSliceArgs;
use crate::failure::CliFailure;
use crate::preset_sources::{PresetReadContext, ReadPresetFile, read_stl_preset_files};

mod read;
use read::{convert_loaded_stl, import_stl, load_amf};

pub(super) fn selects_single_stl(args: &DirectSliceArgs) -> bool {
    args.selection.is_some()
        && matches!(args.inputs.as_slice(), [input]
            if crate::input_extension(input).as_deref() == Some("stl"))
}

pub(super) fn slice_selection(
    args: &DirectSliceArgs,
    project: Option<&ares_core::CliPresetProject>,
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
    match u32::try_from(selection) {
        Ok(selection) => Ok(selection),
        Err(_) => {
            let mut failure = CliFailure::invalid_slice_selection(
                #[cfg(target_os = "linux")]
                output,
            );
            if let Some(project) =
                project.filter(|_| args.load_settings.is_none() && args.load_filaments.is_none())
            {
                failure = failure.with_upward_report(
                    crate::compatible_machine::project_upward(project, None)
                        .map_err(|error| (error, None))?,
                );
            }
            Err((failure, Some(selection)))
        }
    }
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
    pub(super) single_input: Arc<Vec<u8>>,
    pub(super) mesh: bool,
    pub(super) filename: String,
}

pub(super) fn load_models(
    args: &mut DirectSliceArgs,
    output: &Path,
    plate_batch: bool,
    filament_ids: &super::filament_ids::FilamentIds,
    admission: &mut crate::first_3mf::Admission,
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
    let loaded_inputs = admission.take_inputs();
    let loaded_stl = args.selection.is_some()
        && matches!(
            loaded_inputs.first().and_then(|input| input.model.as_ref()),
            Some(ares_core::CliModel::Stl(_))
        );
    let needs_import = plate_batch || stl_actions || loaded_stl || args.export_settings.is_some();
    let mut loaded_inputs = loaded_inputs.into_iter();
    // Model.cpp:357–360,467–472 reads each input before the action selects plates.
    let fresh = args.selection.is_some();
    let model_loading = fresh || args.convert_unit || args.export_settings.is_some();
    let mut models = Vec::new();
    let mut imported = None;
    let mut staged = Vec::new();
    let mut stl_models = Vec::new();
    let mut single_input = Arc::new(Vec::new());
    let mut filename = String::new();
    let counts = args.clone_objects.clone();
    let prepare = |model: ares_core::CliModel,
                   index,
                   diagnostics: &mut crate::diagnostics::DiagnosticLog|
     -> Result<_, CliFailure> {
        let slot = filament_ids.slot(index, output)?;
        let count = super::clone_objects::count((&counts, index), diagnostics, output)?;
        Ok(model.with_cli_objects(slot, count))
    };
    for (index, path) in args.inputs.iter().enumerate() {
        let ext = crate::input_extension(path);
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
        let export_settings_mesh =
            args.export_settings.is_some() && matches!(ext.as_deref(), Some("obj" | "amf"));
        if !read_obj
            && !read_drc
            && !read_archive
            && !read_amf
            && !matches!(ext.as_deref(), Some("stl" | "oltp" | "step" | "stp"))
            && !export_settings_mesh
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
        let crate::first_3mf::LoadedInput {
            bytes,
            model: loaded_model,
            ..
        } = loaded_inputs.next().expect("every input is admitted");
        if let Some(ext) = ext.as_deref() {
            crate::ensure_cad_bytes_match(
                ext,
                &bytes,
                path,
                #[cfg(target_os = "linux")]
                output,
            )?;
        }
        if read_archive {
            let selection = args.selection.and_then(|plate| u32::try_from(plate).ok());
            let archive = match loaded_model {
                Some(model) => Ok(model),
                None => {
                    ares_core::CliModel::plain_3mf_selected(&bytes, name, index == 0, selection)
                }
            }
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
            })?;
            staged.push(StagedModel::Ready(prepare(
                archive,
                index,
                &mut args.diagnostics,
            )?));
        } else if read_obj {
            let model = match loaded_model {
                Some(model) => model,
                None => ares_core::CliModel::obj_with_mtl(&bytes, name, |_, mtl| {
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
                })?,
            };
            staged.push(StagedModel::Ready(prepare(
                model,
                index,
                &mut args.diagnostics,
            )?));
        } else if read_amf {
            let model = match loaded_model {
                Some(model) => model,
                None => load_amf(&bytes, name, (path, output), &mut args.diagnostics)?,
            };
            staged.push(StagedModel::Ready(prepare(
                model,
                index,
                &mut args.diagnostics,
            )?));
        } else if read_drc {
            let model = match loaded_model {
                Some(model) => model,
                None => ares_core::CliModel::drc(&bytes, name).map_err(|error| {
                    CliFailure::invalid_model_input(
                        path,
                        #[cfg(target_os = "linux")]
                        output,
                    )
                    .with_stderr(format!("{}: {error}\n", path.display()))
                })?,
            };
            staged.push(StagedModel::Ready(prepare(
                model,
                index,
                &mut args.diagnostics,
            )?));
        } else if !is_cad && needs_import {
            let mut model = match loaded_model {
                Some(ares_core::CliModel::Stl(stl)) => convert_loaded_stl(*stl, args.convert_unit),
                _ => import_stl(&bytes, name, (path, output), args.convert_unit)?,
            }
            .with_cli_ensure_on_bed(ensure_on_bed)
            .with_cli_skip_fresh_stl(skip_fresh_stl)
            .with_cli_filament_slot(filament_ids.slot(index, output)?);
            if plate_batch {
                model = model.with_cli_clone_count(super::clone_objects::count(
                    (&counts, index),
                    &mut args.diagnostics,
                    output,
                )?);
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
                if plate_batch || args.export_settings.is_some() {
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
                | ares_core::CliModel::Plain(..)
                | ares_core::CliModel::Prepared(..)]
        ),
        models,
        imported,
        single_input,
        filename,
    })
}

pub(super) fn read_presets(
    args: &mut DirectSliceArgs,
    output: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> Result<
    (
        Vec<ReadPresetFile>,
        Vec<ReadPresetFile>,
        ares_core::LoadedPresetSources,
    ),
    CliFailure,
> {
    let mut ctx = PresetReadContext::new(
        args.datadir.as_deref(),
        output,
        Some(&mut args.diagnostics),
        Some(warnings),
    );
    let (settings, filaments) = read_stl_preset_files(
        args.load_settings.as_deref().unwrap_or_default(),
        args.load_filaments.as_deref().unwrap_or_default(),
        &mut args.print_overrides,
        &mut ctx,
    )?;
    Ok((settings, filaments, ctx.into_sources()))
}
