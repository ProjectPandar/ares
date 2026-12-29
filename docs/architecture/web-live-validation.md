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
  ` @`).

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

- `BedFilamentMismatch { plate, bed, filament, warning }` on `ValidationWarning` and in
  `ValidationData` for the validation error;
- `SliceFailure` serializes the same field for slice failures;
- `ValidationWarning.message` and `SliceError`'s CLI display stay the raw core text; only
  the browser formats the window text from the parameters.

## 3. Browser scheduler and notices

`web/app/src/state/liveValidation.ts` runs the validation request after the latest
relevant app change. Its rules:

- the input signature is the relevant state references (`file`, `scene`, `plater`,
  `currentPlate`, `presetSelection`, `processDraft`, `overrides`); unrelated state
  changes do not start a new validation, and an unchanged signature does not resolve the
  project again;
- a short delay (200 ms) after the last change collapses edit bursts; only the newest
  signature is sent, and a response whose signature is no longer current is dropped;
- it waits while a slice runs, while an STL/STEP session is opening/loading, while
  preset selection is pending, and while any other worker call is pending (the worker
  client exposes idle notification; the scheduler sends only when idle and retries on
  the idle event);
- an empty plate (no objects, or no instance on the current plate) cancels the timer,
  ignores results, and shows nothing (`Plater.cpp:11284`);
- the same validation function is chosen as the slice route: project session validation
  with project/current overrides, or selected-profile validation with the same profile
  request and overrides as the slice; plain STL without a session uses the STL
  validation path.

The result is stored with an incrementing result id. `web/app/src/notifications/validation.tsx`
publishes `ValidateError` (single, replace) and `ValidateWarning` (stack by normalized
text) with the existing `slice-warning` test id, `data-kind="validation"` for warnings,
`data-kind="error"` for errors, the existing jump links, and close behavior keyed to the
result id. A successful slice result replaces the validation warning set from its own
validation records; a validation slice failure publishes its validation error and
warnings through the same source, so the slice-error card is not duplicated. A
non-validation slice error remains a separate `SlicingError` card and keeps the current
validation warnings visible.

## 4. Verification

- Core/WASM validation tests compare the live validation result against the slice
  validation result for the same project/profile and assert the raw CLI text plus the
  structured bed/filament parameters.
- Scheduler unit tests pin debounce/latest-signature/busy-wait/empty-plate/no-repeat
  behavior.
- Playwright covers live validation before Slice, clearing after a valid edit, empty
  plate silence, and the bed/filament window text; existing `slicingWarnings` and
  `slicingWarningLinks` specs remain the regression channel.
