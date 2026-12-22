# Generated wipe-tower bottom geometry and all-wall validation

Source boundary: OrcaSlicer `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/Print.cpp:7204–7250::WipeTowerData::construct_mesh` and
`Print.cpp:5628–5644` (`_make_wipe_tower` exact generated-footprint check),
plus `src/libslic3r/GCode/WipeTower2.cpp:2157–2188` (`get_wipe_tower_cone_base`
and `cone_base_polygon`).

`project_slice/gcode_emit/wipe_tower/geometry/bottom.rs` currently validates
only Type1 rib towers and substitutes an asymmetric non-rib polygon. This
slice ports the three `construct_mesh` bottom branches into
`Data::bottom_polygon` and enables the exact post-generation check for every
tower/wall type:

- Rectangle/non-rib (`!is_rib || rib_length < EPSILON` with no cone): the
  body box `(0,0)..(width,depth)` is spread by `brim_width` on all four sides
  (`[-brim,-brim]..[width+brim,depth+brim]`), with the same scaled point
  truncation as the source.
- Type2 cone (`wipe_tower_wall_type == Cone` and `cone_angle > EPSILON`, when
  not rib or `rib_length < EPSILON`): build `cone_base_polygon` from the
  existing `cone_base` radius/x-scale math (body box union 40-sample base
  ellipse using `Point::new_scale`), then offset by `brim_width` with the
  source's miter offset.
- Rib: existing `rib_section` + optional `fillet_wall` rounding, brim offset,
  and translate by `scaled(rib_offset)`.
- `validate_printable_bottom` no longer gates on Type1/Rib. It uses the
  constructed bottom (including rib offset), applies
  `Polygon::rotate(deg2rad(rotation_angle))`, translates by the selected tower
  XY plus plate origin scaled with the source rounding, and runs the existing
  shared-printable `diff` rejection and bed-exclude intersection rejection.
  The rejection family and strings stay unchanged.

Ares destination: `wipe_tower/geometry/bottom.rs` and the new cone-base
helper in `wipe_tower/geometry/cone.rs` (or a sibling within the same module).
No configuration or pipeline API changes.

Included: all three bottom branches, `construct_mesh` empty-size early return,
post-generation printable and legacy bed-exclude checks for Type1/Type2 and
rectangle/rib/cone walls. Deferred: rendering meshes (`real_*_mesh`), GUI
mesh data retention, full collision-volume bed-exclusion semantics in
`_make_wipe_tower` (existing legacy `bed_exclude_area` check remains), and
mixed-filament `wipe_tower_filament` guard already covered separately.

Verification: public Native-backed tests patching a committed fixture at
runtime so a non-rib/auto-brim tower passes pre-slice body checks but its
generated bottom escapes the printable area; Native rejects while Ares must
match after the fix. Include rib/cone controls and compare exit, streams,
result JSON and absence/presence of G-code.
