use std::path::{Path, PathBuf};

use ares_core::ConfigOverrides;

use crate::{
    CliFailure, SliceArgs, args::DirectSliceArgs, diagnostics::DiagnosticLog,
    failure::StlExportFailure, preset_sources::borrow_preset_labels,
};

mod export;
mod routes;
mod validate;
use export::export;
pub(crate) use routes::{requested, run_direct};
use validate::{ExportRequest, reject_unsupported, stl_failure};

pub(super) fn run(
    args: &SliceArgs,
    diagnostics: &mut DiagnosticLog,
    write_report: bool,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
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
        (args.arrange.is_some_and(|value| value != 0), "--arrange"),
        (args.orient.is_some_and(|value| value != 0), "--orient"),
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
    export(ExportRequest {
        diagnostics,
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        datadir: args.datadir.as_deref(),
        repair: args.repair.unwrap_or_default(),
        convert_unit: false,
        orient: false,
        arrange: ares_core::CliArrangeMode::Disable,
        arrange_options: (false, None),
        allow_newer_file: args.allow_newer_file,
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
        technology: Ok(()),
        overrides: ConfigOverrides::default(),
        adopt_stl: false,
        write_report,
        strict_mode: false,
        normative_check: args.project_actions.normative_check,
    })
}

pub(super) fn run_direct_with_report(
    args: &mut DirectSliceArgs,
    write_report: bool,
) -> Result<(), CliFailure> {
    let outputdir = args.outputdir.as_deref().unwrap_or_else(|| Path::new("."));
    let plural = args.export_stls.is_some();
    let raw = args.arrange.disabled(); // OrcaSlicer.cpp:5051-5066: `--arrange 0` keeps raw placement.
    let blocked = |input: &PathBuf| {
        let ext = input.extension();
        !ext.is_some_and(|e| e.eq_ignore_ascii_case("stl"))
            && !ext.is_some_and(|e| e.eq_ignore_ascii_case("3mf"))
    };
    if !plural && let Some(input) = args.inputs.iter().find(|input| blocked(input)) {
        // Upstream dispatches by extension (Model.cpp read_from_file): the
        // unknown-format error is only its final else. Formats it loads but
        // this route does not port yet stay a loud deferral instead.
        let extension = input
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        const DEFERRED: &[&str] = &[
            "obj", "amf", "3mf", "svg", "drc", "glb", "gltf", "fbx", "step", "stp", "oltp", "usd",
            "usda", "usdc", "usdz", "abc", "ply",
        ];
        let label = if input
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .ends_with(".amf.xml")
        {
            "amf.xml"
        } else {
            extension.as_str()
        };
        if label == "amf.xml" || DEFERRED.contains(&extension.as_str()) {
            return Err(stl_failure(
                &outputdir.join("result.stl"),
                StlExportFailure::Unsupported,
                format!("unsupported STL export input format .{label}: deferred"),
            ));
        }
        return Err(CliFailure::export_failure(
            #[cfg(target_os = "linux")]
            &outputdir.join("result.stl"),
            (-6, "The input model file to the slicer can not be parsed."),
            format!(
                "{}: Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.\n",
                input.display()
            ),
        ));
    }
    // OrcaSlicer.cpp:1545,5051-5066: only an explicit --arrange 0 disables
    // the default arrange; omitted/auto values keep it armed. The
    // singular and plural actions share the pipeline (`:6398-6412`), so
    // the arranged route also serves plural STL and plain 3MF inputs.
    let all_stl = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl"))
    });
    let all_stl_or_plain = args.inputs.iter().all(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("stl") || ext.eq_ignore_ascii_case("3mf"))
    });
    let arrange_default = !args.arrange.disabled() && all_stl_or_plain;
    let plain_raw_convert = raw && !all_stl && args.inputs.iter().all(|input| !blocked(input));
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
            (args.uptodate, "--uptodate"),
            (args.uptodate_settings.is_some(), "--uptodate-settings"),
            (args.uptodate_filaments.is_some(), "--uptodate-filaments"),
            (args.load_defaultfila, "--load-defaultfila"),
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
    let technology =
        crate::failure::technology_without_presets(args, &outputdir.join("result.stl"));
    let overrides = std::mem::take(&mut args.print_overrides);
    let strict_mode = args.strict_enabled();
    export(ExportRequest {
        diagnostics: &mut args.diagnostics,
        inputs: &args.inputs,
        outputdir,
        export_stls: args.export_stls.as_deref(),
        datadir: args.datadir.as_deref(),
        repair: args.repair == Some(true),
        convert_unit: args.convert_unit,
        orient: args.orient == Some(1),
        arrange: args.arrange.core_mode(),
        arrange_options: (args.arrange.allow_rotations, args.arrange.align_to_y_axis),
        allow_newer_file: args.allow_newer_file,
        load_settings: args
            .load_settings
            .as_deref()
            .map(borrow_preset_labels)
            .unwrap_or_default(),
        load_filaments: borrow_preset_labels(args.load_filaments.as_deref().unwrap_or_default()),
        technology,
        overrides,
        adopt_stl: all_stl,
        write_report,
        strict_mode,
        normative_check: args.project_actions.normative_check,
    })
}
