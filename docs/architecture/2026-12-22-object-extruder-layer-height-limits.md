# Object extruder layer-height limits

Upstream source: OrcaSlicer 40ecc66f7 `src/libslic3r/Slicing.cpp:145-151`
(`SlicingParameters::create_from_config`, commit ee6c30d5c / #17000) and the
`equal_layering` limit removal at `src/libslic3r/Slicing.hpp:127-143`.

## Upstream boundary

- `object_extruders` carry 0-based filament indices
  (`Print.cpp:696-727::Print::object_extruders`).
  `min_layer_height_from_nozzle` and `max_layer_height_from_nozzle`
  (`Slicing.cpp:36-55`) read per-nozzle vectors through
  `ConfigOption::get_at(idx_nozzle - 1)`, so the extruder parameter is
  1-based. The loop at `Slicing.cpp:148-151` therefore reads
  `extruder_id + 1`. Support filaments (`Slicing.cpp:137-143`) pass their
  already 1-based filament ids directly, and the empty-extruder fallback
  passes `0` (`get_at(-1)` resolves to the first entry, `Config.hpp:676`).
- The same commit drops `min_layer_height` / `max_layer_height` equality from
  `equal_layering` (`Slicing.hpp:134-139`) because those limits only bound
  variable layer height, whose profiles `Print::validate` compares separately
  at `Print.cpp:2522` inside the multi-object prime-tower compatibility check.

## Rust destination

`crates/ares-core/src/project_slice/parameters.rs::slicing_parameters`
accumulates per-nozzle limits through `nozzle_limits`/`get_at`, which expects
1-based indices (`parameters.rs:215-238`). Object extruders come from
`project_slice/extruders.rs` and are 0-based.

## Included behaviour

- Every object extruder index is converted to 1-based (`extruder + 1`) before
  reading `min_layer_height`, `max_layer_height` and the nozzle-diameter
  default maximum, so objects on the second or later extruder receive their
  own limits.
- Support-filament accumulation and the empty-extruder fallback stay 1-based
  and unchanged.

## Deferred behaviour

`Slicing.hpp:equal_layering` has no Ares counterpart: the common multi-object
prime-tower validation (`Print.cpp:2441-2480,2505-2558`) is not ported (see
`belt-multi-filament-admission.md`). Ares compares no `min_layer_height` /
`max_layer_height` equality anywhere, so the `equal_layering` hunk requires no
local change. Commit ee6c30d5c contains no shrinkage change.

## Failure modes

Before the index conversion, an object whose extruder index is at least one
silently uses the first extruder's limits. With per-extruder
`max_layer_height` `0.28,0.32`, `layer_height 0.3` and `precise_z_height`
enabled, the final layer adjustment is bounded by the wrongly read `0.28`
(effective boundary `0.3`) and is abandoned, leaving the top layer below the
object height, while Native grows the final five layers to the `0.32` limit and
reaches the object height.

## Verification

Native-vs-Ares public slicing parity (complete G-code) on a two-object project
whose parts belong to the second extruder only, with
`nozzle_diameter 0.4,0.4`, `min_layer_height 0.08,0.08`,
`max_layer_height 0.28,0.32`, `layer_height 0.3`,
`initial_layer_print_height 0.3`, `precise_z_height 1` and 10 mm tall cubes.
Native emits the final five layers at 0.32 mm and reaches Z 10; the uncorrected
code keeps them at 0.3 mm and stops at Z 9.9.
