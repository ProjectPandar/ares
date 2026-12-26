# Dynamic Flush Matrix Nozzle Stride and Bounds Check

## Upstream boundary

All line references are to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.cpp:8277-8298`: validates
  `flush_volumes_matrix.size() == filament_colour.size()^2 * flush_multiplier.size()`.
  A multi-nozzle project whose `flush_multiplier` has fewer entries than
  `nozzle_diameter` (for example, 2 nozzles with 2 filaments and a 4-entry
  matrix, or 2 nozzles with 3 filaments and a 9-entry matrix) is valid and
  proceeds to G-code generation.
- `src/libslic3r/PrintConfig.hpp:2692-2699` (`get_flush_volumes_matrix`): when
  `extruder_id != -1 && nozzle_nums != 1`, extracts the per-nozzle sub-vector
  using floor stride `stride = fv_matrix.size() / nozzle_nums` over
  `[stride * extruder_id .. stride * (extruder_id + 1)]`; when
  `nozzle_nums == 1`, returns `fv_matrix` unchanged.
- `src/libslic3r/GCode.cpp:11158-11195` (`GCode::set_extruder`): calls
  `get_flush_volumes_matrix(m_config.flush_volumes_matrix.values, new_extruder_id, m_config.nozzle_diameter.values.size())`,
  computes `flush_idx = size_t(old_filament) * number_of_extruders + new_filament_id`,
  and bounds-checks `flush_idx < flush_matrix.size() ? flush_matrix[flush_idx] : 0.f`
  on both the cross-extruder (`:11184-11187`) and same-extruder (`:11190-11193`)
  paths before scaling by `flush_multiplier.get_at(new_extruder_id)` and
  subtracting `grab_length.get_at(new_extruder_id) * 2.4`.

## Ares destination boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_transition/change/dynamic/flush.rs`:
  replaces the unchecked `new_extruder * filament_count * filament_count`
  indexing in `insert_flush` with `get_flush_volumes_matrix` stride slicing
  keyed by `full.project.print.nozzle_diameter.0.len()` and an in-bounds cell
  lookup that falls back to `0.0_f32` when `from * filament_count + to` exceeds
  the nozzle slice length.

## Included vs deferred and excluded behavior

- **Included**:
  - `insert_flush` dynamic placeholder calculation (`flush_length`,
    `flush_length_{1..4}`, `first_flush_volume`, `second_flush_volume`) across
    single-nozzle and multi-nozzle configurations, including valid projects
    where `flush_volumes_matrix.len() / nozzle_nums < filament_count^2`.
- **Deferred / excluded (upstream undefined behavior)**:
  - `src/libslic3r/GCode/ToolOrdering.cpp:2878-2880` and
    `src/libslic3r/Print.cpp:5352-5353`: when `wipe_tower_type == Type1` (or
    `single_extruder_multi_material && purge_in_prime_tower`) and
    `flush_volumes_matrix.size() / nozzle_nums < filament_colour.size()^2`,
    upstream constructs row vectors with
    `flush_matrix.begin() + (i + 1) * number_of_extruders` past the end of
    `flush_matrix`, causing an out-of-bounds heap read. Ares does not replicate
    this undefined behavior.
  - `src/libslic3r/GCode.cpp:1521-1524`: uninitialized stack read of
    `Vec3f gcode_last_pos` when `change_filament_gcode` emits no XY move,
    already recorded in
    [2026-10-30-tower-return-travel-uninitialized-read.md](2026-10-30-tower-return-travel-uninitialized-read.md).
