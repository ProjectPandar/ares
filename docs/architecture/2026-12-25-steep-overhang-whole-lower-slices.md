# Steep overhang detection keeps whole lower slices (classic walls)

## OrcaSlicer boundary

- `src/libslic3r/PerimeterGenerator.cpp:87-123`: `detect_steep_overhang`.
  `:108` reduces the lower slices with
  `clip_clipper_polygons_with_subject_bbox(*lower_slices, extrusion_bboxs, true)`.
  The third argument selects the form that returns each polygon touched by
  the box complete (`ClipperUtils.cpp:93-95,140-159`). `:111-113` offsets the
  result by `threshold - 0.5 * extrusion_width`, which is negative for a
  threshold under half a line width, and `:115` takes `diff_pl`.
- `:191-192,203`: the classic caller in `traverse_loops` builds the box from
  the loop polygon and grows it by `SCALED_EPSILON`.
- `:470-491`: the Arachne caller groups paths by width and passes
  `get_extents(be_clipped)` without growing it.

Calls of the box prefilter in `PerimeterGenerator.cpp`:

| Line | Form |
| --- | --- |
| `:108` (`detect_steep_overhang`) | whole polygons (`true`) |
| `:209`, `:444` | point filter |
| `:857`, `:859`, `:873`, `:1142`, `:1710` | point filter |
| `:2770`, `:2772`, `:2781` | point filter |

## Rust boundary

- `perimeters/classic/perimeter_append/reorient.rs`: `detect_steep_overhang`
  used the point filter on the bare loop box. The filter drops the points of
  a lower contour outside the box and joins the rest with a chord. A negative
  offset moves that chord into the box, so the loop left the offset area on
  every layer and was always reported steep. It now grows the box by
  `SCALED_EPSILON` and keeps whole polygons.
- `perimeters/arachne/steep_overhang.rs` already calls the whole-polygon
  form on the unexpanded group box (`:470-491`). No change.
- `perimeters/arachne/traverse/overhang.rs` is the `:444` call (point
  filter). No change.

## Included and deferred

Included: the box and the clip form of the classic call.
Deferred: nothing adjacent is changed; the fuzzy-skin branch (`:194-200`)
and `reorient_perimeters` stay as they are.

Verification: `sweep_parity/large_models/steep_overhang.rs` compares the
complete output for `extruder_idler.obj` with `overhang_reverse=1` and
`overhang_reverse_threshold=0.1` against Native.
