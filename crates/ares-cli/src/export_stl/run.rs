use std::path::Path;

use ares_core::ConfigOverrides;

use super::validate::{ExportRequest, reject_unsupported};
use super::{export, reject_unloadable_inputs};
use crate::{CliFailure, SliceArgs, diagnostics::DiagnosticLog};

pub(crate) fn run(
    args: &SliceArgs,
    diagnostics: &mut DiagnosticLog,
    write_report: bool,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let clone_objects = args.clone_objects.clone();
    let load_filament_ids = args.load_filament_ids.clone();
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    let unsupported = [
        (
            args.export_stl.is_none() && args.export_stls.is_none(),
            "--repair without an STL export action",
        ),
        (
            args.export_stl.is_some() && args.export_stls.is_some(),
            "--export-stl with --export-stls",
        ),
        (args.min_save.is_some(), "--min-save"),
        (args.plate.is_some(), "--plate"),
        (args.dump_moves.is_some(), "--dump-moves"),
        (args.overrides.is_some(), "--overrides"),
        (args.options.is_some(), "--options"),
        (args.output.is_some(), "-o"),
        (
            args.project_preset_catalog.is_some(),
            "--project-preset-catalog",
        ),
        (args.resources_dir.is_some(), "--resources-dir"),
        (args.progress, "--progress"),
    ];
    reject_unsupported(outputdir, &unsupported)?;
    export(
        ExportRequest {
            diagnostics,
            warnings,
            inputs: &args.inputs,
            outputdir,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            repair: args.repair.unwrap_or_default(),
            convert_unit: args.convert_unit,
            orient: crate::orientation::diagnostic(args.orient == Some(1)),
            ensure_on_bed: false,
            arrange: match args.arrange {
                Some(0) => ares_core::CliArrangeMode::Disable,
                Some(1) => ares_core::CliArrangeMode::Force,
                _ => ares_core::CliArrangeMode::Auto,
            },
            arrange_options: (args.allow_rotations, args.align_to_y_axis),
            allow_multicolor_oneplate: args.allow_multicolor_oneplate,
            clone_objects,
            load_filament_ids,
            allow_newer_file: args.allow_newer_file,
            enable_timelapse: false,
            skip_modified_gcodes: args.project_actions.skip_modified_gcodes,
            load_settings: args
                .load_settings
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            load_filaments: args
                .load_filaments
                .as_deref()
                .map(crate::split_native_list)
                .unwrap_or_default(),
            uptodate: args.uptodate,
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            technology: Ok(()),
            overrides: ConfigOverrides::default(),
            adopt_stl: false,
            transforms: Vec::new(),
            write_report,
            strict_mode: false,
        },
        admission,
    )
}
