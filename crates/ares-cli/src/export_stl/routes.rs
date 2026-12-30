use ares_core::ConfigOverrides;

use std::sync::Arc;
use std::{io, path::Path};

use crate::{CliFailure, SliceArgs, args::DirectSliceArgs};

use super::validate::{ExportRequest, reject_unloadable_inputs};

pub(super) fn export_raw_transformed<'a>(
    inputs_paths: Vec<(&'a [u8], &'a str, &'a str)>,
    args: &super::validate::ExportRequest<'_>,
    transforms: &[ares_core::CliSavedProjectTransform],
) -> Result<
    (
        Vec<ares_core::StlExport>,
        Vec<ares_core::SavedProjectDiagnostic>,
    ),
    ares_core::SliceError,
> {
    let overrides = ConfigOverrides::default();
    let presets = ares_core::LoadSettingsRequest {
        loaded_sources: None,
        settings: &[],
        filaments: &[],
        overrides: &overrides,
    };
    ares_core::export_stls_arranged_cli_with_source_paths(
        inputs_paths,
        presets,
        ares_core::StlArrangeOptions {
            orient: args.orient,
            allow_rotations: args.arrange_options.0,
            align_to_y_axis: args.arrange_options.1,
        },
        (args.arrange, &args.clone_objects, &args.load_filament_ids),
        transforms,
    )
}

pub(super) fn saved_project_bytes<'a>(files: &'a [(Arc<Vec<u8>>, &'a str)]) -> &'a [u8] {
    let (input, _) = files
        .iter()
        .find(|(bytes, filename)| ares_core::is_saved_project_input(bytes, filename))
        .expect("saved project input");
    input
}

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair == Some(true)
}

pub(crate) fn run_direct_with_report(
    args: &mut DirectSliceArgs,
    write_report: bool,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    args.diagnostics.startup_version();
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let clone_objects = args.clone_objects.clone();
    let load_filament_ids = args.load_filament_ids.clone();
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    crate::custom_gcodes::read(
        args.project_actions.load_custom_gcodes.as_deref(),
        &outputdir.join("result.json"),
        false,
    )?;
    // OrcaSlicer.cpp:1545,5051-5066: only an explicit --arrange 0 disables
    // the default arrange; omitted/auto values keep it armed. The
    // singular and plural actions share the pipeline (`:6398-6412`), so
    // the arranged route also serves plural STL, 3MF, OBJ and AMF inputs.
    let all_stl = args.inputs.iter().all(|input| {
        crate::input_extension(input).is_some_and(|ext| ext == "stl" || ext == "oltp")
    });
    let report = outputdir.join("result.stl");
    crate::preset_sources::apply_default_filament(
        &mut args.load_filaments,
        args.load_defaultfila,
        &report,
    )?;
    let technology = crate::failure::technology_without_presets(args, &report);
    if args.selection.is_none() {
        crate::direct_stl::repetitions::admit(args, &report)?;
    }
    if let Err(failure) = args.saved_transform.validate_scale(&report) {
        if let Some(project) = admission.project() {
            let source = project
                .upward_source()
                .map_err(|error| io::Error::other(error.to_string()))?;
            let resources = crate::installed_resources::resolve(None)?;
            args.diagnostics.project_vendors(
                source,
                (&[], &[], None),
                (None, None, false),
                Some(&resources),
            );
        }
        if args.uptodate && args.load_settings.is_none() {
            args.diagnostics.variant_misses(None, (&[], None));
        }
        if let Some(ratio) = args.saved_transform.invalid_scale_ratio() {
            args.diagnostics
                .error(format_args!("Invalid params:invalid scale ratio {ratio}"));
        }
        let upward = admission.project().map_or_else(
            || Ok(Vec::new()),
            |project| crate::compatible_machine::project_upward(project, None),
        )?;
        return Err(failure.with_upward_report(upward));
    }
    if let Some(message) = args.saved_transform.take_ground_error() {
        return Err(crate::direct_stl::ground::parse_failure_logged(
            message,
            &report,
            &mut args.diagnostics,
        ));
    }
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let overrides = args.print_overrides.clone();
    let strict_mode = args.strict_enabled();
    let orient = args.effective_orient();
    super::export(
        ExportRequest {
            diagnostics: &mut args.diagnostics,
            warnings,
            actions: &args.project_actions,
            inputs: &args.inputs,
            outputdir,
            selection: args.selection,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            convert_unit: args.convert_unit,
            orient: crate::orientation::diagnostic(orient),
            ensure_on_bed: args.ensure_on_bed == Some(true),
            arrange: args.arrange.core_mode(),
            arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
            allow_multicolor_oneplate: args.arrange.allow_multicolor_oneplate,
            transforms: args.saved_transform.ordered().to_vec(),
            clone_objects,
            load_filament_ids,
            repetitions: args.repetitions.unwrap_or(1),
            skip_objects: args.skip_objects.clone(),
            allow_newer_file: args.allow_newer_file,
            enable_timelapse: args.enable_timelapse,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
            load_settings: args.load_settings.clone().unwrap_or_default(),
            load_filaments: args.load_filaments.clone().unwrap_or_default(),
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            technology,
            overrides,
            adopt_stl: all_stl,
            write_report,
            strict_mode,
        },
        admission,
    )
}
