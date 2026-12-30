# Web plate notices

Status: implemented the window-only pre-slice filament compatibility checks and
flushing-volume warning. Upstream: OrcaSlicer 2.5.5 `GLCanvas3D.cpp:3780-3835,
12674-12740, 12850-12865`, `PartPlate.cpp:3702-3888`, `Plater.cpp:6590-6597,
22961-22966`, `PrintConfig.hpp:2732-2777`.

## 1. Upstream boundary

- `PartPlate::check_filament_printable` (`PartPlate.cpp:3702-3733`): only a
  `Manual` real filament map is checked. Used plate filaments are looked up in
  `filament_type`, `filament_printable` and the real filament map (clamped to the
  shortest of the three lists); a filament whose mapped nozzle bit is clear
  produces `The left nozzle cannot print <type>.` or
  `The right nozzle cannot print <type>.` (the left/right suffix is the mapped
  nozzle index `== 0` / otherwise). The check is an error and belongs to
  `model_fits`, so it blocks slicing as well as showing a notice; BBL printers
  add `Click here to regroup` (`GLCanvas3D.cpp:12801-12810`).
- `PartPlate::check_mixture_of_pla_and_petg` (`PartPlate.cpp:3787-3845`):
  expands the plate's used filaments to physical components, warns on printed
  PLA and PETG, and suppresses the warning on tool changers
  (`machine_tool_change_time > 0`) whose slots map to separate nozzles.
- `PartPlate::check_mixture_filament_compatible` (`PartPlate.cpp:3847-3888`):
  deduplicates the used filament types and warns for the first incompatible
  pair, currently PVA with PETG, with
  `Mixing PVA with PETG in printing is not recommended.\n`.
- `PartPlate::check_single_extruder_mixed_filament_risk`
  (`PartPlate.cpp:3746-3785`): only a single-nozzle printer
  (`nozzle_diameter` at most one value) with any mixed slot; scans objects on
  the current plate and their volumes for an extruder selector pointing at a
  mixed slot (`filament_is_mixed` from the project config).
- `GLCanvas3D::is_flushing_matrix_error` (`GLCanvas3D.cpp:12850-12865`):
  only printers showing the flushing buttons (`Sidebar::should_show_SEMM_buttons`:
  `single_extruder_multi_material` or BBL vendor) with at least two used
  extruders; `has_zero_flush_volume_for_used_filaments` (`PrintConfig.hpp:2732-2777`)
  reads `flush_volumes_matrix` and `flush_multiplier` from the project config
  and warns when a used pair's block entry or a multiplier is zero. The notice
  links `Flushing Volume` to the existing flushing-volumes dialog.
- `PartPlate::check_compatible_of_nozzle_and_filament` (`PartPlate.cpp:3890-3970`):
  the filament preset aliases (text before `@`, trimmed of spaces only) are
  compared against `Print::get_incompatible_filaments_by_nozzle`
  (`Print.cpp:4692-4731`), which looks up nozzle diameter and volume type in
  the table of `resources/info/nozzle_incompatibles.json`. The table is Rust
  data in `nozzle_incompatible.rs` with its source named; core does not read
  `OrcaSlicer/`. One matching volume type produces the singular/plural warning
  line; several produce the combination list. `nozzle_volume_type` and the
  diameter read the typed full config directly, and the shared
  `options/nozzle_types.rs::volume_name` supplies the volume-type name. An
  `orca_parity` test compares the Rust table with
  `OrcaSlicer/resources/info/nozzle_incompatibles.json`; the sparse OrcaSlicer
  checkout includes `resources/info` for that test.
- `Sidebar::update_mixed_filament_list` (`Plater.cpp:4346-4421`): with at
  least two physical filaments and a mixed slot, `check_mixed_filament_integrity`
  (next to type consistency in `filament_mixer/mod.rs`) and type consistency
  (`FilamentMixer.cpp:493-518,584-613`) produce the error
  `Mixed filament has invalid or mismatched components. Please re-edit affected entries.`
  The notice appears for any broken mixed slot. Slicing is blocked only when
  the current plate uses a broken slot (`Sidebar::has_broken_mixed_filament`):
  instance 0 wholly on the plate, then the object's filament, the volumes'
  filaments, colour painting facets and height-range extruder overrides, all
  unexpanded. The plate-notice JSON carries both facts:
  `mixedFilamentBroken` (text) and `mixedFilamentBrokenUsed` (boolean); only the
  used flag blocks `AppliedPlate::blocking_error` and `liveValidationHasError`.
- Physical filament types use the single rule from
  `PrintConfig.cpp:10733-10810` in `options/filament_type.rs` (function of id,
  type and support flag: `GFS00`/`GFS01`, then support `PLA`/`PA` remap to
  `PLA-S`/`PA-S`), used by JSON display, archive filament info, slice-time mixed
  checks and the live mixed-slot check.
- All seven notices are window-only (`GLCanvas3D::_set_warning_notification`).
  They are not produced on CLI or plain-file slicing; V8 and a used V13 are
  blocking errors on the window slice route through
  `AppliedPlate::blocking_error`.

## 2. Core and WASM boundary

`crates/ares-core/src/plater/plate_notices.rs` owns `PlateNotices` and one
function per check under `plate_notices/`:

- `filament_printable::check`
- `pla_petg::check`
- `mixture::check`
- `mixed_single::check`
- `flushing_zero::check`
- `nozzle_incompatible::check`
- `mixed_broken::check`

Texts are built in core. The full config comes from the resolved `ProjectSettings`
(`resolved.views.full`, with edited presets and overrides); the project config
overlays the raw project keys the original reads there (`filament_is_mixed`,
`filament_mixed_components`, `flush_volumes_matrix`, `flush_multiplier`).
Used plate filaments are `PlateList::plate_extruders` (`get_extruders(true)`:
objects wholly on the plate regardless of their printable switch, feature and
support selectors, current-plate custom G-code, mixed slots expanded). Objects
on the plate use `PlateList::contains_any_totally` (instance 0 wholly on the
plate for the mixed-filament blocking check, any instance wholly on the plate
for V12), so an unprintable instance still counts and an instance partly outside
the plate does not. The selected plate's `PlateList` is built for the window
validation from the full scene and resolved plate shape/origin.

`validate_placement` calls `plate_notices::collect` once for the window routes
that run live validation; CLI/plain-file routes have `placement_checks = false`
and collect nothing. `PlacementNotices` carries the results in `plate`:

```rust
pub struct PlateNotices {
    pub filament_printable: Option<String>,
    pub pla_petg_mixed: Option<String>,
    pub mixture_filament_incompatible: Option<String>,
    pub single_extruder_mixed_filament: Option<String>,
    pub flushing_volume_zero: Option<String>,
    pub nozzle_filament_incompatible: Option<String>,
    pub mixed_filament_broken: Option<String>,
}
```

V8 is copied to `AppliedPlate::blocking_error` as a validation error carrying
the full placement notices (the same blocking path as the V6 geometry error).
V13 is also copied to `blocking_error`; the other four are non-blocking
warnings. WASM serializes the nested `plate` object in the placement payload of
validation results and slice failures (`filamentPrintable`, `plaPetgMixed`,
`mixtureFilamentIncompatible`, `singleExtruderMixedFilament`,
`flushingVolumeZero`, `nozzleFilamentIncompatible`, `mixedFilamentBroken`).

## 3. Browser notices and actions

`web/app/src/notifications/liveValidation.tsx` renders the plate fields through
the shared notification host, all as `slice-warning` cards:

- V8: `Error:\n<text>`, error level, `data-kind="filament-printable"`, with
  `Click here to regroup` for BBL opening the plate grouping dialog (the shared
  grouping-error notification handles open failures); it is blocking in
  `liveValidationHasError`.
- V9: `Warning:\n<text>`, warning level, `data-kind="pla-petg"`, link
  `Click Wiki for help.` opening
  `https://wiki.bambulab.com/{en|zh}/filament-acc/filament/h2d-pla-and-petg-mutual-support`
  (`zh` when the browser language starts `zh`, otherwise `en`).
- V11: `Warning:\n<text>`, warning level, `data-kind="mixture-filament-incompatible"`.
- V12: `Warning:\n<text>`, warning level, `data-kind="single-extruder-mixed"`.
- V14: `Warning:\n<text>`, warning level, `data-kind="flushing-volume-zero"`,
  link `Flushing Volume` loading the current flushing data and opening the
  existing `FlushingVolumesDialog` over the shell (its OK writes through the
  same edit route as the sidebar button).
- V10: `Warning:\n<text>`, warning level, `data-kind="nozzle-filament-incompatible"`.
- V13: raw native text (no `Error:` prefix, as `push_notification` sends it),
  error level, `data-kind="mixed-filament-broken"`, blocking in
  `liveValidationHasError`.

Each notice clears when the underlying live validation result changes and the
condition is gone.

## 4. Verification

Core `plate_notices` tests cover each row's positive and negative case
(including the tool-changer suppression for V9, one-nozzle condition for V12,
button/gating for V14, V8's blocking slice error, the nozzle compatibility
resource cases for V10 and integrity/type mismatch for V13). Web unit tests pin the
blocking predicate, and `plateNotices.spec.ts` switches an object's filament to
show the PLA/PETG warning appear and disappear.
