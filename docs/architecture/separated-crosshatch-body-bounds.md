# Separated Cross Hatch body bounds

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects a
connected-body bounding box for each fill expolygon in `Fill.cpp:1307–1329`.
The same selection is applied to printed infill at `Fill.cpp:1482–1486` and
to sparse anchor generation at `Fill.cpp:1671–1674`. `infill_body` chooses the
body whose layer island has the greatest positive overlap with the expolygon;
the whole-object box remains the fallback.

`FillCrossHatch::_fill_surface_single` (`Fill/FillCrossHatch.cpp:165–230`)
is an origin-aligned filler. Its base `Fill::fill_surface`
(`Fill/FillBase.cpp:131–153`) translates each offset expolygon by the selected
box center before dispatch and translates generated paths back afterward.
Cross Hatch then rotates the shifted expolygon, aligns its lattice to the
rotated contour box (`FillCrossHatch.cpp:194–211`), generates the repeat or
transition phase (`:28–176`), applies multiline expansion, clips, filters
short paths and chains them (`:213–230`). Ares already ports the pattern,
phase, multiline, clipping and chaining in `fill/cross_hatch.rs`; its current
entry instead aligns from the expolygon contour without the selected body
center.

## Ares destination boundary

The existing `LayerBodyBounds` seam in
`project_slice/prepare_infill/external_surfaces/body_bounds.rs` is reused
unchanged. `project_slice/fill_entities/generate.rs` will pass the object box
and `body_bounds.when_separated(fill.params.separated_infills)` into the
Cross Hatch materializer, and
`project_slice/prepare_infill/bridge_over_infill/sparse_anchoring/arms.rs`
will pass the same selected-bound context into sparse Cross Hatch anchors.
`fill_entities/crosshatch.rs` and `fill/cross_hatch.rs` will apply the selected
box center at the existing Cross Hatch boundary, preserving the current
pattern implementation and its local geometry operations. No shared helper
is added outside the Cross Hatch module without a new decision.

The implementation must preserve the source distinction between the selected
box and the expolygon used for clipping: shift the input into the selected
box-centered frame before the origin-aligned generator, then restore output
coordinates after generation. Separation disabled, no matching body, and
non-Cross-Hatch patterns retain the existing whole-object behavior.

## Included behavior

- Sparse Cross Hatch with `multiline=1` and `multiline=2`.
- The public API and CLI routes.
- One two-disconnected-cube mesh with shared-body controls and
  `separated_infills` enabled cases, using the existing separated-pattern
  sweep fixture family.
- A passing control that exercises the same Cross Hatch path without
  separation, plus complete Native/API/CLI output comparison.
- Printed infill and sparse anchor generation through the two existing
  Cross Hatch dispatch boundaries.

The failing-first test set contains both multiline values, both shared and
separated cases, and one passing control. It keeps the full-output comparator;
no coordinate filtering or motion normalization is introduced.

## Deferred behavior

This slice does not change other infill patterns, body-bound preparation,
connected-body matching, Cross Hatch phase constants, spacing, multiline
arithmetic, clipping, chain ordering, support ironing, processor output,
shared geometry helpers, or comparator behavior. It does not port upstream
undefined behavior. The 247-case broad infill baseline is a later verification
against the exact name-diffed selected set, not a new implementation surface.

## Verification

At the final clean tip, run the focused official and seeded API/CLI matrix
against Native, then run the broad infill filter and name-diff its selected
IDs against the 247-case baseline. Require identical selected names, no
removed or skipped cases, and no unrelated pass-to-fail changes. Run
`cargo fmt --check`, workspace all-target Clippy with warnings denied, and the
WASM check. Native outputs remain external evidence only.
