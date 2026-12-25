# Arachne infill wall overlap millimetre truncation

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `PerimeterGenerator::process_arachne` (`PerimeterGenerator.cpp:3117-3135`) computes the wall
  overlap via `scale_(overlap_opt.get_abs_value(unscale<double>(base_inset)))`, converting
  `base_inset` from scaled coordinates to millimetres (`unscale<double>`), multiplying by
  `percent / 100.0`, and truncating `scale_(...)` to `coord_t`.
- Multiplying `base_inset as f64` directly without the millimetre round trip can differ by one
  scaled unit (`1e-6 mm`) at float boundaries, shifting the Arachne infill offset delta.

## Port

| Upstream | Ares |
| --- | --- |
| `PerimeterGenerator::process_arachne` overlap inset | `project_slice::perimeters::arachne::walls` |

## Scope

- Included: `top_bottom_infill_wall_overlap` and `infill_wall_overlap` round-trip through
  `unscale` -> `percent / 100.0` -> `scale` before truncating to `i64`.
- Deferred: classic perimeter generator uses its own overlap calculation.
