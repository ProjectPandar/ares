# Seam Central Enforcer Alignment Shortcut Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode/SeamPlacer.cpp:1798-1818` (`SeamPlacer::find_next_seam_in_layer`):
  - After locating the nearest and best candidates in `layer_idx`, upstream reads the perimeter's selected seam `next_layer_seam` (`SeamPlacer.cpp:1799`).
  - Before applying `is_not_much_worse`, upstream checks:
    ```cpp
    if (next_layer_seam.central_enforcer
        && (next_layer_seam.position - projected_position).squaredNorm() < sqr(3 * max_distance)) {
        return {std::pair<size_t, size_t> {layer_idx, nearest_point.perimeter.seam_index}};
    }
    ```
  - This shortcut is unconditional across every seam placement mode that runs alignment (`spAligned`, `spAlignedBack`, and `spRear`).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/seam_placement/alignment.rs` (`find_next_in_layer`):
  - Remove the extra `layer.placement == ProcessSeamPosition::Back &&` guard so `ProcessSeamPosition::Aligned` and `ProcessSeamPosition::AlignedBack` take the `3 * max_distance` central-enforcer alignment shortcut identically to `SeamPlacer.cpp:1802-1807`.

## Included and Deferred Behavior

- **Included**: `central_enforcer` alignment shortcut across `aligned`, `aligned_back`, and `back` seam positions for painted seam enforcers.
- **Deferred**: No adjacent `SeamPlacer` candidate scoring, scarf seam, or unpainted seam logic is changed by this slice.
