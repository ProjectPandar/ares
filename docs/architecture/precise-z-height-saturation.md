# Precise Z Height Multi-Iteration Saturation (`Slicing.cpp:756-795`)

## Upstream Source Boundary
- **File**: `OrcaSlicer/src/libslic3r/Slicing.cpp`
- **Function**: `adjust_layer_series_to_align_object_height()` (`:723-818`), called from `generate_object_layers()` (`:869-870`) and `PrintObject::slice()` (`PrintObjectSlice.cpp:906`).
- **Behavior**: When `precise_z_height` adjusts the last 5 layers over multiple iterations because one or more layers hit `max_layer_height` (growing) or `min_layer_height` (shrinking):
  1. On an iteration where `can_adjust[i]` is `true` and `is_approx(l_height, boundary)` (`|l_height - boundary| < 1e-4`), upstream adds `delta_gap` to `remain_gap`, clears `can_adjust[i]`, and `continue`s (`:760-764`, `:776-780`).
  2. Otherwise, if `can_adjust[i]` is `true` and `l_height ± delta_gap` exceeds `boundary`, upstream clamps `l_height = boundary`, adds the overflow to `remain_gap`, and clears `can_adjust[i]` (`:766-770`, `:782-786`).
  3. In the `else` branch — which executes both for adjustable layers within bounds **and** for layers whose `can_adjust[i]` was already cleared on an earlier iteration — upstream applies `l_height += delta_gap` (growing) or `l_height -= delta_gap` (shrinking) (`:771-773`, `:787-789`).
  4. The loop runs while `gap > 0.0`, stopping when `valid_size == 0` (returning `false`) or `is_approx(gap, 0.0)` (`gap.abs() < 1e-4`) (`:798-809`).

## Ares Destination Boundary
- `crates/ares-core/src/project_slice/layers.rs` (`adjust_layer_pairs_to_object_height`)

## Root Cause & Replacement
`adjust_layer_pairs_to_object_height` previously skipped `!enabled` layers on subsequent iterations (`if !*enabled { continue; }`) and omitted the `is_approx(height, boundary)` pre-check. Under variable layer height profiles where some of the last 5 layers start at or clamp to `max_layer_height` / `min_layer_height` while others remain adjustable, Ares diverged from Native's deterministic final layer Z heights and `; max_z_height` header.

Update `adjust_layer_pairs_to_object_height` to mirror `Slicing.cpp:756-809` directly.

## Scope
- **Included**: Grow-direction (`max_layer_height`) and shrink-direction (`min_layer_height`) multi-iteration saturation under `precise_z_height = 1` with variable layer heights.
- **Deferred**: Other `PrintObjectSlice.cpp` / `bbs_3mf.cpp` slices are handled in their own commits.
