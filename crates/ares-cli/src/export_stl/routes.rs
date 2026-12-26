use std::path::Path;

use crate::{CliFailure, SliceArgs, args::DirectSliceArgs, preset_sources::borrow_preset_labels};

use super::validate::{ExportRequest, reject_unloadable_inputs, reject_unsupported};

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(crate) fn run_direct(
    args: &mut DirectSliceArgs,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    #[cfg(target_os = "linux")]
    let pipe = args
        .selection
        .is_none()
        .then(|| crate::progress_pipe::ProgressPipe::start_project(args));
    let result = super::run_direct_with_report(args, true, warnings, admission);
    #[cfg(target_os = "linux")]
    if result.is_ok()
        && let Some(pipe) = pipe
    {
        pipe.loading_finished();
        pipe.finish_project();
    }
    result
}

pub(crate) fn run_direct_with_report(
    args: &mut DirectSliceArgs,
    write_report: bool,
    warnings: &mut crate::PositionalWarnings,
    admission: &mut crate::first_3mf::Admission,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let raw = args.arrange.disabled(); // OrcaSlicer.cpp:5051-5066: `--arrange 0` keeps raw placement.
    reject_unloadable_inputs(&args.inputs, outputdir)?;
    // OrcaSlicer.cpp:1545,5051-5066: only an explicit --arrange 0 disables
    // the default arrange; omitted/auto values keep it armed. The
    // singular and plural actions share the pipeline (`:6398-6412`), so
    // the arranged route also serves plural STL, 3MF, OBJ and AMF inputs.
    let all_stl = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("oltp"))
    });
    let all_stl_or_plain = args.inputs.iter().all(|input| {
        input.extension().is_some_and(|ext| {
            ["stl", "oltp", "3mf", "obj", "amf", "drc"]
                .iter()
                .any(|name| ext.eq_ignore_ascii_case(name))
        })
    });
    let arrange_default = !args.arrange.disabled() && all_stl_or_plain;
    let plain_raw_convert = raw && !all_stl;
    let plain_arranged_convert = arrange_default && !all_stl;
    reject_unsupported(
        outputdir,
        &[
            (args.arrange.forced() && !arrange_default, "--arrange"),
            (
                args.orient.is_some_and(|value| value != 0) && !all_stl_or_plain,
                "--orient",
            ),
            (args.export_statistics, "--export-statistics"),
            (args.mtcpp.is_some(), "--mtcpp"),
            (args.enable_timelapse, "--enable-timelapse"),
            (args.filament_map.is_some(), "--filament-map"),
            (args.filament_nozzle_map.is_some(), "--filament-nozzle-map"),
            (args.filament_volume_map.is_some(), "--filament-volume-map"),
            (args.nozzle_volume_type.is_some(), "--nozzle-volume-type"),
            (
                args.convert_unit && !all_stl && !plain_raw_convert && !plain_arranged_convert,
                "--convert-unit",
            ),
        ],
    )?;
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
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let overrides = std::mem::take(&mut args.print_overrides);
    let strict_mode = args.strict_enabled();
    super::export(
        ExportRequest {
            diagnostics: &mut args.diagnostics,
            warnings,
            inputs: &args.inputs,
            outputdir,
            export_stls: args.export_stls.as_deref(),
            datadir: args.datadir.as_deref(),
            repair: args.repair == Some(true),
            convert_unit: args.convert_unit,
            orient: args.orient == Some(1),
            arrange: args.arrange.core_mode(),
            arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
            allow_multicolor_oneplate: args.arrange.allow_multicolor_oneplate,
            allow_newer_file: args.allow_newer_file,
            load_settings: args
                .load_settings
                .as_deref()
                .map(borrow_preset_labels)
                .unwrap_or_default(),
            load_filaments: borrow_preset_labels(
                args.load_filaments.as_deref().unwrap_or_default(),
            ),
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
