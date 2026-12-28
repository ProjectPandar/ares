# CLI `sliced_info` and fixed pre-action order

## Starting state

This design starts from the accepted batch 10b tip together with TODO 601
slice 4 (`4da9fc91d8`), which already changes the report functions in
`crates/ares-cli/src/failure/*` and `preset_stages.rs` (and removes the old
`with_slice_outcome`, `project_export_empty` and `is_3mf_write_failure`
helpers).  The deletions below are relative to that state; implementation
must not reintroduce them.

## Goal

Replace the per-route report mutations with one `SlicedInfo` value owned by
`dispatch::run`, filled at the same points as `OrcaSlicer.cpp`'s
`sliced_info_t` (`:245-266`), and written by one success/failure writer.  All
CLI routes follow one pre-action order and open/prepare a saved project once.

Upstream order (`OrcaSlicer.cpp`):

1. early option/strict admission (`:1320-1605`);
2. load inputs, model configuration, per-input substitutions and selected
   plate object presence (`:1720-2050`);
3. load/apply presets and preset substitutions (`:2205-2443`);
4. compatibility and `upward_machines` assignment (`:2999-3005`);
5. value check `-18` (`:4275-4283`);
6. transforms, including repetitions (`:4899-5286`);
7. plate-number range check (`:5291-5297`);
8. arrange/model prep (`:5549`, `:6030`);
9. actions (`:6297`), with per-plate refusals (`:6562-6912`), report values
   (`:6926-6932`), post-process warnings (`:7141-7180`), plate push
   (`:7273-7275`), and final export (`:7340-8140`).

Failure before `:6297` leaves only `result.json` (or no report when the
failure occurs before `record_exit_reson`); no G-code, 3MF, settings file, or
other action output may be written.

## Single value and single writer

`SlicedInfo` mirrors `sliced_info_t` and is owned by `dispatch::run` (or the
`ares slice` shared preparation adapter):

- `sliced_plates: Vec<SlicedPlateEntry>`
- `prepare_time`, `export_time` (written as 0 in normalized comparisons, only
  populated at the original points)
- `layer_height: f32`, `wall_loops: i32`, `sparse_infill_density: f32`
- `upward_machines: Vec<String>`, `downward_machines: Vec<String>`
- `warnings: Vec<CliWarning>` (stored in order; stderr is emitted when each
  warning is recorded)
- `strict_mode: bool`

`ResultJson` remains the serializer, but only `SlicedInfo::finish` (one
writer) invokes it for both success and failure.  `CliFailure` carries only
the exit code, error string, failure-specific stderr, and report path; its
metadata fields are removed and the writer reads `SlicedInfo` directly.
`report_path` is always derived from `--outputdir` (`<outputdir>/result.json`
or `./result.json`), never from an export destination; destination text stays
only in stderr.

Deleted/wrapped helpers: `CliFailure::with_upward_report`,
`with_downward_report`, `with_plate_metadata`, `with_validation_detail`,
`with_slicing_warnings`, `with_plate_batch`, `with_stl_reports`,
`with_load_warnings`, `write_plate_batch`,
`write_report_only`, `write_with_plate`, and the route-specific
`write_action_result` callers, plus the separate report storage/sealing in
`PositionalWarnings` (its stderr recording moves to
`SlicedInfo::record_warning`).  `FamilyFailure` disappears or becomes a thin
`(return_code, error_string, stderr, report_path, SlicedInfo)` carrier.

## Fill points, current Ares setters, affected routes, deletions

| Original line | Field/action | Ares current setter(s) | Routes affected | Deleted/merged |
|---|---|---|---|---|
| `:1389` | `strict_mode = m_config.opt_bool("strict")` | `args::DirectSliceArgs::strict_enabled` read at each failure/success writer and passed to `ResultJson::write` | all root commands and `slice` subcommand | per-call `strict_mode` arguments; `SlicedInfo` writes it once before loading |
| `:1720-2050` | load inputs; each model's substitutions immediately (`:1992`); selected plate object presence; first-project 3MF checks | `first_3mf::admit_direct`/`admit_slice`, `Admission::record_warnings`, core `check_selected_import` (`project/domain/plate_selection.rs:207`, `project/export/sliced/selection.rs:29`), `cli_report_config_substitutions` via `PositionalWarnings::record` | all routes with positional inputs; notably `--min-save`/`--export-slicedata`, `--export-settings`, multi-input refusals | `dispatch.rs:360` separate `record_warnings`; `PositionalWarnings` report buffer/attach; per-route re-opening of the first 3MF; selected-plate check outside loading |
| `:2205-2443` | preset load/apply and preset substitutions | `dispatch/preflight.rs::loading` (file read only), `direct_project/presets.rs`, `slice_plates/options.rs::read`, `export_3mf.rs::ExportPresets::load`, `settings_export.rs`, `load_settings.rs`, `project_presets.rs`, `export_stl.rs` | slice, export-3mf, export-settings, export-stl(s), info, min-save/export-slicedata | duplicate `ExportPresets::load`/`read_setting_files`/`read_filament_files` and apply calls; preset warnings routed through `SlicedInfo` |
| `:2999-3005` | compatibility; assign `upward_machines` only after checks pass | `failure/mapping.rs` zeros; `first_3mf.rs::admit_direct` tech check; `direct_project/presets.rs::upward_report`; `slice_plates/admission.rs::plate_vendors`; `export_3mf.rs`/`saved.rs`; `cli_info.rs::admitted_upward`; `assembly/export_3mf.rs`; `downward.rs` | all saved-3MF routes, including non-slice actions and every refusal after compatibility | all `with_upward_report` call sites (25 files) and duplicate `project_upward`/`Export_upward` computations; one assignment after compatibility |
| `:4275-4283` | value check (`-18`) | core `validate_loaded_config` inside `slice_plates_to_sink` / `slice_project_to_sink`; skipped by non-slice actions and run after route-specific checks | all saved-3MF routes, including `--min-save`, `--export-slicedata`, `--export-settings`, `--slice 2` | route-local validation ordering; check runs once in preparation before transforms/repetitions/actions |
| `:4899-5286` | transforms; repetitions refusal (`:4938-4959`) | `direct_stl::repetitions::admit` in `dispatch.rs:390`; `slice_plates/admission.rs::plate_vendors`; `direct_project/presets.rs` / `direct_project.rs`; `export_3mf.rs` | root transforms and saved/plain 3MF/STL repetition routes | early repetitions checks and `with_upward_report` wrappers; one transform stage after value check |
| `:5291-5297` | plate-number range check | `direct_project.rs::guards::selection` / `validate_plate_selection`, `slice_plates/admission.rs`, `export_3mf/saved.rs`, `direct_stl/inputs.rs` | selected-plate slice/export/arrange/info routes | early selection checks and route-specific invalid-plate upward computations; single post-transform stage |
| `:5549`, `:6030` | arrange/model-prep failures | `direct_stl/arrange.rs`, `direct_project.rs`, `slice_plates.rs`, `export_3mf/*` arrange paths | arrange actions and 3MF transform/export paths | duplicate arrange error wrappers; failures read `SlicedInfo` state (upward + warnings, values zero) |
| `:6297` | action loop | `dispatch.rs::run_actions`; route-specific `run` functions reopen/prepare inputs | all root actions, multi-action precheck, and `ares slice` subcommand | per-action project/model opening; actions receive the once-prepared project/input bundle |
| `:6562-6912` | per-plate pre-apply refusals (`-50`, `-52`, `-59`, `-60`, `-66..-69`, `-2`); values still zero (except prior precheck plate) | core `state::apply_plate` and `plate_failure`; CLI `with_plate_batch` code allowlist (`-50|-52|-59|-60|-66|-69|-100`) | saved 3MF `--slice`, STL/plain sliced paths | `with_plate_batch` numeric copying and code lists; core reports stage + values to `SlicedInfo` at the original point |
| `:6926-6932` | numeric summary from `m_print_config`, before apply/validate/second `print->empty()` | `state::ReportConfig::from_views`/`write` after validation (`state.rs:255-303`); copied only in `failure/report.rs::with_plate_batch` | all plate errors after pre-apply checks (validate, post-apply empty, process, export, slicedata) | late `state.report` position; `with_plate_batch` value copying; one write into `SlicedInfo` at the same point |
| `:7141-7180` | warnings move to `sliced_info.warnings` only after `Print::process` returns; strict/critical gate | core `project_slice.rs` + `gcode_emit/orchestration.rs` commit point; CLI `failure/slicing.rs::selected_failure`/`plate_failure` and `slice_plates.rs` warning truncation | all slice/export routes and warnings matrices | `with_slicing_warnings`, `warning_prefix_len` truncation, per-route warning cloning; core hands warnings to `SlicedInfo` at stage boundary |
| `:7273-7275` | plate push after export-G-code/slicedata/time-limit; cache failures have values+warnings and no current plate | `slice_plates.rs::on_complete`, `direct_project.rs::outcome`, `export_3mf` callbacks, `FamilyFailure.completed` | all sliced routes and `--export-slicedata`/`--export-3mf` routes | `FamilyFailure.completed`, `with_plate_batch`/`with_slice_outcome`/`with_stl_reports` merging; one `SlicedInfo::push_plate` point |
| `:7340-8140` | export_3mf action and final writer | `export_3mf.rs`, `export_3mf/{saved,plain,models,stl,assemble}.rs`, `assembly/export_3mf.rs`, `failure/export.rs`, `failure/exit.rs` | export-3mf, assemble, load-assemble-list, export-settings stdout conflict | per-branch `project_export`/report path arguments; one report path from `SlicedInfo` and one writer |

## Fixed order and one-time preparation

A single preparation entry point runs before any action:

1. **Dispatch/admission**: restore `--strict`/flag parsing (`:1389`), validate
   action/transform conflicts; no project opened yet.
2. **Load**: read every positional input once; open the first 3MF once; apply
   its saved configuration; record each input's substitutions immediately into
   `SlicedInfo`; verify selected plate existence/object presence here.  The
   empty-plate witness
   `validation/print-bed-two-plates.3mf --export-settings s.json --slice 1`
   fails here with the loading `-6`/250 message before presets or
   `--export-settings` and writes no `s.json`.
3. **Prepare presets**: read and apply `--load-settings` / `--load-filaments`
   once into the same opened project/model bundle; record preset substitutions
   into `SlicedInfo`.
4. **Compatibility/upward**: evaluate printer/process compatibility once; on
   success store the upward list into `SlicedInfo` and reuse it for every
   later failure/success.
5. **Value check**: run the core project value validation once (`-18`).
6. **Transforms/repetitions**: apply CLI transforms in original order, then
   repetitions checks.
7. **Plate number**: validate the selected plate range (`-2`, plate 0).
8. **Arrange/prepare**: build the once-prepared slice plan/recipe; do not open
   or deserialize the project again; a 1.4-million-triangle input is loaded
   once even for multi-action runs and export-3mf combinations (the precheck
   pass reuses the prepared bundle).
9. **Actions**: `info`, `export-settings`, `export-stl(s)`, `export-3mf`,
   `--min-save`, `--export-slicedata`, and `slice` consume `PreparedInputs`
   and mutate `SlicedInfo`; `slice` drives the core plate pipeline, which
   reports stage, numeric summary, warnings, and plates to `SlicedInfo` at
   `:6562-6912`, `:6926-6932`, `:7141-7180`, and `:7273-7275`.
10. **Report**: success or any failure is written once from `SlicedInfo` and
    `report_path`; no branch builds its own metadata.

## Route migration

- `direct_project.rs` / `direct_project/presets.rs`: drop the route-owned
  open/load/presets/upward/selection ordering and deletion of `repetitions::
  admit_non_bbl`; consume the prepared project and operate only on plate/action
  stages.
- `slice_plates.rs` / `slice_plates/admission.rs`: drop `admission::admit`,
  `plate_vendors` repetition/upward logic and `sample` duplicate preset reads;
  core receives the already-opened project; the CLI only wraps core stage
  results into `SlicedInfo`.
- `export_3mf*.rs` and `export_3mf/saved.rs`, `assemble.rs`, `plain.rs`,
  `models.rs`, `stl.rs`: drop per-route opens, `version_report` plumbing and
  `project_export` report arguments; consume the prepared project/model bytes
  and `SlicedInfo` report path.
- `settings_export.rs`, `export_stl.rs`, `cli_info.rs`,
  `direct_stl/export_settings.rs`: consume `PreparedInputs` rather than
  reopening/reapplying presets; failures write through the same writer.
- `first_3mf.rs` / `dispatch.rs`: keep only loading/admission and action
  orchestration; `Admission` becomes the loading phase of `PreparedInputs`.
- `failure.rs` / `failure/{report,mapping,plate,slicing,slicedata,export,cache,
  time_limit}.rs` and `result_json.rs`: `CliFailure` becomes an error identity
  only; one `SlicedInfo::write` call serializes both success and failure.

Implementation starts on the tip of batch 10b after this design is accepted.
