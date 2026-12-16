# First-layer center with belt-brim areas

OrcaSlicer v2.5.0 (`40ecc66f7`) includes belt-brim contour extents in each
object's `get_first_layer_bbox`, which changes the midpoint published as
`first_layer_center_no_wipe_tower`.

## OrcaSlicer producer

- `src/libslic3r/GCode.cpp:3993-4000` initializes `bbox_wo_wt` as a default zero
  box, merges each object's unscaled `get_first_layer_bbox`, and publishes the
  box midpoint (`BoundingBox.cpp:227-234`) as
  `first_layer_center_no_wipe_tower`. This inherits the zero default for absent
  object boxes covered by `first-layer-zero-bounds.md`.
- `src/libslic3r/Print.cpp:3197-3238` builds an object's first-layer box from
  layer 0 `lslices_bboxes` translated by the first instance's
  `shift_without_plate_offset()` (`:3202-3214`) and, for a flat-plate defined
  brim, replaces it with `firstLayerObjectBrimBoundingBox` (`:3220-3221`). For a
  belt printer where `has_belt_brim()` is true, it merges the contour extents of
  every polygon in `m_belt_brim_areas_by_layer` and in every
  `m_belt_brim_prologue` band after translating each extents box by the first
  instance's shift (`:3222-3237`; zero shift only when there are no instances).
  This merge runs even when layer 0 has no sliced polygons.
- `src/libslic3r/PrintObject.cpp:1369-1393` defines `has_belt_brim()` (tilted
  belt, not the sacrificial purge prism, not `btNoBrim`, width conditions, and
  no raft), and `set_belt_brim()` (`:1410-1424`) stores the per-layer areas and
  prologue bands read above. On a tilted belt printer, layer 0 can be empty while
  the belt-brim apron still defines the object's first-layer box.

## Rust destination

- `crates/ares-core/src/project_slice/gcode_emit/footprint/first_layer.rs::first_layer_object_center`
  takes the layer schedule instead of only its instances, so it can read both
  `schedule.instances` and `schedule.belt_brim`. For each object it starts from
  the layer-0 polygon box when present. When `schedule.belt_brim[index]` is
  `Some`, it merges every `band.areas` contour point from `by_layer` and
  `prologue` into that object-local box, creating the box from the belt-brim
  areas when layer 0 has no polygons.
- The existing per-object path then applies the first-instance shift (or every
  instance shift for a flat-plate defined brim) and converts with `plate_shift`
  and `scale`; the box midpoint is published by
  `placeholders/bounds.rs::insert_first_layer_bounds`. Belt-brim areas are merged
  before the first-instance shift so that shift is applied once, matching
  `Print.cpp:3222-3237`.
- `crates/ares-core/src/project_slice/gcode_emit/orchestration.rs` passes
  `&schedule` to `first_layer_object_center`. `BeltBrimPlan` is produced only
  when a belt-brim plan applies; its absence leaves the zero center default
  unchanged.

## Included behaviour

- A tilted-belt project with an empty lead-in layer and an auto belt-brim plan
  publishes a center that includes the belt-brim layer and prologue area
  extents, matching Native.
- The same project with `brim_type=no_brim` has no belt-brim plan; its center
  remains the `(0,0)` default and matches Native.
- Flat-plate center production (auto-brim support expansion, defined brim boxes,
  multiple instances, and no-brim support fallback) keeps existing results.

## Deferred behaviour

- The center producer deferrals from
  `2026-12-05-first-layer-center-producer.md` remain: raft, compensated and
  painted brim, and nonzero multi-plate publication are unchanged.
- `first_layer_print_*` bounds and hull, adaptive bed mesh, head-wrap detect
  zone, `max_print_z`, and progress/wall ordering are unchanged.

## Failure modes

- Keeping the early `continue` when layer 0 lacks polygons skips the object and
  leaves the center at the zero default while Native includes the belt-brim
  apron.
- Merging only `by_layer` bands omits prologue areas, and merging only prologue
  bands omits per-layer areas.
- Translating belt-brim areas by the first-instance shift while building the
  local box and again in the copy loop double-shifts the center.
- Using every instance's shift for belt-brim areas diverges from
  `Print.cpp:3222-3224`, which uses the first instance only.
- Using `BeltBrimPlan` path bounds or rescaled coordinates instead of the scaled
  local `Band.areas` contour extents misplaces the object box.

## Verification

- Take the stock MK4 project, replace `machine_start_gcode` with a template that
  renders `first_layer_center_no_wipe_tower[0]` and
  `first_layer_center_no_wipe_tower[1]`, and slice with the CLI
  `--belt-printer=1` override. Compare the executable block from
  `; EXECUTABLE_BLOCK_START` through the first `;LAYER_CHANGE` line against
  Native, and confirm Native emits `;TYPE:Brim` in this auto-brim case.
- Repeat with `brim_type=no_brim` on the same project; confirm Native emits no
  `;TYPE:Brim` and compare the same start region for the zero center.
- Exclude the rest of the MK4 file because of the deferred progress and wall
  ordering differences. Run both cases in the official and seeded reference
  modes.
