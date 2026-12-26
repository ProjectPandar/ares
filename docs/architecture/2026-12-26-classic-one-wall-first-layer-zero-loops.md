# Classic `only_one_wall_first_layer` With `wall_loops = 0` (`PerimeterGenerator.cpp:1541-1554`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/PerimeterGenerator.cpp:628-631` (`has_bottom_shell_layers`), `:1541` (`only_one_wall_first_layer`), and `:1544-1554` (`PerimeterGenerator::process_classic`):
  ```cpp
  const bool only_one_wall_first_layer = this->config->only_one_wall_first_layer && has_bottom_shell_layers(*this->config);
  for (size_t order_idx = 0; order_idx < surface_order.size(); order_idx++) {
      const Surface &surface = all_surfaces[surface_order[order_idx]];
      int loop_number = this->config->wall_loops + surface.extra_perimeters - 1;
      int sparse_infill_density = this->config->sparse_infill_density.value;
      if (this->config->alternate_extra_wall && this->layer_id % 2 == 1 && !m_spiral_vase && sparse_infill_density > 0)
          loop_number++;
      if (this->layer_id == object_config->raft_layers && only_one_wall_first_layer)
          loop_number = 0;
      if (loop_number > 0 && only_one_wall_top && this->upper_slices == nullptr)
          loop_number = 0;
  ```
- On the first object layer (`layer_id == raft_layers`), when `only_one_wall_first_layer` is enabled and the region has bottom shell layers (`bottom_shell_layers > 0`), upstream unconditionally assigns `loop_number = 0` (one perimeter loop), even when `wall_loops == 0` (where `loop_number` starts at `-1`).
- Upstream also gates `alternate_extra_wall` on `!m_spiral_vase` and applies `only_one_wall_first_layer` after adding `surface.extra_perimeters`.

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/perimeters/classic/preflight.rs`: gate `alternate_extra_wall` on `!spiral_mode`, remove the early `wall_loops.min(1)` clamp, and pass `only_one_wall_first_layer: bool` in `ValidatedClassicConfig`.
- `crates/ares-core/src/project_slice/perimeters/classic/prelude.rs`: apply `if config.only_one_wall_first_layer { loop_number = 0; }` after `config.wall_loops + i32::from(extra_perimeters) - 1` and before the `only_one_wall_top` check.

## Included
- Unconditional `loop_number = 0` assignment on the first object layer when `only_one_wall_first_layer && bottom_shell_layers > 0`, including when `wall_loops == 0` or `surface.extra_perimeters > 0`.
- Gating `alternate_extra_wall` on `!spiral_mode` to match `PerimeterGenerator.cpp:1547`.

## Deferred
- `has_bottom_shell_layers` bottom-thickness-only check (`bottom_shell_thickness > 0` when `bottom_shell_layers == 0`): upstream `PerimeterGenerator.cpp:628-631` checks `bottom_shell_layers > 0` directly; no change needed.
- Arachne perimeter path (`process_arachne`), which computes `only_one_wall_first_layer` separately.
