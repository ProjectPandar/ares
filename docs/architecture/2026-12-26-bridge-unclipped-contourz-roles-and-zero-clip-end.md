# Unclipped Bridge-Over-Infill Lower Layers, ContourZ Role Filtering, and Zero-Distance Clip Guards

## Scope

Four upstream `libslic3r` parity slices covering bridge-over-infill lower-layer
preparation, `ContourZ` collection role filtering, and zero-distance `clip_end`
behavior in `ExtrusionLoop` and `ThickPolyline`.

Note on `BeadingStrategy::getTransitionAnchorPos` (`BeadingStrategy.cpp:43`,
`crates/ares-core/src/arachne/beading/base.rs:66`): `1.0 - float(t - l) /
float(u - l)` narrowed back to `float` is bit-identical to `1.0_f32 - r` for
all `2^32` single-precision values `r` (IEEE-754 double-rounding immunity for
`p_double = 53 >= 2 * p_single + 2 = 50`), so `beading/base.rs:66` requires no
behavioral change.

## 1. Unclipped Lower-Layer Polygons in Bridge-Over-Infill Candidate Gathering

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/PrintObject.cpp:3125-3173`
    (`PrintObject::bridge_over_infill`): builds `unsupported` by running
    `closing` / `shrink` / `expand` / `diff` over the full lower-layer
    `fill_expolygons` and `lower_layer_solids` without pre-clipping those
    lower-layer polygons to per-surface bounding boxes.
- **Ares destination**:
  - `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/candidates.rs`
  - `crates/ares-core/src/project_slice/prepare_infill/bridge_over_infill/candidates/aabb.rs`
- **Included behavior**:
  - Remove the Ares-only `select_clip_zones` and `append_clipped_expolygon`
    pre-offset bounding-box clipping helpers, which replaced vertices outside a
    zone box with straight chords and distorted subsequent `offset_paths`
    (`shrink`/`expand`) results on layers with disjoint `InternalSolid` islands.
  - Compute `unsupported` on unclipped lower-layer polygons while retaining
    parallel `unsupported`/`solids` construction and post-diff AABB
    prefiltering (`collect_local_unsupported`), which do not alter geometry.
- **Deferred behavior**:
  - No changes to candidate expansion, bridge postprocessing, or surface
    rewrite stages.

## 2. ContourZ Collection Role Filtering

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/ContourZ.cpp:232-249`
    (`ContourZ::contour_z`, `handle_extrusion_collection`): filters top-level
    entries in `region->fills` to `{erTopSolidInfill, erIroning, erPerimeter,
    erExternalPerimeter, erMixed}` (`:248`) and top-level entries in
    `region->perimeters` to `{erPerimeter, erExternalPerimeter, erMixed}`
    (`:249`).
  - `OrcaSlicer/src/libslic3r/ExtrusionEntity.hpp:438,512`
    (`ExtrusionMultiPath::role`, `ExtrusionLoop::role`): returns `erNone` when
    empty or the role of `paths.front()`.
  - `OrcaSlicer/src/libslic3r/ExtrusionEntityCollection.hpp:64-71`
    (`ExtrusionEntityCollection::role`): folds child roles (`erNone` -> first
    child role, equal -> preserved, distinct -> `erMixed`).
- **Ares destination**:
  - `crates/ares-core/src/project_slice/contour_z/entities.rs`
- **Included behavior**:
  - Compute the upstream `ExtrusionEntityCollection::role` fold for each
    top-level perimeter and fill collection and skip collections whose folded
    role is outside the corresponding `ContourZ.cpp:248-249` allowlist (for
    example, perimeter islands composed solely of `OverhangPerimeter` loops).
- **Deferred behavior**:
  - No changes to Z-height interpolation, mesh lookup, or inner-entity walk
    once a top-level collection passes the role filter.

## 3. Zero-Distance Guard in ExtrusionLoop End Clipping

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/ExtrusionEntity.cpp:330-345`
    (`ExtrusionLoop::clip_end`): `while (distance > 0 && !paths->empty())`.
- **Ares destination**:
  - `crates/ares-core/src/project_slice/gcode_emit/motion/loop_paths.rs`
    (`emit_loop`)
- **Included behavior**:
  - Guard the path-popping loop with `remaining_clip > 0.0` so zero-length
    closed loops are preserved when `seam_gap == 0.0` instead of being popped
    to `path_count == 0` and omitted.
- **Deferred behavior**:
  - No changes to positive-distance seam-gap clipping, adaptive PA length
    weighting, or inward wipe calculation.

## 4. Zero-Distance Guard and Upstream Tail Clipping in ThickPolyline

- **Upstream source**:
  - `OrcaSlicer/src/libslic3r/Polyline.hpp:262` (`ThickPolyline : public Polyline`)
  - `OrcaSlicer/src/libslic3r/Polyline.cpp:61-81` (`Polyline::clip_end`):
    `while (distance > 0)` loop with squared-length comparison and truncating
    endpoint interpolation.
- **Ares destination**:
  - `crates/ares-core/src/geometry/polyline.rs` (`Polyline::clip_end`,
    `ThickPolyline::clip_end`, shared `clip_points_end`)
- **Included behavior**:
  - Delegate `ThickPolyline::clip_end` to the same `while distance > 0.0`
    `Polyline::clip_end` helper used by `Polyline`, replacing the separate
    unguarded loop that truncated zero-length polylines when `loop_clipping == 0`
    and altered subsequent `reorder_by_shortest_traverse` ordering in
    concentric infill.
- **Deferred behavior**:
  - No changes to `ThickPolyline::width` vectors (matching upstream
    `Polyline::clip_end`, which only modifies `points`) or downstream
    `variable_width` conversion.
