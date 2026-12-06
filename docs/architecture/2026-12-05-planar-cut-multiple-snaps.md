# Planar Cut with two ordered round Snaps

Ares base: `e0e6013ded569bd15342edb40014b53521f11a9f`. OrcaSlicer pin:
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca boundary

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3479–3499` shifts each manual Snap by half its
  depth along the cut normal. `:4092–4123` uses `its_make_snap` for the peg, appends
  one transformed volume per entry in input order, names the volumes `Connector-1`
  onward for a fresh cut, and adds the list length to `connectors_cnt`.
- `src/libslic3r/CutUtils.cpp:348–368` splits the solid and dispatches each connector
  in volume order. `:100–136` makes an upper negative cylinder and copies the Snap
  mesh to the lower half as a model part. `:28–57` applies radial and height tolerance
  and 0.05 mm overlap to the upper hole only. `:404–408` appends standalone pins only
  for Dowels.
- `src/libslic3r/ObjectID.hpp:147–161` initializes a fresh cut with checksum 1 and
  connector count 0. `GLGizmoCut.cpp:3521–3538` adds the number of additional result
  objects to the checksum. Two Snaps leave two results: `check_sum=2`, `connectors_cnt=2`.
- `src/libslic3r/Format/bbs_3mf.cpp:7883–7944` writes the shared identity and connector
  records using one-based object and zero-based volume ordinals. `:2718–2773,2317–2334`
  reads and restores those bindings. `src/libslic3r/Model.hpp:262–288` defines Snap
  as type `2` and supplies the default space and bulge proportions.

## Ares contract

Accept `snaps` with exactly two ordered `CutSnap` entries for one horizontal cut
through one solid volume and one instance. Both are manual round Snaps with zero spin
and the existing default space (`0.3`) and bulge (`0.15`). Each entry gives an
already-valid bed-space center, positive finite radius and depth, and finite
nonnegative tolerances. `snaps` is mutually exclusive with `snap`, other connector
options, a tilted frame, keep or placement overrides, and `keepAsParts`. Reject an
invalid list or conflicting options without changing the scene. Preserve the singular
`snap` request and its one-Snap geometry and persistence behavior.

Split the source solid once, retain both nonempty halves on the source plate, and reuse
upper Place on Cut, lower Keep Orientation, and solid-based bed drop. The upper object
has the solid followed by two negative holes; the lower has the solid followed by two
positive pegs. Both append `Connector-1` and `Connector-2` in input order with distinct
volume IDs. There is no separate pin and no change to the primary solid meshes.

Save, reopen, and resave a complete Ares- or Orca-authored family without losing its
parts or bindings. Both objects share a nonzero cut ID, `check_sum=2`, and
`connectors_cnt=2`. Each has `type=2` records at volume ordinals `1` and `2` carrying
the tolerances for the corresponding Snap; the two halves agree per ordinal, but the
ordinals may differ. Reopen preserves the ordered part types and their placement.
Save does not mutate the live scene. Keep existing Plug, Dowel, and unsupported cut
information handling unchanged.

## Rust, WASM, and TypeScript destinations

- `crates/ares-core/src/plater/cut.rs` adds `PlaterSession::cut_with_snaps`, which
  validates the pair before the edit. `crates/ares-core/src/plater/cut/one_sided.rs`
  passes the ordered entries through the existing one-sided connector iterator.
- `crates/ares-core/src/project/domain/cut.rs` and
  `crates/ares-core/src/project/domain/cut/one_sided.rs` already split once, append
  each connector pair in order, and use the connector count when assigning the
  shared identity. Reuse this path and the existing Snap meshes and transforms.
- `crates/ares-core/src/project/cut_information.rs` extends the complete Snap family
  check to two ordered records per half. Reuse the typed 3MF reader and writer and
  existing project load and scene export; no new archive fields are needed.
- `crates/ares-wasm/src/plater/transform.rs` deserializes and dispatches the mutually
  exclusive `snaps` option through the existing Cut options JSON.
  `web/packages/ares-wasm-js/src/protocol.ts` extends `CutWithConnector` with the
  pair of existing `CutSnap` values; `CutArgs` and `PlaterEdit` reuse the Cut transport.

Defer mixed kinds, Snap lists longer than two, other profiles, proportions, or frames,
interactive placement and collision policy, editing or re-cutting a saved family,
and slicing the overlapping whole assembly.

## Public checks

Use `tests/parity/planar-cut/cut-frustum.3mf` at bed Z 5 mm with centers
`[136.75, 135]` and `[134.25, 137]`, radius/depth 1.5 mm and radius/height tolerances
0.25/0.5 mm. Keep the first as the single-Snap control. The probe environment needs
`ARES_ORCA_CUT_MULTIPLE_SNAPS_BIN` pointing to the pinned Orca plane-cut probe.

Compare the ordered live volume kinds, transforms, vertex and index data, and plate
membership to Native. Inspect saved archive part types, shared identity and both
ordinal bindings. Reopen and resave both Ares- and Orca-authored complete families;
compare reopened geometry to Orca readback of the same saved bytes. Exercise distinct
tolerances to verify the ordinal bindings. Confirm invalid list length and conflicting
options leave the scene unchanged.

Slice each half separately without arranging or moving it. Compare exact ordered
plate 1 G-code against official and seeded Orca (seed 0), using only the existing
G-code timestamp normalization. Keep the existing one-Snap control and Cut cases.
