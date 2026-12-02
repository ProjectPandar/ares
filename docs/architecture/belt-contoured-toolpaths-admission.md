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

This session's reproof uses the committed standard paired fixtures
`tests/parity/belt-contoured-toolpaths/contoured.3mf` and
`tests/parity/belt-contoured-toolpaths/control.3mf`. Its generated paired
outputs and comparison records are summarized in
`inbox/contoured-toolpaths-session.md`; those artifacts distinguish the
current-session failing-first, fixed-tip, official, and seeded runs from the
reused diagnosis above. The stock corrected-profile recheck is recorded there
as an independent out-of-scope configuration gap: at base `94e1b1aae`, the
control still differs before contouring because Native exports
`compatible_process_expression_group` (and `filament_retract_length_nc`),
while Ares does not. No stock fixture or comparator exception is part of this
slice.

## Included behavior

Admit exactly one topology:

- belt printer profile with the existing valid belt rotation and remap;
- one printable object with one model-part volume and one region;
- two printable instances of that same object, matching the witnessed
  belt placement;
- `zaa_enabled = 1` for that region, with the other settings unchanged from
  the standard parity configuration.

The contour-on test always slices its contour-off control as well. It proves
that the Native motion streams differ when contouring is enabled and then
requires complete generator-only byte equality between Native and Ares for
both standard fixtures. The control and enabled fixture differ only by
`zaa_enabled` (and the contour displacement setting required by the upstream
configuration).

All existing belt admission checks remain in force: placement and print
sequence, volume shape, material usage, active purge, support, draft shield,
spiral mode, brim, rotation, and remap validation. No unrelated stock configuration export is changed or normalized here. The
Native `compatible_process_expression_group` and
`filament_retract_length_nc` differences found in the stock control are
pre-existing out-of-scope gaps and remain visible in the paired report.

## Deferred behavior

This slice does not generalize contour admission to multiple model volumes,
parameter or negative volumes, multiple objects or placements beyond the
witness, support/brim/purge combinations, or other belt rotations and remap
forms. It does not alter contour generation, mesh transformation, layer
construction, configuration export, or the existing rejection diagnostics for
those cases.

## Verification

The committed tests run through the public CLI parity harness under both the
official and seeded Native environments using the standard parity
configuration. Failing-first tests fail on the current
`belt_printer: contoured_toolpaths` rejection in both lanes. The fixed tip
requires Native/Ares complete-output equality for the control and contour-on
fixtures, a differing Native motion stream between the pair, and the existing
belt broad-filter inventory with no regressions. Static verification also
includes formatting, native and WASM Clippy, and the WASM check.
