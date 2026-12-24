use std::{fs, io, path::Path};

use ares_core::{CliSavedProjectTransform, ImportedStl};

use crate::args::DirectSliceArgs;
use crate::failure::CliFailure;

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
        if args.selection != Some(0)
            || !selects_single_stl(args)
            || args.load_settings.is_none()
            || args.load_filaments.is_none()
        {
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

fn convert_loaded_stl(mut stl: ImportedStl, convert_unit: bool) -> ImportedStl {
    if let (true, Some(unit)) = (convert_unit, stl.infer_unit()) {
        stl.convert_to_millimeters(unit);
    }
    stl
}

fn load_amf(
    bytes: &[u8],
    name: &str,
    (path, output): (&Path, &Path),
    diagnostics: &mut crate::diagnostics::DiagnosticLog,
) -> Result<ares_core::CliModel, CliFailure> {
    #[cfg(not(target_os = "linux"))]
    let _ = output;
    let (model, _use_inches) =
        ares_core::CliModel::amf_with_diagnostic(bytes, name).map_err(|error| {
            diagnostics.amf_load_error(&error);
            CliFailure::invalid_model_input(
                path,
                #[cfg(target_os = "linux")]
                output,
            )
            .with_stderr(format!("{}: {error}\n", path.display()))
        })?;
    Ok(model)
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
    let needs_import = plate_batch || stl_actions || loaded_stl;
    let mut loaded_inputs = loaded_inputs.into_iter();
    // Model.cpp:357–360,467–472 reads each input before the action selects plates.
    let fresh = !stl_actions
        && !args.info
        && args.selection.is_some()
        && args.load_settings.is_some() == args.load_filaments.is_some();
    let mut models = Vec::new();
    let mut imported = None;
    let mut staged = Vec::new();
    let mut stl_models = Vec::new();
    let mut single_input = Vec::new();
    let mut filename = String::new();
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
        let read_obj = fresh && ext.as_deref() == Some("obj");
        let read_drc = fresh && ext.as_deref() == Some("drc");
        let read_archive = fresh && multiple && ext.as_deref() == Some("3mf");
        let read_amf = fresh && ext.as_deref() == Some("amf");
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
        let (bytes, loaded_model) = match loaded_inputs.next() {
            Some(crate::first_3mf::LoadedInput { bytes, model, .. }) => (bytes, model),
            None => (read(path, output)?, None),
        };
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
            };
            staged.push(StagedModel::Ready(archive.map_err(
                |error| match error {
                    ares_core::SliceError::ModelRead(_) => CliFailure::invalid_model_input(
                        path,
                        #[cfg(target_os = "linux")]
                        output,
                    ),
                    ares_core::SliceError::FileListInvalidOrder => {
                        CliFailure::invalid_file_list_order(output)
                    }
                    error => io::Error::other(error).into(),
                },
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
            staged.push(StagedModel::Ready(model));
        } else if read_amf {
            let model = match loaded_model {
                Some(model) => model,
                None => load_amf(&bytes, name, (path, output), &mut args.diagnostics)?,
            };
            staged.push(StagedModel::Ready(model));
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
            staged.push(StagedModel::Ready(model));
        } else if !is_cad && needs_import {
            let mut model = match loaded_model {
                Some(ares_core::CliModel::Stl(stl)) => convert_loaded_stl(*stl, args.convert_unit),
                _ => import_stl(&bytes, name, (path, output), args.convert_unit)?,
            }
            .with_cli_ensure_on_bed(ensure_on_bed)
            .with_cli_skip_fresh_stl(skip_fresh_stl)
            .with_cli_filament_slot(filament_ids.slot(index, output)?);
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
            [ares_core::CliModel::Obj(_)
                | ares_core::CliModel::Amf(_)
                | ares_core::CliModel::Drc(_)]
        ),
        models,
        imported,
        single_input,
        filename,
    })
}
