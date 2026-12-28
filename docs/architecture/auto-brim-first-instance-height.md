# Auto-Brim Group Height Uses the First Model Instance Matrix

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Brim.cpp:301-347` (`configBrimWidthByVolumeGroups`):
  - Builds the group’s merged bounding box from every model-part volume with
    `modelVolumePtr->get_object()->instances.front()->get_matrix() * modelVolumePtr->get_matrix()` (`:308-314`), or only
    the volume matrix when the object has no instances.
  - Uses only the merged bounding-box height (`bbox_size(2)`) as `height`, together with the print object’s first-layer
    slice second moments and bounding box.
- `OrcaSlicer/src/libslic3r/Brim.cpp:529-576`:
  - `groupHeight` gates the small-area adhesion bump at `:564-566`
    (`brim_width < scale_(5.) && has_brim_auto && groupHeight > 10.`), adding
    `scaled_additional_brim_width`.
  - The width/area computation runs per print object from that print object’s
    volume-group slices, but the height matrix is always the source
    `ModelObject`’s first instance, shared by every instance print object.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/brim/groups.rs::model_mesh_bbox`:
  - Must transform each model-part vertex with the source model object’s first
    instance (`object.instances().first()`) followed by the volume transform,
    falling back to the volume transform when there is no instance. It must not
    use the traversal entry’s per-instance `transform_index`.
- `crates/ares-core/src/project_slice/gcode_emit/brim/auto.rs::auto_group_area`
  remains per print object: its `group.slices` second moments and footprint box
  stay print-object-specific.

## Included and Deferred Behavior

- **Included**: auto-brim height matches Native for multiple print objects
  whose first and later instances differ in Z scale (or any transform that
  changes the transformed mesh bbox height), including the `groupHeight > 10`
  small-area width bump.
- **Deferred**: no change to slice generation, second-moment arithmetic, group
  assignment, or thermal/adhesion tables.
