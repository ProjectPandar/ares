mod analyze;
mod arc_accounting;
mod check_context;
mod colors;
mod delays;
mod elegoo;
mod envelope;
mod estimate;
mod estimated_stats;
mod exclusion_volume_check;
pub(super) mod exclusion_volume_result;
mod export_lines;
mod export_stream;
pub(super) mod filament_change;
pub(in crate::project_slice::gcode_emit) mod gcode_reader;
mod limits;
mod material_statistics;
mod motion;
mod motion_util;
mod moves;
mod post_export_check;
mod pre_heating;
mod printable_area_check;
mod retraction;
mod retraction_tracking;
pub(super) use retraction::RetractionValues;
mod schedule;
mod slot_limits;
mod stats;
mod stop_times;
mod time;
mod used_filaments;
mod virtual_motion;
use crate::gcode_processor::post_export;
use crate::options::GCodeFlavor;
pub(super) use analyze::analyze_final_gcode;
pub(super) use colors::extruder_colors;
use estimate::Estimate;
pub(super) use estimate::stream::StreamEstimate;
pub(crate) use limits::ProcessorLimits;
use moves::{MoveRecorder, RecordMode};
pub(super) use stats::DEFERRED_PLACEHOLDERS;

pub(super) struct PrecomputedPass1<'a>(Estimate, MoveRecorder<'a>);

pub(super) const FIRST_M73_TAG: &str = ";_GP_FIRST_LINE_M73_PLACEHOLDER";
pub(super) const LAST_M73_TAG: &str = ";_GP_LAST_LINE_M73_PLACEHOLDER";
pub(super) const ESTIMATED_PRINTING_TIME_TAG: &str = ";_GP_ESTIMATED_PRINTING_TIME_PLACEHOLDER";
pub(super) const TOTAL_LAYER_NUMBER_TAG: &str = ";_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER";

pub(super) struct ProcessorConfig<'a> {
    limits: ProcessorLimits,
    settings: &'a crate::ProjectSettings,
    pub(super) retraction: RetractionValues,
    detect_layer_based_on_tag: bool,
    record_moves: bool,
    xy_offset: [f64; 2],
    check_printable_area: bool,
    mass_locator: Option<super::object_mass::Locator<'a>>,
    writer_extruders: Vec<usize>,
    pre_heating: bool,
    /// `nozzle_group_result.get_nozzle_from_id` consumed by `GCodeProcessor.cpp:2217-2223`.
    nozzle_group_result: &'a [crate::project_slice::gcode_emit::tool_ordering::NozzleGroup],
    nozzle_counts: &'a [i64],
    layered_group: Option<
        &'a crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult,
    >,
    published_nozzle_map: Option<&'a crate::OrcaInts>,
}

impl ProcessorLimits {
    pub(super) fn with_settings(self, settings: &crate::ProjectSettings) -> ProcessorConfig<'_> {
        ProcessorConfig {
            limits: self,
            settings,
            retraction: RetractionValues::from_settings(settings),
            detect_layer_based_on_tag: settings.process.print.spiral_mode.0
                || settings.project.gcode.has_scarf_joint_seam.0,
            record_moves: false,
            xy_offset: [0.0; 2],
            check_printable_area: false,
            mass_locator: None,
            writer_extruders: Vec::new(),
            pre_heating: false,
            nozzle_group_result: &[],
            nozzle_counts: &[1],
            layered_group: None,
            published_nozzle_map: None,
        }
    }
}

impl<'a> ProcessorConfig<'a> {
    pub(super) fn retraction(self, retraction: RetractionValues) -> Self {
        Self { retraction, ..self }
    }
    pub(super) fn mass_locator(
        self,
        mass_locator: Option<super::object_mass::Locator<'a>>,
    ) -> Self {
        Self {
            mass_locator,
            ..self
        }
    }
    pub(super) fn recording_moves(self, record_moves: bool) -> Self {
        Self {
            record_moves,
            ..self
        }
    }
    pub(super) fn xy_offset(self, xy_offset: [f64; 2]) -> Self {
        Self { xy_offset, ..self }
    }
    pub(super) fn checking_printable_area(self) -> Self {
        Self {
            check_printable_area: true,
            ..self
        }
    }
    pub(super) fn writer_extruders(self, writer_extruders: Vec<usize>) -> Self {
        Self {
            writer_extruders,
            ..self
        }
    }
    pub(super) fn pre_heating(self, pre_heating: bool) -> Self {
        Self {
            pre_heating,
            ..self
        }
    }
    pub(super) fn nozzle_counts(self, nozzle_counts: &'a [i64]) -> Self {
        Self {
            nozzle_counts,
            ..self
        }
    }
    pub(super) fn nozzle_groups(
        self,
        nozzle_group_result: &'a [crate::project_slice::gcode_emit::tool_ordering::NozzleGroup],
    ) -> Self {
        Self {
            nozzle_group_result,
            ..self
        }
    }
    pub(super) fn layered_group(
        self,
        layered_group: Option<
            &'a crate::project_slice::gcode_emit::tool_ordering::layered_group::LayeredNozzleGroupResult,
        >,
    ) -> Self {
        Self {
            layered_group,
            ..self
        }
    }
    pub(super) fn published_nozzle_map(self, map: Option<&'a crate::OrcaInts>) -> Self {
        Self {
            published_nozzle_map: map,
            ..self
        }
    }
}

/// `GCodeProcessor::apply_config` + `process_file`/`process_buffer` + `finalize`.
pub fn process_gcode(
    gcode: &str,
    settings: &crate::ProjectSettings,
    bbl_printer: bool,
    post_process: bool,
) -> crate::ProcessedGCode {
    let limits = ProcessorLimits::from_config(
        &settings.printer.machine,
        settings.printer.gcode.gcode_flavor,
        bbl_printer,
    );
    let mut out = Vec::new();
    let streamed = process_to_sink(
        gcode.as_bytes().to_vec(),
        (
            post_process,
            // `GCodeProcessor::apply_config` sets load time independently of
            // `finalize(bool)` (`GCodeProcessor.cpp:3217,3558-3560`).
            settings.printer.gcode.machine_load_filament_time.0,
            (0.0, 0.0),
            (0.0, 0.0),
        ),
        &limits
            .with_settings(settings)
            .writer_extruders((0..settings.filament.gcode.filament_diameter.0.len()).collect())
            .recording_moves(true),
        (None, None, None, false, &[]),
        &mut out,
    )
    .expect("in-memory Vec<u8> GCodeSink cannot fail");
    streamed.into_processed(out)
}

pub(super) fn process_to_sink<'a>(
    output: Vec<u8>,
    (post_process, machine_load_filament_time, tower_statistics, seam_totals): (
        bool,
        f64,
        (f64, f64),
        (f32, f32),
    ),
    config: &'a ProcessorConfig<'a>,
    check: check_context::CheckContext<'a, '_>,
    sink: &mut dyn crate::GCodeSink,
) -> Result<crate::StreamedGCode, crate::SliceError> {
    let (
        printable_area_check,
        precomputed,
        diagnostics,
        allow_toolpath_outside,
        first_layer_filaments,
    ) = check;
    let limits = config.limits;
    // The injector reads the moves and the line map.
    let record_moves = config.record_moves || config.pre_heating;
    let (bytes_written, processor_result, estimate, print_statistics) = {
        let text = std::str::from_utf8(&output).expect("generated G-code is UTF-8");
        let PrecomputedPass1(mut estimate, recorder) = precomputed.unwrap_or_else(|| {
            let mode = if record_moves {
                RecordMode::Full
            } else if moves::tags::text_has_custom_tag(text, limits.bbl_printer) {
                RecordMode::CacheOnly
            } else {
                RecordMode::StatsOnly
            };
            let mut recorder = MoveRecorder::new(config, mode);
            let estimate = Estimate::record(
                text.lines(),
                machine_load_filament_time,
                config,
                &mut recorder,
                diagnostics,
            );
            PrecomputedPass1(estimate, recorder)
        });
        estimate.print_statistics.total_seam_gap_distance = seam_totals.0;
        estimate.print_statistics.total_seam_scarf_distance = seam_totals.1;
        let line_count = estimate.line_count;
        let print_statistics = summarize_estimate(&mut estimate, config.settings, |id| {
            config.writer_extruders.contains(&id)
        });
        let materials =
            material_statistics::MaterialStatistics::new(&estimate.print_statistics, config);
        let prepare_time = estimate.prepare;
        let model_time = (estimate.total - prepare_time).max(0.0);
        let first_layer_time = f64::from(estimate.initial_layer_time);
        let deferred = stats::values(
            estimate.total,
            &materials,
            config.settings.printer.gcode.time_cost.0,
            tower_statistics,
        );
        let pass = export_stream::StreamPass {
            text,
            post_process,
            line_count,
            layer_count: recorder.layer_count(),
            record_moves,
            estimate: &estimate,
            materials: &materials,
            deferred: &deferred,
            first_layer_time,
            model_time,
        };
        let mut limit_filament_maps = Vec::new();
        let mut gcode_check_result = crate::gcode_processor::GCodeCheckResult::default();
        if let Some(traversal) = printable_area_check {
            let settings = &traversal.resolved.views.full;
            let (origin_x, origin_y) = traversal.project.plate_origin();
            let xy_offset = [origin_x, origin_y];
            let outcome = match estimate.printable_area.as_ref() {
                Some(tracker) => tracker.result(settings)?,
                None => crate::gcode_processor::printable_area::PrintableAreaOutcome::NeedsExact,
            };
            let check = match outcome {
                crate::gcode_processor::printable_area::PrintableAreaOutcome::Resolved(check) => {
                    check
                }
                crate::gcode_processor::printable_area::PrintableAreaOutcome::NeedsExact => {
                    printable_area_check::exact_check(
                        text,
                        machine_load_filament_time,
                        config,
                        settings,
                        xy_offset,
                    )?
                }
            };
            let area_error = check.error_code;
            let mass_error = estimated_stats::exceeds_printed_mass(
                &print_statistics,
                &estimate.print_statistics,
                &config.writer_extruders,
                config.settings,
            );
            let error_code = area_error | (u16::from(mass_error) << 11);
            if error_code != 0 && !allow_toolpath_outside {
                let mut gcode = Vec::new();
                run_pass_two(&pass, config, recorder, &mut gcode)?;
                return Err(super::retained_output::outside_printable_area(
                    error_code, gcode, traversal,
                ));
            }
            let (check_result, maps) = post_export::check_result(error_code, check);
            gcode_check_result = check_result;
            limit_filament_maps = maps;
        }
        let (bytes_written, mut processor_result) = run_pass_two(&pass, config, recorder, sink)?;
        post_export_check::finish(
            &mut processor_result,
            printable_area_check.map(|traversal| (traversal, first_layer_filaments)),
            (limit_filament_maps, &mut gcode_check_result),
        )?;
        processor_result.gcode_check_result = gcode_check_result;
        (bytes_written, processor_result, estimate, print_statistics)
    };
    drop(output);
    Ok(complete_result(
        processor_result,
        estimate,
        config,
        bytes_written,
        print_statistics,
    ))
}

fn summarize_estimate(
    estimate: &mut Estimate,
    settings: &crate::ProjectSettings,
    include_filament: impl Fn(usize) -> bool,
) -> crate::PrintStatistics {
    // `GCodeProcessor::get_time` preserves the double machine time.
    estimate.print_statistics.normal_time = estimate.total;
    // `estimate.prepare` is the f32 prepare-stage sum widened to f64.
    estimate.print_statistics.normal_prepare_time = estimate.prepare as f32;
    estimated_stats::update_print_estimated_stats(
        &estimate.print_statistics,
        include_filament,
        settings,
    )
}

fn complete_result(
    mut processor_result: crate::GCodeProcessorResult,
    estimate: Estimate,
    config: &ProcessorConfig<'_>,
    bytes_written: usize,
    print_statistics: crate::PrintStatistics,
) -> crate::StreamedGCode {
    estimate.apply_to_result(config, &mut processor_result);
    processor_result.filament_map = config
        .settings
        .project
        .gcode
        .filament_map
        .0
        .iter()
        .map(|value| value.0)
        .collect();
    let preset = &config.settings.project.preset;
    processor_result.settings_ids = crate::gcode_processor::GCodeSettingsIds {
        printer: preset.printer_settings_id.0.clone(),
        print: preset.print_settings_id.0.clone(),
        filament: preset.filament_settings_id.0.clone(),
    };
    processor_result.bed_type = config.settings.project.print.curr_bed_type;
    processor_result.extruder_colors = extruder_colors(&config.settings.filament.gcode);
    crate::StreamedGCode {
        bytes_written,
        warnings: Vec::new(),
        validation_warnings: Vec::new(),
        result: processor_result,
        print_statistics,
        archive: None,
        saved_diagnostics: Vec::new(),
        prime_tower_outside: false,
    }
}

fn run_pass_two(
    pass: &export_stream::StreamPass<'_>,
    config: &ProcessorConfig<'_>,
    recorder: MoveRecorder<'_>,
    sink: &mut dyn crate::GCodeSink,
) -> Result<(usize, crate::GCodeProcessorResult), crate::SliceError> {
    if !config.pre_heating {
        sink.reserve_hint(pass.text.len());
        let (bytes_written, line_map) = export_stream::emit(pass, config, sink)?;
        let processor_result = line_map
            .map(|line_map| recorder.finish(|line| line_map[line as usize]))
            .filter(|_| config.record_moves)
            .unwrap_or_default();
        return Ok((bytes_written, processor_result));
    }
    let mut intermediate = Vec::with_capacity(pass.text.len());
    let (_, line_map) = export_stream::emit(pass, config, &mut intermediate)?;
    let line_map = line_map.expect("pre_heating tracks line map");
    let mut full_result = recorder.finish(|line| line_map[line as usize]);
    let bytes_written = pre_heating::inject_to_sink(
        (pass.text.lines(), &line_map),
        config.settings,
        (
            config.nozzle_group_result,
            config.nozzle_counts,
            config.layered_group,
            config.published_nozzle_map,
        ),
        (&intermediate, &mut full_result.moves),
        sink,
    )?;
    let processor_result = if config.record_moves {
        full_result
    } else {
        Default::default()
    };
    Ok((bytes_written, processor_result))
}
