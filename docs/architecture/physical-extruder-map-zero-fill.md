# Physical-extruder remap zero-fills unmatched slots

## Upstream boundary

Port `OrcaSlicer/src/libslic3r/GCode.cpp:3726-3745`:

- `match_physical_extruder_for_each_filament` creates `physicial_first_filaments` with `resize(filaments.size())`, which value-initialises every slot to `0`, then writes `physicial_first_filaments[physical_extruder_map.get_at(extruder_id)] = filaments[extruder_id]` for each logical filament.
- The helper runs for `first_filaments` (`GCode.cpp:3736-3738`, also published as `first_tools`) and `first_non_support_filaments` (`GCode.cpp:3744`).
- When two logical filaments route to the same physical slot, the later loop index overwrites the earlier value, and slots that no logical filament routes to retain the value-initialised `0`; they are not `-1`.

## Ares destination boundary

`crates/ares-core/src/project_slice/gcode_emit/machine/first_filaments/remap.rs::apply_physical_map` owns the remap used by both arrays in `first_filaments.rs:258-262`. Initialise the remapped vector with `0` instead of `-1`. Keep the existing bounds check on the target slot and the first-value fallback for a missing physical-map index.

## Included and deferred

Included: zero-fill for holes and duplicate physical targets in both `first_tools`/`first_filaments` and `first_non_support_tools`/`first_non_support_filaments`.

Deferred: upstream's unchecked write when a physical-extruder-map value itself is outside `0..filaments.len()` (undefined behaviour in Native, intentionally not ported); other physical-extruder-map consumers such as pressure advance and chamber assignment.
