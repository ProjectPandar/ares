# Belt contoured toolpaths admission

## Source boundary

This slice admits the witnessed belt topology for OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`:

- `src/libslic3r/Print.cpp:3498-3508` dispatches the `posContouring` stage
  for objects that need it.
- `src/libslic3r/PrintObject.cpp:858-867` makes that decision when any
  printing region has `zaa_enabled`.
- `src/libslic3r/PrintObject.cpp:869-905` transforms the object mesh, grounds
  the indexed mesh, and calls `Layer::make_contour_z` for each layer after the
  first.

The Ares admission boundary is
`crates/ares-core/src/project_slice/belt.rs:184-189`. The existing belt
pipeline already emits the ordinary contour output; this slice changes only
the feature admission condition.

## Witness and evidence provenance

The earlier diagnosis is recorded in
`inbox/belt-remaining-gates-diagnosis.md`, under the `contoured_toolpaths`
row. Its generated inputs and paired probe comparison are retained in the
belt remaining-gates artifact directory, including the contoured and control
3MF inputs and the corrected-profile comparison. That diagnosis established
the upstream source boundary and the motion-count witness while the
admission check was temporarily bypassed.

This session's reproof uses the committed standard and stock paired
fixtures under `tests/parity/belt-contoured-toolpaths/`. Its generated paired
outputs and comparison records are summarized in
`inbox/contoured-toolpaths-session.md`; those artifacts distinguish the
current-session failing-first, fixed-tip, official, and seeded runs from the
reused diagnosis above. The stock runs require the pinned Orca resources
symlink at the test target's `resources` path. An earlier stock recheck without
that link showed a config gap and is recorded in the report as invalid, out of
scope, and not a parity result; the resource-backed corrected-profile control
matches fully before contouring.

## Included behavior

Admit exactly one topology:

- belt printer profile with the existing valid belt rotation and remap;
- one printable object with one model-part volume and one region;
- two printable instances of that same object, matching the witnessed
  belt placement;
- `zaa_enabled = 1` for that region, with the other settings unchanged from
  each parity configuration.

The contour-on test always slices its contour-off control as well. It proves
that the Native motion streams differ when contouring is enabled and then
requires complete generator-only byte equality between Native and Ares for
both standard and corrected stock fixture pairs. Each control and enabled
fixture differs only by `zaa_enabled` (and the contour displacement setting
required by the upstream configuration).

All existing belt admission checks remain in force: placement and print
sequence, volume shape, material usage, active purge, support, draft shield,
spiral mode, brim, rotation, and remap validation. No unrelated stock
configuration export is changed or normalized here.

## Deferred behavior

This slice does not generalize contour admission to multiple model volumes,
parameter or negative volumes, multiple objects or placements beyond the
witness, support/brim/purge combinations, or other belt rotations and remap
forms. It does not alter contour generation, mesh transformation, layer
construction, configuration export, or the existing rejection diagnostics for
those cases.

## Verification

The committed tests run through the public CLI parity harness under both the
official and seeded Native environments using the standard and corrected stock
parity configurations, with the pinned resources link present. Failing-first
tests fail on the current `belt_printer: contoured_toolpaths` rejection in
both lanes. The fixed tip requires Native/Ares complete-output equality for
each control and contour-on fixture, a differing Native motion stream within
each pair, and the existing belt broad-filter inventory with no regressions.
Static verification also includes formatting, native and WASM Clippy, and the
WASM check.
