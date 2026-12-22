use std::path::{Path, PathBuf};

use crate::{
    CliFailure, SliceArgs, args::DirectSliceArgs, failure::StlExportFailure,
    preset_sources::borrow_preset_labels,
};

use super::validate::{ExportRequest, reject_unsupported, stl_failure};

pub(crate) fn requested(args: &SliceArgs) -> bool {
    args.export_stl.is_some() || args.export_stls.is_some() || args.repair.is_some()
}

pub(crate) fn run_direct(args: &mut DirectSliceArgs) -> Result<(), CliFailure> {
    run_direct_with_report(args, true)
}

pub(crate) fn run_direct_with_report(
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
    super::export(ExportRequest {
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
        allow_multicolor_oneplate: args.arrange.allow_multicolor_oneplate,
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
    })
}
