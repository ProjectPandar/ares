# Web slicing and validation warnings

Status: chain 1 spec. Upstream: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Scope and upstream boundary

Ares-core already produces the slicing and validation warnings that the Native API
(`ProcessedGCode.warnings`) and the CLI carry, but `ares-wasm::SliceOutput` discards
them and the web app has no warning surface. This slice forwards the warnings that
already exist; it adds no warning producer.

Upstream boundary:

- `PrintBase.hpp:61-75` `PrintStateBase::WarningLevel` and `SlicingNotificationType`;
  `PrintBase.hpp:443-481` `SlicingStatus` (`text`, `flags`, `warning_object_id`,
  `warning_step`, `message_type`, `warning_level`).
- `PrintBase.cpp:123-169` `set_status` and `status_update_warnings`.
- `Print.cpp:1972-1985` `Print::validate` warning list (`StringObjectException`
  with `string`, `opt_key`, `object`).
- `PrintObject.cpp:966-986` support necessity; `GCode.cpp:2458-2467` empty layers;
  `GCode.cpp:3039-3056` exclusion-volume toolpath.
- `Plater.cpp:11244-11352` validation warning notifications and clearing;
  `Plater.cpp:13150-13229` slicing warning notifications; `Plater.cpp:13273-13335`
  clearing, deduplication and export dialog; `Plater.cpp:11645,11655`
  `on_slicing_began` from `restart_background_process`.
- `NotificationManager.cpp:2070-2095,3108-3157,3292-3317` notification text,
  activation/deduplication and appending.
- `OrcaSlicer.cpp:7141-7178` CLI warning admission.

## 1. Warnings ares-core produces today

### Validation warnings (`Print::validate` family)

`crates/ares-core/src/print/validate.rs:137-140` (`validate_applied_project`)
returns `Vec<&'static str>`; `project_slice/state.rs:250-281` stores it in
`AppliedPlate.validation_warnings`; `project_slice/perimeters.rs:101,115` and
`project_slice/slicedata/load/build/plate.rs:121` report it through
`SlicerContext::report_validation_warnings` (`slicer_context.rs:290`).

| Core producer | Text | Upstream | Metadata lost in core today |
| --- | --- | --- | --- |
| `print/validate/estimated_tower.rs:23,183` `OBJECT_WARNING` | `Prime tower is too close to others, and collisions may be caused.\n` | `Print.cpp:1714` (warning from `Print.cpp:2258-2265`) | Upstream `StringObjectException` may carry the colliding `ModelInstance`; tower-only warning has no object or option. Core keeps only `&str`. |
| `estimated_tower.rs:28-29,192` `EXCLUSION_WARNING` | `Prime tower is too close to an exclusion area. There may be collisions when printing.\n` | `Print.cpp:1724` | No object/option upstream; only `&str` in core. |
| `estimated_tower.rs:30,195` `WRAPPING_WARNING` | `Prime tower is too close to the clumping detection area. There may be collisions when printing.\n` | `Print.cpp:1727` | No object/option upstream; only `&str` in core. |
| `estimated_tower.rs:31-32,209` `PRINTABLE_ERROR` | `Prime tower is partially outside the printable area, and it cannot be printed.\n` | `Print.cpp:1731-1733` | No object/option upstream; only `&str` in core. |
| `print/validate.rs:148-151,164` `belt_brim_warnings` | `Belt printers support outer and inner brim only. Auto, Mouse ear and Painted brim are printed as Outer brim only, using Brim width.` | `Print.cpp:2188-2190` | Upstream option `brim_type` and `object->model_object()`; core repeats the string per print object and drops both. |
| `print/validate/adaptive_pa.rs:8-11` `NO_MEASUREMENTS` | `Adaptive pressure advance is enabled for one or more extruders, but no measurements have been entered in their Adaptive Pressure Advance model.` | `Print.cpp:2983-2984` | Upstream option `adaptive_pressure_advance_model`; core drops it. |
| `adaptive_pa.rs:12-15` `INVALID_VALUES` | `The Adaptive Pressure Advance model for one or more extruders may contain invalid values.` | `Print.cpp:2988-2989` | Upstream option `adaptive_pressure_advance_model`; core drops it. |

Hard collisions in the same files (`EXCLUSION_HARD` `Print.cpp:1718`,
`WRAPPING_HARD` `1721`, checked `PRINTABLE_ERROR` `1730`) are `Err` results, not
warnings. Upstream validation warnings not yet produced in core are deferred:
belt steep/untilted/gap/leading-brim (`Print.cpp:2179-2201`), leading-edge on a
fixed bed (`2205`), precise wall (`2966`) and other `warn(...)` sites.

### Slicing warnings (`PrintWarning` in `ProcessedGCode.warnings`)

| Core producer | Level / type | Text | Upstream |
| --- | --- | --- | --- |
| `project_slice/support_material/tree/necessity.rs:33-39`; reported `support_material/necessity.rs:67` | `NonCritical` / `NeedSupportOn` | `It seems object {name} has floating regions. Please re-orient the object or enable support generation.` or `... has a floating cantilever. ...` | `PrintObject.cpp:982-986` (`SharpTail`/`Cantilever`; upstream `LargeOverhang` is not produced) |
| `project_slice/gcode_emit/layers/schedule/empty_layers.rs:149-158` | `Critical` / `EmptyGcodeLayers` | `The object has empty layers between {from} and {to} and can’t be printed.\n` per range, then `Object: {name}\nParts of the object at these heights may be too thin or the object may have a faulty mesh.` | `GCode.cpp:2458-2467` |
| `project_slice/gcode_emit/processor/exclusion_volume_result.rs:41-67`; recorded `orchestration_finish.rs:137-139` | `Critical` / `SlicingExclusionVolumeToolpath` | `A G-code move intersects a collision volume for extruder {n}. This may cause a printer collision.` (or without extruder), plus optional `\nThe intersecting move is at G-code line {id}. Its Z position is unknown after homing, so Orca checked it against every height.` | `GCode.cpp:3039-3056` |

`TreeSupportDiagnostic::NotPrecalculatedPlaceableAreas` is a CLI diagnostic log
message, and `PathConflict` is already a separate web notice. `GcodeOverlap` has
no producer in core; precise-seam warnings are explicitly deferred in
`precise_seam` source comments.

## 2. Reachability today

| Channel | Validation warnings | Support necessity | Empty layers | Exclusion volume |
| --- | --- | --- | --- | --- |
| Native API (`ares-core`) | Only through `SlicerContext::with_validation_warning(&str)` callback. `validate_print`/`validate_project_plate` call `validate_loaded_project(...).map(|_| ())` and discard the list. Callback fires at perimeter/loaded-build stage, so an earlier error or cancel loses them. | `ProcessedGCode.warnings` (`project_slice.rs:318,353`); also status callback if enabled. | `ProcessedGCode.warnings` via schedule warnings and `output.warnings`. | `ProcessedGCode.warnings` via `record_export_warning` and `prepend_pending_export_warnings`. |
| CLI | Logged `got warnings: <text>` through the validation callback (`direct_project.rs:210-215`, `slice_plates/options.rs:114-120`); not in `result.json.warnings`. Native does the same (`OrcaSlicer.cpp:7012,7045`). | `result.json.warnings` as `slicing_warning_non_critical` and `sliced_plates[].warning_message`; `--strict` exits non-zero. | Logged `plate N: found slicing warnings: ..., no_check=...`; `warning_message`; rejects export unless `--no-check`. | Logged as critical slicing warning and `warning_message`; does not reject export (`rejects_cli_export` rejects only empty layers/overlap). |
| ares-wasm | No entry wires the validation callback; dropped. | `SliceOutput::from_processed` (`moves/processed.rs:33-40`) drops `output.warnings`. | Same. | Same. |
| Web app | No field or UI; `SliceResult` has only `gcode`, `toolpaths`, `pathConflict`. | No field or UI. | No field or UI. | No field or UI. |

`status.rs` uses `set_status_callback` (`include_warning_statuses = false`), so
warning statuses never reach `onStatus`; `status.rs` is unchanged in chain 1.

## 3. Desktop behavior

- **Validation warnings** (`Plater.cpp:11244-11352`): `ValidateWarning` at
  `WarningNotificationLevel`, text `"WARNING:\n" + text` (`11338-11342`). The
  notification type is in `m_multiple_types` (`NotificationManager.hpp:1090-1100`);
  same normalized text (all whitespace removed by `compare_text`,
  `NotificationManager.cpp:1075-1084`) updates the existing notification, different
  text stacks. `process_validation_warnings` closes the old `ValidateWarning` set
  before re-adding (`11346-11353`), so a setting/model/plate revalidation replaces
  it; an empty list or project reset closes it. The optional link
  `Jump to [object] (opt_key)` selects the object/instance and/or jumps to the
  option (`11249-11342`); validation warnings do not block slicing or export.
- **Support necessity**: `on_slicing_update` pushes `SlicingWarning` at
  `WarningNotificationLevel` (`Plater.cpp:13219-13223`) with text
  `"Warning:\n" + message` (`NotificationManager.cpp:2086`) and, when the warning
  resolves to a model object, link `Jump to [name]` (`2072-2085`). It is deduplicated
  in `Plater::priv::add_warning` by `message_id`/message (`13284-13296`) and shown
  in `warnings_dialog` on export (`13254-13257`); it does not block the GUI.
- **Empty layers**: `Critical` print-step warning with `SlicingEmptyGcodeLayers`;
  desktop raises the notification level to `SeriousWarningNotificationLevel`
  (`13220-13222`). Text is still `"Warning:\n" + message`; print-step warning has
  no object link. Cleared at next slice start; shown in the export dialog; GUI does
  not block, CLI rejects export unless `--no-check`.
- **Exclusion volume**: `Critical` print-step warning with
  `SlicingExclusionVolumeToolpath`; not in the serious list at `13220-13222`, so its
  notification level is `WarningNotificationLevel`. No object link; cleared at next
  slice; shown in the export dialog; neither GUI nor CLI export rejects it.
- **Notification duplicate rule**: `push_notification_data` calls
  `activate_existing` (`NotificationManager.cpp:3108-3145,3292-3317`). For
  `SlicingWarning`, notifications are merged by `sub_msg_id` (the warning message
  type) only; matching type rotates to the back and appends `ori_text` with a
  newline (`PopNotification::append`, `1065-1073`; call at `3132-3136`), while a
  different message type creates another notification. Validation warnings use
  `m_multiple_types` and merge only when `compare_text` matches after whitespace
  removal. Precise-seam is replaced rather than appended (`3133`).
- **Changed setting/model**: `actualize_slicing_warnings` (`13298-13308`) marks
  slicing warnings gray and removes only warnings of released objects; it does not
  clear them. `on_slicing_began` (`13273-13276`, called from `11645,11655`) clears
  all slicing warnings when the next slice starts.
- **Several plates**: `on_slicing_began` runs at each plate start in `Slice all`
  (`11645,11655`), so the desktop clears the previous plate's slicing warnings when
  the next plate begins; validation warnings are re-evaluated for the current plate
  and replace the old set. The desktop notification center is not keyed by plate.
- **Cancellation**: a cancelled job posts the cancel event (`Plater.cpp:13418-13420`)
  and does not clear warnings that were already shown; the next slice start clears
  them. A replaced/cancelled slice never attaches warnings to another plate.

## 4. Chain 1 design

**One final channel.** `SliceOutput` serializes warnings; `SliceResult.warnings`
carries them to the app. `status.rs` and `SlicingStatus` are unchanged. The desktop
program shows slicing warnings while slicing; Ares shows them when the slice ends.

**Core data.** `ProcessedGCode` and `StreamedGCode` gain
`validation_warnings: Vec<String>` beside `warnings: Vec<PrintWarning>`.
`SlicerContext::report_validation_warnings` records each reported string in the
context in addition to invoking the existing callback; the CLI callback and its
`got warnings:` order are unchanged. `finish_to_sink` moves the context's
validation warnings into `StreamedGCode` with `std::mem::take`, and each plate
start discards any leftover validation warnings, so one `&mut SlicerContext` used
across plates never carries plate 1's warnings into plate 2. `StreamedGCode::into_processed`
carries them into `ProcessedGCode`; resident replacement/reuse copies them with
`warnings`. This covers every slice entry point (wasm `lib.rs`, `direct_project`,
`plater`, `profiles`, and core `resident.rs`) without per-entry callbacks.
`SlicerContext::report_validation_warnings` reports once per slice; the loaded
slicedata build path no longer reports the same validation list a second time, as
Native logs `got warnings:` once per validation (`OrcaSlicer.cpp:7012,7045`).

**WASM/TS shape.** `SliceOutput` exposes a `warnings` JSON getter; wasm only
serializes core records (validation first, then slicing):

```ts
type SlicingWarning =
  | { kind: "validation"; message: string }
  | {
      kind: "slicing";
      level: "non_critical" | "critical";
      messageType: "default" | "needSupportOn" | "emptyGcodeLayers" | "gcodeOverlap" | "exclusionVolumeToolpath";
      message: string;
    };
```

`SliceResult` gains `warnings: SlicingWarning[]`; `workerViewer.processedResult`
parses it before `output.free()`. No `objectName`/`optionKey` in chain 1.

**Web display.** `SliceWarnings` in the existing `.notifications` region uses the
`LoadWarning` style. Validation notifications are deduplicated by
whitespace-stripped text and rendered as `"WARNING:\n" + text`; old validation
notifications are replaced with each result. Slicing warnings are grouped by
`messageType` into one notification per type, appending each message with a newline
after `"Warning:\n"`, matching `activate_existing`/`append`; `emptyGcodeLayers` is
rendered at the serious level (distinct warning styling), others at warning level.
Each notice has the `LoadWarning` close button; closing hides that notice for this
slice result and a new slice result shows its warnings again. The notification
region keeps `pointer-events: none`: clicks beside/behind notice text reach the
viewer or control below, and only the close button takes clicks.

**Plates, invalidation, cancellation.** Warnings belong to the `SliceResult` of
their plate and are shown for the current plate. Switching plates restores that
plate's warnings; `Slice all` gives each plate its own result warnings. Starting a
slice clears the target plate's previous warnings. A cancelled/superseded slice
drops its in-flight warnings and does not remove warnings belonging to a valid
result on another plate. Changing a setting/model drops the plate's result and its
warnings (`invalidatedSlices`): this is a difference from desktop, where
`actualize_slicing_warnings` grays warnings and removes only deleted-object
warnings until the next slice clears them. `Slice all` also differs: desktop clears
the previous plate's warnings at the next plate start, while the web keeps each
plate's result warnings and shows the current plate's.

## 5. Deferred

- Chain 2: `Jump to [object] (option)` links using object identity and `opt_key`;
  validation warnings shown next to a validation error when validation itself fails
  (design before implementation; do not reorder `validate_applied_project` checks,
  W29 is changing them).
- New warning producers; the export `warnings_dialog`; validation without slicing;
  live warning statuses through `onStatus`; grayed-but-retained warnings on
  invalidation.

## 6. Tests

- RED WASM test (`crates/ares-wasm/tests/slicing_warnings.rs`): public exported
  slice entry returns warnings for `ordered-slicing-warnings/cantilever-with-gap.3mf`
  (support + empty layers) and `belt-brim-fallback/auto-brim-on-first-plate.3mf`
  (validation warning), compared with live Native text in both official and seeded
  lanes.
- RED Playwright spec (`web/e2e/slicingWarnings.spec.ts`): complete list equality
  for the cantilever and belt-brim projects against live Native text in both lanes,
  exact text and serious level, close button and click-through, two plates with
  different warnings, a new slice that replaces them, a file-replaced and a
  process-edit held slice that leave no warnings or result, plus light/dark desktop
  and 320 px checks. Native expected text comes through `web/e2e/oracleEnv.ts`.
- Slicedata load validation warning test: Native and Ares log `got warnings:` once
  for a loaded cache.
