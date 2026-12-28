use std::{cell::RefCell, sync::Arc};

use ares_core::{CliPresetProject, ConfigOverrides};

use super::context;
use super::guards;
use super::replacement;
use crate::{
    args::DirectSliceArgs,
    failure::{CliFailure, slicedata::SliceOutcome},
    gcode_file_sink::with_output,
    slice_plates::{self, PlateOptions},
};

pub(super) struct SelectionZero<'a> {
    pub(super) args: &'a mut DirectSliceArgs,
    pub(super) selection: i32,
    pub(super) bytes: Arc<Vec<u8>>,
    pub(super) preloaded: Option<CliPresetProject>,
    pub(super) overrides: &'a ConfigOverrides,
    pub(super) warnings: &'a mut crate::PositionalWarnings,
    pub(super) pipe: &'a crate::progress_pipe::ProgressPipe,
}

pub(super) async fn run(input: SelectionZero<'_>) -> Result<SliceOutcome, CliFailure> {
    let SelectionZero {
        args,
        selection,
        bytes,
        preloaded,
        overrides,
        warnings,
        pipe,
    } = input;
    let output = guards::output_path(args, selection);
    let directory = args.outputdir.as_deref();
    let statistics = args.export_statistics;
    let files = (
        args.load_settings.as_deref(),
        args.load_filaments.as_deref(),
    );
    let replacement_refresh_settings = replacement::replacement_refresh_settings(
        args.uptodate,
        args.uptodate_settings.as_deref(),
        files,
    );
    let input = &args.inputs[0];
    let context = context::base(args)
        .with_cli_skip_objects(&args.skip_objects)
        .with_cli_repetitions(args.repetitions.unwrap_or(1));
    let mut diagnostics = context::take_diagnostics(&mut args.diagnostics);
    let no_check = args.slice_no_check();
    let export_slicedata = args.slice_export_slicedata();
    let output_name = RefCell::new(None);
    let input_file = input.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let context = with_output(context, (input_file, &output), &output_name);
    let result = slice_plates::run(
        PlateOptions {
            input,
            directory,
            actions: &args.project_actions,
            datadir: args.datadir.as_deref(),
            time_limit: args.mstpp.last().copied().unwrap_or_default(),
            load_settings: files.0.map(crate::preset_sources::borrow_preset_labels),
            load_filaments: files.1.map(crate::preset_sources::borrow_preset_labels),
            project_preset_catalog: None,
            resources_dir: None,
            uptodate: args.uptodate && files.0.is_none() && files.1.is_none(),
            uptodate_settings: args.uptodate_settings.as_deref(),
            uptodate_filaments: args.uptodate_filaments.as_deref(),
            replacement_refresh_settings,
            orient: args.effective_orient(),
            repair: args.repair == Some(true),
            allow_newer_file: args.allow_newer_file,
            no_check,
            strict: args.strict_enabled(),
            export_statistics: statistics,
            export_slicedata,
            load_slicedata: args.slice_load_slicedata(),
            diagnostics: Some(&mut diagnostics),
            #[cfg(target_os = "linux")]
            report_plate: 1,
        },
        (selection, bytes, preloaded),
        overrides,
        (
            context
                .with_cli_saved_transforms(args.saved_transform.ordered())
                .with_cli_ensure_on_bed(args.ensure_on_bed == Some(true))
                .with_cli_arrange_mode(args.arrange.core_mode())
                .with_cli_load_placement(true)
                .with_no_check(no_check)
                .with_cli_path_conflict_check()
                .with_enable_timelapse(args.enable_timelapse),
            warnings,
            &output_name,
        ),
        pipe,
    );
    args.diagnostics = diagnostics;
    result
}
