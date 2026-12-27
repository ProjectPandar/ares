use std::{fs, io, path::Path};

use ares_core::{HubAmsDevice, InputFormat, PresetCatalogHandle, SlicerContext};

use crate::{SliceArgs, failure::CliFailure};

fn failure(args: &SliceArgs, code: i32, message: impl std::fmt::Display) -> CliFailure {
    let output = crate::slice_plates::output_directory(args)
        .map_or_else(|| args.output().to_owned(), |dir| dir.join("plate_1.gcode"));
    admission_error(&output, code, format!("--load-hub-ams: {message}"))
}

pub(super) fn admission_error(_output: &Path, code: i32, detail: String) -> CliFailure {
    CliFailure::admission_error(
        #[cfg(target_os = "linux")]
        _output,
        format!("{detail}\n"),
        code,
        #[cfg(target_os = "linux")]
        0,
        detail,
    )
}

pub(super) fn validate(args: &SliceArgs) -> Result<(), CliFailure> {
    if args.load_hub_ams.is_none() {
        return Ok(());
    }
    if args.load_filaments.is_some() || !args.load_filament_ids.is_empty() {
        return Err(failure(
            args,
            -2,
            "conflicts with --load-filaments and --load-filament-ids",
        ));
    }
    if !matches!(args.inputs.as_slice(), [path] if crate::input_extension(path).as_deref() == Some("3mf"))
        || crate::assembly::requested(args)
        || args.export_stl == Some(true)
        || args.export_stls.is_some()
        || args.repair == Some(true)
    {
        return Err(failure(args, -2, "requires slicing a single 3MF project"));
    }
    Ok(())
}

pub(super) fn load(
    args: &SliceArgs,
    input: &[u8],
) -> Result<Option<(PresetCatalogHandle, HubAmsDevice)>, CliFailure> {
    let Some(path) = &args.load_hub_ams else {
        return Ok(None);
    };
    if InputFormat::detect(input) != InputFormat::ThreeMf {
        return Err(failure(args, -2, "requires slicing a single 3MF project"));
    }
    let document = fs::read(path).map_err(|error| {
        let code = if error.kind() == io::ErrorKind::NotFound {
            -3
        } else {
            -5
        };
        failure(args, code, format_args!("{}: {error}", path.display()))
    })?;
    let device = HubAmsDevice::from_json(&document)
        .map_err(|error| failure(args, -5, format_args!("invalid printer JSON: {error}")))?;
    let catalog = load_catalog(args, args.project_preset_catalog.as_deref())?;
    Ok(Some((catalog, device)))
}

pub(super) fn configure<'a>(
    context: SlicerContext<'a>,
    hub: Option<&'a (PresetCatalogHandle, HubAmsDevice)>,
) -> SlicerContext<'a> {
    match hub {
        Some((catalog, device)) => context.with_hub_ams(catalog, device),
        None => context,
    }
}

fn load_catalog(args: &SliceArgs, path: Option<&Path>) -> Result<PresetCatalogHandle, CliFailure> {
    let mut catalog = if let Some(path) = path {
        PresetCatalogHandle::from_json(&fs::read_to_string(path)?)
            .map_err(|error| failure(args, -5, error))?
    } else {
        let resources = crate::installed_resources::resolve(args.resources_dir.as_deref())?;
        crate::project_presets::load_resources_catalog(&resources)?
    };
    for file in crate::preset_sources::read_preset_list(args.load_settings.as_deref())? {
        if !file.json.is_empty() {
            catalog
                .add_import(file.json.as_bytes(), &file.label)
                .map_err(|error| failure(args, -5, error))?;
        }
    }
    Ok(catalog)
}
