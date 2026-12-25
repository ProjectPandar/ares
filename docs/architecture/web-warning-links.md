# Web warning links and validation-failure warnings

Status: chain 2 design, no production code. Upstream: OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Chain 1 is
`docs/architecture/web-slicing-warnings.md`.

## 1. Upstream boundary

### Validation records (`StringObjectException`)

`PrintBase.hpp:37-45`:

```cpp
struct StringObjectException {
    std::string string;
    ObjectBase const *object = nullptr; // ModelObject, ModelInstance, or PrintObjectBase
    std::string opt_key;
    StringExceptionType type = STRING_EXCEPT_NOT_DEFINED;
    bool is_warning = false;
    std::vector<std::string> params;
};
```

- `Print::validate` (`Print.cpp:1972-1985`) has `warn(msg, opt_key, object)`
  and `add_warning`: warnings are pushed immediately into the caller's
  `std::vector<StringObjectException> *warnings` with `is_warning = true`.
  Errors are returned as the first `StringObjectException` and stop validation;
  warnings added before that return stay in the vector. `validate` returns the
  first error, never both an error and a later warning.
- Metadata producers in `Print::validate`:
  - belt brim warnings `2179-2210`: `ModelObject*` + `brim_width`/`brim_type`/
    `brim_object_gap`, or `leading_brim_length` alone; fixed-bed leading-edge
    warning `2208`: `ModelObject*` + `brim_type`;
  - gradient warning `2222`: `enable_mixed_color_sublayer` only;
  - layered clearance warning `1635-1649`: first colliding `ModelInstance*`,
    no option (message may list several names; later tower lines `1714,1724,
    1727,1739` append text without changing that object);
  - belt purge warnings `2282,2296`: `enable_belt_purge_tower` only;
  - prime tower warnings `2315,2321,2463`: `precise_z_height`,
    `enable_prime_tower`, `nozzle_diameter`; support-pattern warnings
    `2629,2633,2647,2650`: `support_base_pattern`; support-enforcer warning
    `2661`: `ModelObject*` only; precise wall `2968`: `precise_outer_wall`;
    adaptive pressure advance `2983,2988`: `adaptive_pressure_advance_model`;
    motion warnings `2817-2999`: jerk/acceleration/junction option keys;
  - errors with links: IMEX mixed/unrouted `2065,2138` (`m_objects.front()`);
    clumping/spiral `2245,2330,2337,2345` (`enable_wrapping_detection`,
    `spiral_mode`); height `2407-2420` (`ModelObject*`); wipe tower filament
    `2450` (`wipe_tower_filament`); prime tower multi-object `2500,2513,2515,
    2523` (`ModelObject*` + `initial_layer_print_height`/`raft_layers`, or none);
    organic support diameter `2639-2643` (`ModelObject*` +
    `tree_support_tip_diameter`/`tree_support_branch_diameter_organic`);
    layer/line/bridge widths `2682-2716` (`ModelObject*` + the corresponding
    key); G92 `2752-2776` (`before_layer_change_gcode`/`layer_change_gcode`);
    flow ratio `2008` (`filament_flow_ratio`); bed mismatch `2798-2806` (no
    object/key; `type = STRING_EXCEPT_FILAMENT_NOT_MATCH_BED_TYPE` and
    `params = [plate, bed, filament]`).
- Other `StringObjectException` producers:
  - sequential clearance `Print.cpp:895-1213`: first offender is a
    `ModelInstance*`; a second exclusion clears the object (`969`), a second
    too-tall clears it (`1204`), while additional "too close to others" keeps
    the first (`986-989`); no option;
  - layered wrapping/exclusion `Print.cpp:1620-1632`: `ModelInstance*`, no
    option;
  - compacted wipe tower `Print.cpp:1431-1486`: first offender
    `ModelInstance*`, second clears it (`1468`); no option;
  - `check_multi_filament_valid` (`1840-1949`) sets no object/key.
- `Plater::post_process_string_object_exception` (`Plater.cpp:23781-23814`)
  rewrites the bed-mismatch error text from `params` using the filament preset
  name; it does not add a link.

### Slicing warning records (`Warning` / `SlicingStatus`)

- `PrintStateBase::Warning` (`PrintBase.hpp:87-101`) stores `level`, `current`,
  `message`, `message_id`; `SlicingStatus` (`443-481`) adds
  `warning_object_id`, `warning_step`, `message_type`, `warning_level`.
- `PrintBase::status_update_warnings` (`PrintBase.cpp:131-169`) constructs a
  `SlicingStatus` from the `Print` for print-step warnings and from the
  `PrintObjectBase` for print-object-step warnings. `warning_object_id` is the
  `Print`/`PrintObject` `ObjectBase::id()` (a `PrintObject` id is its own id,
  not the `ModelObject` id). `Plater` resolves the print-object id through
  `m_fff_print->get_object(object_id)` to `PrintObject::model_object()`
  (`Plater.cpp:13203-13208`).
- `active_step_add_warning` (`PrintBase.hpp:305-331,599-606,678-683`) dedups
  by `message_id` when nonzero, else by message; only a new/changed warning
  calls `status_update_warnings`. `Plater` processes only `warning.current`
  (`Plater.cpp:13217-13225`).
- Producers: support necessity `PrintObject.cpp:966-986` (object step →
  `warning_object_id` is the print object, linkable to its `ModelObject`);
  empty layers `GCode.cpp:2458-2467` (print step → print id, `model_object =
  nullptr`, no link); exclusion-volume toolpath `GCode.cpp:3039-3056` (print
  step, no link); precise seam `GCode.cpp:4499-4503` (print step, no link).
  `SlicingReplaceInitEmptyLayers` has only a commented producer
  (`PrintObjectSlice.cpp:934`); `SlicingGcodeOverlap` has no producer in this
  source tree. `SlicingDefaultNotification` is not a warning.

### Plater and NotificationManager behavior

- **Validation warning** (`Plater.cpp:11244-11353`): notification type
  `ValidateWarning`, level `WarningNotificationLevel`, text
  `"WARNING:\n" + warning.string`. Link text is `"Jump to"`, plus
  `" [name]"` for `mo`/`mi`, plus `" (opt_key)"` when non-empty (`11315-11318`).
  Clicking selects the `ModelInstance` when `object` is one (fallback to its
  `ModelObject`), otherwise the `ModelObject`, selects Prepare; with an option
  it switches the params panel to the object when the object exists and calls
  `jump_to_option(opt, Preset::TYPE_PRINT, L"")` (`11308-11312`). Warning links
  always use `TYPE_PRINT` (unlike error links). The callback returns false, so
  clicking the link does not close the notice.
  `process_validation_warnings` (`11346-11353`) closes all existing
  `ValidateWarning` first and then adds the new non-empty list; `process_
  validation_warning({})` closes the type when the print becomes empty
  (`11541-11542`). `ValidateWarning` is in `m_multiple_types` (stacks distinct
  normalized texts; same text updates existing) and is hidden while preview is
  shown (`NotificationManager.cpp:3342-3343`).
- **Validation error** (`NotificationManager.cpp:1928-2028`): type
  `ValidateError`, level `ErrorNotificationLevel`, text
  `"Error:\n" + error.string`; link text has the same `Jump to [name]
  (opt_key)` shape (`2022-2025`). Its click resolves the option type by
  `resolve_validation_option_type` (`148-160`: printer key → `TYPE_PRINTER`,
  filament key → `TYPE_FILAMENT`, else `TYPE_PRINT`), switches to the object
  first only for a print option with an object (`2011-2012`), and jumps to the
  option; without an option it selects Prepare (`2016-2018`). Clicking does
  not close it. `Plater` pushes it on failure (`11519,22931`) and closes it on
  successful validation (`11502,22919`); a new error replaces the existing
  `ValidateError` in place through `activate_existing`/`update` (same type,
  not multi-text). Duration is `0`, so there is no auto-fade; only the close
  button, a successful validation, or replacement closes it.
- **Validation failure keeps warnings**: `Plater` calls
  `process_validation_warnings(warnings)` on the error branch as well as the
  success branch (`Plater.cpp:11519-11521,22931-22932`). Therefore warnings
  added before `Print::validate` returned its first error remain visible next
  to `ValidateError`; old `ValidateWarning` notices are replaced by the new
  list (which may be empty). `ValidateError` and `ValidateWarning` are
  independent notices. CLI does not print validation warnings on error: it
  prints `got warnings:` only in the success branch (`OrcaSlicer.cpp:7010-7045`)
  and exits on error; chain 2 keeps that CLI behavior.
- **Slicing warning** (`Plater.cpp:13150-13229`): `SlicingWarning` at
  `WarningNotificationLevel`, or `SeriousWarningNotificationLevel` for
  `SlicingReplaceInitEmptyLayers`/`SlicingEmptyGcodeLayers`; text
  `"Warning:\n" + message`; link is `"Jump to [object]"` only when
  `model_object != nullptr` (print-object warnings), no option key
  (`NotificationManager.cpp:2070-2096`). Click selects Prepare and the object,
  not an instance; returns false, so it does not close. Dedup is by
  `sub_msg_id` (message type): matching type rotates to back and appends the
  new text (`NotificationManager.cpp:3132-3136,1065-1073`); precise seam
  replaces; distinct types stack. Duration 0 (no auto-fade). Closed at next
  slice start by `on_slicing_began` → `clear_warnings` (`Plater.cpp:13273-13276,
  13320-13324`); config/model invalidation grays all slicing warnings and
  closes those whose `object_id` is no longer in `print.print_object_ids() +
  print.id()` (`13298-13309`, `NotificationManager.cpp:2281-2288`); close
  button also closes one.
- **Slicing error** (`NotificationManager.cpp:2030-2069`): `SlicingError` at
  `ErrorNotificationLevel`, text `"Error:\n" + text`; link `"Jump to [a, b]"`,
  selecting all listed objects on Prepare; no option. Callers: path conflict
  `GLCanvas3D.cpp:12694` and process completion `Plater.cpp:13403`; closed at
  next slice start, on state clear (`close_slicing_error_notification`), or
  close button; grayed on successful validation (`set_all_slicing_errors_gray`).
- Both `ValidateError`/`ValidateWarning` and `SlicingWarning`/`SlicingError`
  have the standard close button (`NotificationManager.cpp:861-905`) and
  `duration = 0` (no timer dismissal, `1092-1140`). `ValidateWarning` is hidden
  in preview; slicing warnings remain.

Source leaves no unresolved behavioral doubt for these rules; chain 1 already
measured the Native CLI warning text/exit for the belt-brim and cantilever
fixtures, and `OrcaSlicer.cpp:7010-7045` confirms the CLI's error branch omits
warning logging while `Plater.cpp:11521,22932` keeps GUI warnings on failure.

## 2. Inventory: Native messages carrying object/setting and Ares knowledge

Ares object identity available at these sites: `ProjectObject::id()` (same as
`SceneObject.id`, `crates/ares-core/src/project/domain/object.rs:96`) and
`ProjectInstance::instance_id()` (second component of `SceneInstance.id`,
`crates/ares-core/src/project/domain/instance.rs:88`,
`crates/ares-wasm/src/scene.rs:306-313`). Resolved objects carry
`source_object_index` and `print_objects[].instance_indices`
(`crates/ares-core/src/project/effective_config/types.rs`; used throughout
`print/validate`).

### Validation warnings

| Native message/producer | Native metadata | Ares producer | Ares knows object + setting? |
| --- | --- | --- | --- |
| Belt brim steep/tilt/fallback/gap/fixed-bed (`Print.cpp:2179-2210`; fallback `2188`) | `ModelObject*` + `brim_width`/`brim_type`/`brim_object_gap` | Only fallback text at `crates/ares-core/src/print/validate.rs:143-165` (`belt_brim_warnings`) | **Yes both**, but returns `&'static str`: loop has `resolved.objects` (`155-156`), `source_object_index`, `brim_type`; other belt warnings not ported |
| Leading brim multiple objects (`Print.cpp:2198-2201`) | `leading_brim_length`, no object | not produced | yes key (`print/validate.rs:143-165` has config) |
| Gradient mixed sublayer (`Print.cpp:2222`) | `enable_mixed_color_sublayer`, no object | not produced | yes key |
| Layered clearance object collision (`Print.cpp:1635-1649`) | first `ModelInstance*`, no option | not produced; Ares only tower-vs-object `estimated_tower.rs:150-183` | Ares has object/instance hulls at `estimated_tower.rs:150-163`, but no object-collision producer |
| Tower clearance warnings (`Print.cpp:1714,1724,1727,1739`) | no object unless object collision already set; no option | `print/validate/estimated_tower.rs:177-214` (`OBJECT_WARNING` `23`, pushes `182-209`) | no object upstream unless prior collision; Ares returns strings only |
| Belt purge warnings (`Print.cpp:2282,2296`) | `enable_belt_purge_tower`, no object | not produced | yes key |
| Prime tower warnings (`Print.cpp:2315,2321,2463`) | `precise_z_height`/`enable_prime_tower`/`nozzle_diameter`, no object | not produced | yes keys |
| Support base pattern warnings (`Print.cpp:2629,2633,2647,2650`) | `support_base_pattern`, no object | not produced | yes key |
| Support enforcers without support (`Print.cpp:2661`) | `ModelObject*`, no option | not produced | yes object |
| Precise wall (`Print.cpp:2968`) | `precise_outer_wall`, no object | not produced | yes key |
| Adaptive pressure advance (`Print.cpp:2983,2988`) | `adaptive_pressure_advance_model`, no object | `print/validate/adaptive_pa.rs:17-52` | **Yes key**, returns `Option<&'static str>` |
| Motion jerk/accel/junction (`Print.cpp:2849-2939`) | jerk/accel/junction key, no object | not produced | yes keys |
| Multi-filament (`Print.cpp:1900,1938`) and shrinkage (`3002`) | none | mixed-temp check returns error/warning text without metadata; shrinkage not produced | no link metadata upstream |

### Validation errors

| Native message/producer | Native metadata | Ares producer | Ares knows object + setting? |
| --- | --- | --- | --- |
| Flow ratio `Print.cpp:2005-2009` | `filament_flow_ratio`, no object | option validation `options/validation/flow.rs:48-57` (not `validate_applied_project`) | yes key; different error path/text |
| IMEX mixed / primary unrouted `Print.cpp:2060-2066,2123-2139` | first `ModelObject*`, no option | `print/validate/imex.rs:34-41,67-79` via `validate.rs:121-128` | **Yes object** (`imex.rs:22-28` has first resolved object) and no key upstream; helper returns only `String` |
| Clumping by-object / spiral copies / spiral material `Print.cpp:2245,2330,2337,2345` | `enable_wrapping_detection` or `spiral_mode`, no object | `sequential_clearance.rs:79-90`, `validate.rs:187-221` | **Yes key**, returns generic error |
| Build-volume height `Print.cpp:2407-2420` | `ModelObject*`, no option | `project_slice/print_height.rs:95-110,133-152` | **Yes object** (`source_object_index`/`ProjectObject`), returns formatted text only |
| Wipe tower mixed filament `Print.cpp:2450` | `wipe_tower_filament`, no object | `print/validate/mixed_tower_filament.rs:23-45` | **Yes key**, returns generic error |
| Prime tower multi-object layer/raft/variable height `Print.cpp:2500,2513,2515,2523,2555` | `ModelObject*` + `initial_layer_print_height`/`raft_layers`, or object only | not produced | yes object/keys available from resolved objects when ported |
| Organic support diameters `Print.cpp:2639-2643` | `ModelObject*` + `tree_support_tip_diameter`/`tree_support_branch_diameter_organic` | `print/validate/extrusion_width.rs:197-238`, called from `applied` `35-40` | **Yes object** in `applied` loop, **yes key** per branch; helper receives only `&ObjectOptions` and returns `InvalidInput` |
| Layer height / line widths / bridge width `Print.cpp:2682-2716` | `ModelObject*` + `initial_layer_print_height`/`layer_height`/`line_width`/`support_line_width`/region keys/`bridge_line_width` | `extrusion_width.rs:116-190,240-270,44-52`, called from `applied` `35-40` | **Yes object** in `applied`, **yes key** per branch; loses both |
| G92 E0 `Print.cpp:2752-2776` | `before_layer_change_gcode`/`layer_change_gcode`, no object | `validate.rs:262-306` | **Yes key** per branch; returns `InvalidInput` |
| Bed mismatch `Print.cpp:2798-2806` | no object/key; `type` + `params=[plate,bed,filament]` | `bed_filament.rs:35-43` | knows plate/bed/filament and `PrintValidationKind::FilamentNotMatchBedType`; no link; GUI rewrites text from params |
| Sequential clearance `Print.cpp:961-990,1198-1208` | first `ModelInstance*`/`ModelObject*`, no option | `sequential_clearance.rs:123-195` | **Yes object name** (`Instance` `16-22` keeps `&ProjectObject`, not instance index); loses id/instance; multi-offender object-clearing rules apply |
| Layered exclusion/wrapping `Print.cpp:1620-1632` | `ModelInstance*`, no option | `layered_exclusion.rs:71-100,135-173`; `layered_wrapping.rs:32-50` | **Yes object + instance** in loops; error carries only message |
| Compacted tower clearance `Print.cpp:1465-1468` | first `ModelInstance*`, no option | `compacted_tower.rs:58-82` | **Yes object + instance index** in loop; error carries only message |
| Layered tower hard exclusion/wrapping/printable `Print.cpp:1718,1721,1737` | no object/key | `estimated_tower.rs:185-203` | no link metadata upstream |
| Slicing path conflict `GLCanvas3D.cpp:12694` | `ModelObject*` (optional) | web `pathConflict` notice (`SliceConflictNotice`); `SliceError` has no object | separate existing notice; later |

### Slicing warnings

| Native producer | Native metadata | Ares producer | Ares knows object? |
| --- | --- | --- | --- |
| Support necessity `PrintObject.cpp:966-986` | print-object id → `ModelObject*`, no option | `project_slice/support_material/necessity.rs:59-68`; `tree/necessity.rs:11-39` | **Yes** (`plan.source_object_index` at `necessity.rs:59`, `name` passed to tree check); `PrintWarning` (`print/warnings.rs:18-23`) drops it |
| Empty layers `GCode.cpp:2458-2467` | print-step (print id), `model_object=nullptr`, no link | `empty_layers.rs:131-158` | Ares knows object index/name (`131-153`) but upstream is print-step: no link, keep no target |
| Exclusion-volume toolpath `GCode.cpp:3039-3056` | print-step, no link | `processor/exclusion_volume_result.rs:41-67`, reported `orchestration_finish.rs:137-139` | no object upstream |
| Precise seam `GCode.cpp:4499-4503` | print-step, no link | not produced | no object upstream |
| `SlicingGcodeOverlap` | enum only, no producer | not produced | no link metadata upstream |

## 3. Proposed public shape

### ares-core

Use identity, never names, for selection; keep the name only as the display
snapshot for Native's link text:

```rust
pub struct ObjectRef {
    pub object_id: u32,          // ProjectObject::id() == SceneObject.id
    pub instance_id: Option<u32>, // ProjectInstance::instance_id() (SceneInstance.id[1])
    pub name: String,            // display snapshot for "Jump to [name]"
}

pub struct WarningLink {
    pub object: Option<ObjectRef>, // at most one object everywhere (first Native keeps)
    pub option_key: Option<String>,
}
```

- On the validation-warning list element (its list type replaces
  `Vec<&'static str>`), add `link: Option<WarningLink>`. Preserve `message`
  and any `type`/`params` it carries.
- `PrintWarning` (`print/warnings.rs:18-23`) gains `link: Option<WarningLink>`;
  support necessity sets `object: Some(object)` with no option; print-step
  warnings leave `None`. CLI `rejects_cli_export` and existing output stay
  unchanged.
- Validation runner: `validate_applied_project` accumulates warnings in the
  order the checks define and returns `Result<Vec<ValidationWarning>, SliceError>`.
  Every `Err` path carries the warnings already accumulated before it via
  `SliceError::with_validation_warnings` (Native's `warn()` pushes
  immediately); do not reorder checks. The four validation error variants
  (`Validate`, `FilamentsDifferentTemperature`, `SequentialPrintCollision`,
  `LayeredPrintCollision`) gain an additive boxed `validation: Box<ValidationData>`
  (`link: Option<WarningLink>`, `warnings: Vec<ValidationWarning>`, keeping
  `SliceError`'s size for existing `Result<_, SliceError>` callers); `Display`,
  CLI failure mapping and result.json keep their existing message/fields. No
  warning/link is dropped on the slice routes. Errors after validation (for
  example custom G-code or a slicing error) keep their `SliceError` variant
  unchanged so existing CLI variant matches, output and result.json stay
  intact; validation warnings reported before slicing reach
  `SlicerContext::with_validation_warning`, whose callback receives
  `&ValidationWarning`. CLI callbacks log `warning.message`; wasm collects the
  same records into `SliceFailure` when the slice fails later
  (`Plater.cpp:11519-11521, 22931-22932`).
- Producers fill `link` where the table says Ares already knows both values:
  `belt_brim_warnings` (`brim_type`), `adaptive_pa` (`adaptive_pressure_advance_model`),
  support necessity (object only), and each validation error branch listed
  above (object and/or option key). For messages naming several objects,
  mirror Native: validation keeps only the first `ModelInstance`/`ModelObject`
  (or none where Native clears it).

### ares-wasm

- Extend the JSON warning records additively with optional `target`:
  `{ objectId?, instanceId?, objectName?, optionKey? }`, with object fields
  omitted for option-only warnings and `optionKey` omitted when absent;
  validation and slicing warnings both use it. `SliceOutput.warnings` keeps
  chain 1 ordering and shape otherwise.
- On failure, expose a public `SliceFailure { message, target?, warnings }` (`SliceFailure::json()` and the existing bytes APIs keep their `String` error compatibility; `slice_project_plate_processed_with_catalog_failure_bytes` returns it directly). Warnings come from validation-error data when validation stopped, else from the context callback collector. The wasm rejection carries the same structured JSON (`failure` property) while keeping `message` equal to `error.to_string()`; the worker reads `error.message` and `failure`, so visible text keeps its old wording without an extra `Error:` prefix.
  `WorkerResponse`'s `ok: false` adds optional `warnings`/`target`;
  `WorkerClient` rejects a `SliceFailureError` (an `Error` subclass with those
  fields). `SliceState` error variant gains `warnings: SlicingWarning[]` and
  `target?: WarningTarget`; `SliceResult.warnings` already carries optional
  targets. Wasm only serializes core records; it resolves no names, scopes, or
  filters.

### Web app

- `SliceWarnings` renders both `slice.status === "done"` and `"error"`:
  validation error as `Error:\n` + message + link; validation warnings as
  `WARNING:\n` + text + link; slicing warnings unchanged. Link text is
  `Jump to [name]` plus ` (opt_key)` when present, or `Jump to [a, b]` for
  several objects. The link is a button; clicking does not close the notice.
- Click action: navigate to `/prepare`; select the object (and instance, by
  `instanceId` looked up in `SceneObject.instances[].id[1]`, mapped to the
  app's current instance selection) — if the id is missing, do nothing.
  With `optionKey`, resolve scope like Native: validation errors use
  `configDefs` to pick printer, filament, or process; validation warnings use
  process (Native `Plater.cpp:11311` always `TYPE_PRINT`). Process options
  switch on the object scope when the target has an object, select the page
  containing the key, scroll to and focus the `[data-option=key]` field (object
  scope must expose the normal field, not only the three frequent fields).
  Printer/filament options open the corresponding `SettingsDialog` tab and
  focus the field. Without an option key, selecting Prepare/object is enough.
  Stored `objectName` keeps the link text stable if the scene is renamed;
  selection always uses ids. A jump carries its click `token`; page selection
  and focus run once per token, so clicking another tab is not undone. On a
  320 px phone layout a jump opens the closed sidebar drawer and scrolls the
  field into view. The jump is cleared by a tab click, dialog close, another
  object selection, or loading another project, so a hidden page/option hides
  again and a dialog opened by hand starts fresh; a second link click has a
  new token and focuses again.
- Close/replace rules mirror Native: each notice has the existing close button
  hiding only that notice for the current slice/validation result; a new
  validation replaces validation warnings and replaces/closes the validation
  error on success; a new slice replaces slicing warnings. Invalidation still
  clears the result as documented in chain 1.
- Several objects/plates: each plate's result owns its warnings and failure
  (`SliceResult.warnings`, or the error variant with `warnings`/`target`);
  switching plates restores that plate's notices. A validation failure
  replaces only the current plate's validation notices; `Slice all` keeps its
  current stop-at-first-failure behavior. A link may target an object on
  another plate: it selects that object in the list without moving the
  current plate (matching Native's object selection); missing/deleted ids are
  inert. Slicing warnings with `object_id` are cleared on next slice; a
  validation failure replaces its warnings with the accumulated subset.

### Later chains

Unported Native warning producers (belt steep/tilt/gap, leading brim, gradient,
object-object collision, belt purge, prime tower, support base pattern,
precise wall, motion, precise seam, `GcodeOverlap`), `params`-based bed
mismatch text rewriting, the export `warnings_dialog`, live statuses through
`onStatus`, grayed-retained warnings on invalidation, and the existing
`pathConflict` notice's object link stay deferred.

## 4. Public tests (RED first)

1. **WASM public test** `crates/ares-wasm/tests/warning_links.rs` (public
   exported slice entry points):
   - validation warning on `belt-brim-fallback/auto-brim-on-first-plate.3mf`:
     full message/level list equals live Native CLI reference; target has the
     scene object's id/name and `brim_type`; link text would be `Jump to
     [name] (brim_type)`.
   - support necessity on `ordered-slicing-warnings/cantilever-with-gap.3mf`:
     full list equals live Native reference; target object id/name, no
     instance, no option key; empty-layers warning has no target.
   - validation error with object/key (e.g. organic support diameter or layer
     height fixture): error message equals live Native CLI error; failure
     carries the object id/name and option key.
   - validation warning survives a later validation error (belt warning plus
     a later layer-height/bed error): failure carries the Native error and the
     warning list; warning text/level reference is the same fixture's Native
     warning-only run (Native CLI prints warnings only on success,
     `OrcaSlicer.cpp:7010-7045`; GUI keeps them on error,
     `Plater.cpp:11521`). A warning-only slice still succeeds.
   - two same-name objects/instances: target id/instance id selects the warned
     object/instance, not the first name match.
   - two plates: warning/error target ids stay on their own plate.
2. **CLI regression test**: validation error output/exit/result.json unchanged
   (no warning logging on error, `OrcaSlicer.cpp:7010-7045`); success warning
   logging and order unchanged. `cli_validation_error_wrapping` covers
   crossing-gaps with `--export-3mf` and toolpath-outside with the adaptive
   pressure advance warning against Native in both lanes; `print_validation::plate_index`
   covers the selected plate in validation errors.
3. **Playwright** `web/e2e/slicingWarningLinks.spec.ts`:
   - validation warning link: exact `Jump to [name] (brim_type)`; click
     switches to Prepare, selects the object, enables object process scope,
     focuses `[data-option="brim_type"]`; link click does not close; close
     button hides only that notice; new slice shows it again.
   - support necessity link: `Jump to [name]`, selects the object in the
     object list, no option focus; empty-layers notice has no link.
   - validation failure: `Error:\n` notice with link plus retained `WARNING:`
     notices; click error link selects object/jumps option; close error hides
     only error; successful re-slice closes error and replaces warnings.
   - same-name objects/instance: click selects the warned object/instance.
   - scope resolution: printer/filament option error opens the matching
     `SettingsDialog` tab and focuses the field; process object option uses
     object scope; validation warning stays process-scoped.
   - two plates: switching plates restores each plate's notices; a link on
     plate 2 selects plate 2's object without clearing plate 1.
   - 320 px and light/dark checks for the link row and notices.
   - `slicingWarningJumps.spec.ts`: printer tab stays after a jump; process
     jump opens the 320 px drawer with the field in view; close/reopen hides
     the advanced page; selecting another object and returning does not
     refocus; loading another project clears the jump; second click refocuses.

All new assertions are RED on the chain 1 tip (`c01693bb36`): `target` and
failure-carried warnings do not exist yet; the Playwright click/error-persistence
tests fail before the feature commit. Tests compare against live Native text
and levels (official and seeded lanes), never hardcoded Ares strings.
