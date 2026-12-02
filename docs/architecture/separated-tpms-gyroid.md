# Connected-body origins for TPMS-D, TPMS-FK, and Gyroid

Match OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
when `separated_infills` changes the origin of TPMS-D (`tpmsd`), TPMS-FK
(`tpmsfk`), and Gyroid (`gyroid`). Printed paths and the sparse paths used to
anchor internal bridges must use the same origin.

## Upstream ownership

- `src/libslic3r/PrintConfig.hpp:141–170` admits all three patterns to
  `is_separable_infill_pattern`. `Fill/Fill.cpp:1017–1021` projects the region
  setting, excluding top solid and bottom surface roles. Multiline applies
  only to internal sparse infill. Keep the existing Rust grouping rules.
- `Fill/Fill.cpp:1307–1329` selects the connected body of the layer island
  with the greatest strictly positive area of intersection with the
  **original fill expolygon**, not with a contracted component or its
  bounds. `Layer::make_fills` (`1482–1486`) and
  `Layer::generate_sparse_infill_polylines_for_anchoring` (`1671–1674`)
  install that body's box per expolygon. With separation off or no positive
  match, use the whole-object box, centered at zero (`Print.hpp:403`).
- `Fill/FillTpmsD.hpp:34`, `Fill/FillTpmsFK.hpp:34`, and `Fill/FillGyroid.hpp:23`
  return `true` from `aligned_to_origin()`. `Fill/FillBase.cpp:131–147` first
  offsets in the original frame by `overlap - spacing / 2`, then subtracts
  the selected box center from each resulting component. The generator
  runs in that translated frame. After the generator rotates its paths
  back, `Fill::fill_surface` adds the box center to the output.

These generators do not take their phase from `direction.second`. TPMS-D
snaps the rotated component's bounds to its periodic grid
(`FillTpmsD.cpp:128–163`). TPMS-FK samples its implicit field over the padded
rotated bounds (`FillTpmsFK.cpp:141–162`). Standard Gyroid computes its wave
origin from the rotated bounds and retains the ten-spacing shift
(`FillGyroid.cpp:325–342,372–374`). Leave those calculations and the
multiline, clipping, joining, and connection order inside the generators.

## Rust boundary and exclusions

Reuse `LayerBodyBounds::when_separated` and `for_surface` in
`project_slice/prepare_infill/external_surfaces/body_bounds.rs`. Route the
selected center from `project_slice/fill_entities/generate.rs` through the
three pattern adapters (`tpms_d.rs`, `tpms_fk.rs`, and `gyroid.rs`) and from
`project_slice/prepare_infill/bridge_over_infill/sparse_anchoring` through
its dispatch and `tpms.rs` / `gyroid.rs` adapters. Select before offsetting;
translate after offsetting and before component generation; restore the
coordinate frame before publishing any path. Preserve each caller's current
overlap, including zero for sparse anchoring. Keep `fill_entities/surface.rs`
callers such as support ironing in their existing shared frame.

The existing adapters remain the Rust entry to the Orca generators; their
implicit zero origin becomes the whole-object case, not a second generation
path. Do not add new body discovery, change adaptive field construction or
optimized Gyroid math, revisit shared TPMS-FK padding, or alter other patterns
(including Cross Hatch), visible surface centering, or octree selection.

## Regression coverage

Use the synthetic sweep geometry: two disconnected 10 mm cubes in one mesh,
20% sparse density, adaptive infill disabled, standard Gyroid. For each
pattern, pair `separated_infills=0` and `1` at both `fill_multiline=1` and `2`,
changing only the separation option within each pair. Reuse the shared
TPMS-FK single- and double-line controls. The Native stream must retain the
requested pattern, emit nonempty sparse extrusion in each variant, and
change the sparse extrusion geometry when separation is enabled. Check that
both inputs also emit internal bridge extrusion and that its XY paths change
with the toggle; the same whole-file comparison covers the resulting bridge
paths and printed sparse infill.

Before changing production code, run the cases through the public slice API
and CLI against live official and seeded OrcaSlicer oracles. Confirm that the
shared controls match and the separated cases differ, then require all cases
and nearby separated/TPMS/Gyroid controls to match after the fix. Use the
existing whole-file comparison with only generator identity and timestamp
normalization; do not commit Native G-code.
