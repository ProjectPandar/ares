# Mixed Gradient Per-Object Ratio Advances Only On Emitted Sublayer Groups (`ToolOrdering.cpp:2572-2672`)

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:2572-2605`:
  - A gradient run's final layer collapses to the dominant physical component when `gradient_last_no_split && !per_vol_active_for_slot`; the `continue` skips creating a `MixedSubLayerGroup`.
- `OrcaSlicer/src/libslic3r/GCode/ToolOrdering.cpp:2607-2672`:
  - Per-object gradient metadata is populated only after a group is created; each object's run state (`per_obj_runs`) advances only when its slot layer contains the current layer and is not skipped by the collapsed-layer short-circuit.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/tool_ordering/mixed/gradient.rs`:
  - Store each object's gradient layers and run lengths in `ObjectGradientRuns`; advance `current_run`/`current_idx` and compute the object's ratio in `take_object_ratios` only when `Slot::resolve` emits a split `MixedSublayerGroup`.
  - Do not precompute per-layer per-object ratios for layers whose global gradient run collapses to a whole dominant component.

## Included Upstream Behavior

- A gradient whose first run is a collapsed single layer retains run index 0 for that object on the next split layer; the mixed-color sublayer heights and Z positions match Native when object layer heights differ from other objects on the plate.
- Later collapsed and active runs continue to use their own per-object run lengths and indices.

## Deferred Upstream Behavior

- Global gradient run state and per-part gradient volume runs keep their existing behavior; per-volume split decisions remain in the emitter.
