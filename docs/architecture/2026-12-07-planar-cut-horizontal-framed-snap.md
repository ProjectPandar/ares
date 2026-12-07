# Planar Cut: Snap entries on horizontal cut frames

Ares base: `5bacd2d51eaf6dc241061209f2f178d3934bc7ba`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
This supersedes the horizontal-frame Snap restriction retained in
[the tilted ordered connector slice](2026-12-07-planar-cut-tilted-ordered-connectors.md)
and [the oriented Plug slice](2026-12-07-planar-cut-oriented-plug-admission.md).

## Upstream contract

`OrcaSlicer/src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3270–3299` checks each
connector against the cut contour, object bounds and other connectors;
there is no single-Snap restriction for horizontal normals.
`apply_connectors_in_model` and `get_cut_matrix` (`:3479–3518`) use the
same rotation for the connector and plane and offset one-sided tools by
half their depth along the normal. `apply_cut_connectors` (`:4104–4123`)
creates and transforms one tool per entry in order. A normal parallel to
bed Z does not remove the in-plane rotation from the cut frame.

`Cut::perform_with_plane` (`OrcaSlicer/src/libslic3r/CutUtils.cpp:316–368`)
dispatches unprocessed connector volumes individually in encounter order.
`process_connector_cut` (`:100–136`) keeps a negative tool on the upper
half and a model part on the lower half for both Plug and Snap. The
upper Snap tool uses a cylindrical mesh with the authored transform and
hole tolerance; the lower copy retains the authored Snap mesh. The
cut-object clone (`OrcaSlicer/src/libslic3r/Model.cpp:2117–2126`) does not
filter connector kinds or counts. This slice ports the cut path, not the
gizmo's interactive placement checks.

## Ares runtime boundary

`PlaterSession.cut(object, instance, frame, { connectors })` admits an
otherwise valid ordered list containing a Snap also when the frame normal
is parallel to bed Z. In `crates/ares-core/src/plater/cut/one_sided.rs:93–104`,
remove the temporary horizontal-normal single-entry restriction. Use the
existing per-entry validation and ordered assembly for both horizontal and
tilted frames; do not add an identity/yaw exception or convert the request
to numeric-Z. Keep each frame's rotation in the existing geometry
path (`crates/ares-core/src/project/domain/cut/oriented.rs:39–99`).

Preserve nonempty-list validation, per-entry dimensions and tolerances,
proper orthonormal frame and finite on-plane XYZ checks (within `1e-9 mm`),
existing target/option exclusions and atomic installation. Preserve
numeric-Z admission and behavior, connector profiles, placement, WASM
wire shape, and the archive format. This slice does not add connector
shapes, nondefault Snap proportions, local spin, size or tolerance clamp
changes, new placement modes, or multi-solid or multi-instance cuts.

## Witnesses and controls

Use `tests/parity/planar-cut/cut-frustum.3mf`, with one solid and one
instance. Keep both halves, with upper Place on Cut and lower Keep
Orientation. Both operations use an explicit frame centered at
`[135.5, 136, 5]` mm and the following ordered entries with zero local spin:

| Entry | Bed XYZ (mm) | Radius / depth (mm) | Radial / axial tolerance (mm) |
| --- | --- | --- | --- |
| Round prismatic Plug | `[133.75, 137.75, 5]` | `1.5 / 1.5` | `0.25 / 0.5` |
| Default round Snap | `[137.25, 134.25, 5]` | `1.5 / 3` | `0.25 / 0.5` |

The witnesses are the identity frame and a +12° rotation about bed Z.
For each, Native produces two objects of three volumes each: a solid and
two negative tools on the upper object, and three model parts on the
lower. The cut family retains a shared nonzero ID, checksum `2`,
connector count `2` and ordered volume-ordinal/kind bindings `(1, 0)`
and `(2, 2)`, with the input tolerances. Use separate Native receipts for
the two rotations, not identity geometry or G-code as a yaw expectation.

Convert the valid mixed identity-frame rejection in
`web/e2e/planarCutTiltedSnap.spec.ts` into the identity witness. Retain its
malformed-XY and off-plane rejections. Use a single framed Snap and the
existing ordered connector cases as passing controls, including the
already-supported tilted list and numeric-Z ordered pair. Do not
extrapolate geometry parity to unmeasured permutations or connector sets.

## Verification

- Run the exact Native cut and corresponding lane comparison for each
  witness in official and seeded modes. Before implementation, both
  Native-positive requests fail in Ares at `a framed Snap must be the
  only connector`, with the scene and saved archive unchanged. The
  singleton and existing ordered controls remain positive. A missing
  reference or an unrelated failure does not establish the mismatch.
- Run the same witnesses after implementation. Compare ordered live and
  first-save geometry (indexed local meshes, transforms, volume types,
  placement and plate membership) with the corresponding Native receipt.
  Compare reopened geometry and verify family bindings and identity
  retention on save/reopen; do not compare independently allocated IDs
  or ZIP bytes across engines.
- Isolate each upper and lower member and compare the entire G-code stream
  against the corresponding independently Native-authored member in both lanes,
  with only the existing generator/timestamp normalization. Keep the
  singleton, ordered connector and invalid-input controls passing.
