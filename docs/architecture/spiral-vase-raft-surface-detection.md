# Spiral vase surface-type detection above raft layers

- **Upstream source:** `OrcaSlicer/src/libslic3r/PrintObject.cpp:1950-1975,2222-2228` (`PrintObject::detect_surfaces_type`)
- **Ares destination:** `crates/ares-core/src/project_slice/prepare_infill/surface_type_detection/stage.rs`

## Upstream behavior

In `PrintObject::detect_surfaces_type`:

```cpp
bool spiral_mode = this->print()->config().spiral_mode.value;
size_t num_layers = spiral_mode
    ? std::min(size_t(this->printing_region(0).config().bottom_shell_layers), m_layers.size())
    : m_layers.size();
```

`m_layers` contains only object layers indexed `0..m_layers.size()` (raft layers live in `m_support_layers`, while `layer->id()` is offset by `raft_layers`). Under `spiral_mode`:
- Layers `0..(num_layers - 1)` (or `0..num_layers` when `num_layers <= 1`) run normal surface-type detection.
- When `num_layers > 1`, object layer `num_layers - 1` is set to `stTop`.
- Object layers `num_layers..m_layers.size()` are set to `stInternal`.

## Ares discrepancy and fix

`surface_type_detection/stage.rs` previously derived `layer_count` from `record.layer_id + 1` and passed `input.layer_id` (which includes `raft_layers`) into `spiral_surface_kind`. With `raft_layers > 0` and `spiral_mode = true`, object layer `0` (`layer_id = raft_layers`) was shifted forward by `raft_layers`, misclassifying bottom layers as `Top` or `Internal` and dropping solid bottom/top infill above the raft.

Fix `surface_type_detection/stage.rs` to use `plan.layers.len()` and `input.planned_layer_index` (matching `vertical_shells/stage.rs:38-50` and `PrintObject.cpp:1952,1971,2222-2228`). `LayerRegion::make_perimeters` (`LayerRegion.cpp:119-123`) intentionally keeps `layer()->id()` and is unchanged.

## Verification

Dual-lane (`official` and `seeded`) byte-for-byte G-code parity in `crates/ares-cli/tests/orca_parity/plate_spiral_mode/raft_surface_type.rs` covering both a 10×10×4 cube and a 1.1 mm pyramid with `spiral_mode = 1`, `raft_layers = 2`, `bottom_shell_layers = 3`, `top_shell_layers = 0`, `sparse_infill_density = 0%`.
