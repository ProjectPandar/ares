# Web live validation

Status: implemented live `ValidateError` / `ValidateWarning` notices and the bed/filament
parameter text path. Upstream: OrcaSlicer 2.5.5 `Print::validate`, `Plater.cpp`.

## 1. Upstream boundary

- `Plater::priv::update_background_process` (`Plater.cpp:11525-11560`) validates the
  print before slicing and calls `push_validate_error_notification` or
  `process_validation_warnings`; a successful validation closes `ValidateError` and
  re-adds the warning list (`Plater.cpp:11385-11391`). The print is empty case closes
  `ValidateWarning` without an error (`Plater.cpp:11281-11284`).
- `Plater::validate_current_plate` (`Plater.cpp:22975-23012`) repeats the same rules
  when the plate/scene changes. The same validation error and warning envelope is used:
  `Error:\n<message>` with `Jump to [object] (option_key)` and `WARNING:\n<message>` with
  the process-scoped jump (`NotificationManager.cpp:1932-2032`,
  `Plater.cpp:11347-11381`). `ValidateError` replaces the previous error; distinct
  `ValidateWarning` texts stack by whitespace-normalized text
  (`NotificationManager.cpp:3294-3328`, `NotificationManager.hpp:1088-1100`).
- Bed/filament mismatch is created as a type + raw message with
  `params = [plate, bed, filament]` (`Print.cpp:2848-2870`). The command line keeps the
  raw message. The window rewrites it in `Plater::post_process_string_object_exception`
  (`Plater.cpp:23855-23900`):
  - error (BBL): `Plate %d: %s is not suggested for use printing filament %s (%s). If you still want to do this print job, please set this filament's bed temperature to a number that is not zero.\n`
  - warning (non-BBL): `Plate %1%: filament %2% (%3%) has a bed temperature of 0 on the %4%. Filament presets use 0 for plates that do not suit the filament; if you did not set it on purpose, choose another plate.\n`
  where `%3%` is the filament preset display name (explicit alias, else the name before
  ` @`) and `%4%` is the `curr_bed_type` option label from the definitions
  (`PrintConfig.cpp:1484-1495`: Smooth Cool Plate, Smooth High Temp Plate, Cool Plate
  (SuperTack), ...). The error text keeps the raw `params[1]` bed value.

## 2. Same validation function as slicing

`crates/ares-core/src/project_slice` now exposes a validation-only entry through the
same preparation functions the slice uses. `state::validation` factors the common plate
preparation into one function returning `AppliedPlate`; slicing calls
`AppliedPlate::prepare` afterwards, live validation stops before geometry planning and
returns the `AppliedPlate.validation_warnings()`. `state::entry` and
`profile_entry` factor their plate preparation the same way, so both project sessions
and selected-profile requests validate through the same load/apply/validate rules as
their slice entries, including `apply_plate`'s gate, config apply, and
`validate_applied_project`.

The bed/filament parameters are carried beside the raw message:

- `BedFilamentMismatch { plate, bed, filament, warning }` is optional on `ValidationWarning`
  and in `ValidationData`: `ProjectBedType::DefaultPlate` is a `Generic` error with no
  bed/filament parameters, so the browser keeps its raw message;
- `SliceFailure` serializes the same field for slice failures;
- `ValidationWarning.message` and `SliceError`'s CLI display stay the raw core text; only
  the browser formats the window text from the parameters.

## 3. Browser scheduler and notices

`web/app/src/state/liveValidation.ts` runs the validation request after the latest
relevant app change. Its rules:

- the input signature is the relevant state references (`file`, `scene`, `plater`,
  `currentPlate`, `presetSelection`, `processDraft`, `filamentDrafts`, `printerDraft`,
  `overrides`) and the preference "Remove mixed temperature restriction"; unrelated state
  changes do not start a new validation, and an unchanged signature does not resolve the
  project again. The window reads that preference in the next check
  (`Plater.cpp:11466, 22973`) and starts none when it changes (`Preferences.cpp:1201-1235`):
  "Slice plate" stays disabled there until something else is edited. The page checks at once;
- a short delay (200 ms) after the last change collapses edit bursts; only the newest
  signature is sent, and a response whose signature is no longer current is dropped;
- it waits while a slice runs, while an STL/STEP session is opening/loading, while
  preset selection is pending, and while any other worker call is pending (the worker
  client exposes idle notification; when the worker becomes idle the scheduler starts
  the full 200 ms delay again instead of sending at once, so a move followed by a scene
  read is not cut in between);
- one `validationInputs(state)` list defines both the scheduler signature and the
  stale-response comparison; further state inputs belong in that one list;
- the stored result carries its 0-based `plate`; it is shown and blocks Slice plate
  only while that plate is current, so switching to another plate makes its own Slice
  plate available at once without waiting for the new check;
- an empty plate (no objects, or no instance on the current plate) cancels the timer,
  ignores results, and shows nothing (`Plater.cpp:11284`);
- the same validation function is chosen as the slice route: project session validation
  with project/current overrides, or selected-profile validation with the same profile
  request and overrides as the slice; plain STL without a session uses the STL
  validation path.

The result is stored by one helper, `liveValidationFromSlice`, used for both a slice
result and a slice failure; a successful slice with no validation records clears it, and
a non-validation slice failure leaves it unchanged. The stored entry has no id: dismissal
is keyed by the result object itself (`dismissed.live === live`), so a closed notice is
shown again after a clean result and a new failure. `web/app/src/notifications/liveValidation.tsx` publishes `ValidateError`
(single, replace) and `ValidateWarning` (stack by normalized text) with the existing
`slice-warning` test id, `data-kind="validation"` for warnings, `data-kind="error"` for
errors, the existing jump links, and close behavior keyed to the result id. A successful
slice result replaces the validation warning set from its own validation records; a
validation slice failure publishes its validation error and warnings through the same
source, so the slice-error card is not duplicated. A non-validation slice error remains
a separate `SlicingError` card and keeps the current validation warnings visible.

While the current plate has a validation error, "Slice plate" is disabled and the slice
action refuses to run, matching `PartPlate::can_slice()` (`PartPlate.hpp:630`) through
`update_apply_result_invalid(true)` and `MainFrame::get_enable_slice_status`
(`MainFrame.cpp:2528-2583`). "Slice all" is not disabled by validation errors, as in
the original. The button becomes enabled again when a later check for the fixed setting
returns a valid result.

## 4. Cost on the imported-project route

The earlier check timing used `PlaterSession::load(bytes)`, which re-opens the 3MF
archive on every call. Browser projects are opened with
`import_three_mf_with_catalog` -> `PlaterSession::from_import_with_presets`, keeping the
parsed `Project` as `SessionInput::Model` / `ProjectInput::ImportedThreeMf`. Measured on
the same two projects (five calls after one warm-up, release native and browser worker
build, default overrides):

| Project | Native median | Browser worker median | Browser move queued behind a check |
| --- | --- | --- | --- |
| 100 objects (`/tmp/735-many.3mf`) | 12.68 ms (12.53-13.42) | 30.31 ms (28.71-33.91) | 29.67 ms (move alone 2.44 ms) |
| ~1.17M triangles (`/tmp/735-dense.3mf`) | 38.34 ms (38.19-39.31) | 120.05 ms (118.75-128.35) | 130.06 ms (move alone 18.58 ms) |

The worker is one serial queue, so a move arriving during a check waits for the check to
finish (plus the move itself): the dense project blocks a move for about 130 ms. The
browser dense check is above the 100 ms target: it is about 3.1x the native 38 ms, with
the rest coming from wasm execution plus the tiny request/response JSON. Each check
still runs the slice's shared preparation: `with_edited_profile_source` takes the cached
`ImportedThreeMf` without re-reading the 3MF, `copy_for_slice` clones model/object/plate
metadata, typed settings and shallow documents (mesh geometry is shared through `Arc`,
so the 1.17M triangles are not copied), `opened.apply` re-applies the project preset
selection and overrides, `resolve_bounded_project_config` resolves the typed config, and
`validate_applied_project` runs `Print::validate`. No project XML parsing or new
project resolve is done when the signature is unchanged.

Window-only placement notices (partly outside objects, extruder printable areas, IDEX/IQEX reserved zones and the prime-tower boundary warning) are described in [web-placement-notices.md](web-placement-notices.md).

## 5. Verification

- Core/WASM validation tests compare the live validation result against the slice
  validation result for the same project/profile and assert the raw CLI text plus the
  structured bed/filament parameters, including no bed/filament parameters on a
  `Default Plate` error.
- Scheduler unit tests pin debounce/latest-signature/busy-wait-with-full-idle-delay/
  empty-plate/no-repeat behavior; the window text tests cover error raw value vs warning
  option label.
- Playwright covers live validation before Slice, the disabled "Slice plate" button
  while an error is present and enabled after the fix, "Slice all" staying available,
  empty plate silence, the non-BBL warning label, the `Default Plate` raw message, and
  the bed/filament error window text; existing `slicingWarnings` and
  `slicingWarningLinks` specs remain the regression channel.
