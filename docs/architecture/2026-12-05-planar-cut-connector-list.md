# Planar Cut with an ordered connector list

Ares base: `300d0a7d80847fd0848b44aa244ea79c5df6ee3c`. OrcaSlicer v2.5.0:
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca rule

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3880–3904` appends manual entries to one
  `CutConnectors` vector. `:3479–3499,4070–4126` prepares each entry in order:
  keep a Dowel centered on the plane and double its height if prismatic, or
  shift a Plug or Snap by half its height along the cut normal. Choose the unit
  mesh from that entry's type, style and shape. Append a transformed negative
  source volume with its type and tolerances, name it `Connector-i` using the
  shared one-based sequence, and add the list length to the connector count.
- `src/libslic3r/CutUtils.cpp:316–368` traverses the source volumes once. It splits
  the solid and dispatches each unprocessed connector to `process_connector_cut`
  (`:100–166`) in sequence. A Plug copies the authored mesh for its upper hole
  and lower peg; a Snap uses a cylinder for its upper hole and retains the Snap
  mesh for its lower peg. The negative upper copies gain radial and axial
  tolerance plus the cut-face overlap; the positive lower copies do not
  (`:28–57`). A Dowel creates a positive pin from the untoleranced source with
  its rotation and Z offset cleared, and two tolerance-expanded negative tools
  clipped at `−0.05` and `+0.05` mm in the cut frame (`:59–97,137–166`).
- `CutUtils.cpp:267–289,399–414` returns upper, lower, then pins in Dowel encounter
  order. The halves keep the source object name. Plugs and Snaps keep
  `Connector-i` on each half; Dowel tools use `Connector-i_A` and `Connector-i_B`.
  Each pin keeps volume name `Connector-i` and object name
  `<source name>-Dowel-Connector-i`, using its position among **all** entries.
  `GLGizmoCut.cpp:3521–3539,3613–3637` retains both halves when connectors exist,
  creates pins if there are Dowels, and updates the shared cut identity.
- `src/libslic3r/Format/bbs_3mf.cpp:7883–7938,2718–2773,2317–2334` writes and
  restores `cut_information.xml` by one-based object ordinal and zero-based
  volume ordinal. Type and tolerances belong to each binding, not to the family.

This is one ordered rule for the list, not a rule per combination or list size.

## Included behavior

The existing horizontal `PlaterSession::cut_with_connectors` takes a nonempty
ordered list. Each entry is one of the previously ported Plug shapes and styles
(square or round, prism or frustum), a square prismatic Dowel, or a round Snap
with the existing default proportions. Apply the existing per-entry size and
finite-value validation, including Dowel depth per side. A list may contain
one kind, several kinds, or several entries of a kind; no common Plug shape or
style is required within this list. Reject invalid input without changing the
scene. The existing `plug`, `plugs`, `dowel`, `dowels`, `snap`, and `snaps` calls
keep their validation and result contracts.

Cut one solid volume in one instance. Require two nonempty halves; keep the
existing upper Place on Cut, lower Keep Orientation, bed drop, and source
plate membership. Keep the original-named solid first on each half, then one
volume per connector in list order. Upper connector volumes are all negative;
lower Plugs and Snaps are positive and lower Dowel tools are negative. Append
standalone Dowel pins only after both halves. Use distinct object and volume
IDs, independent of the shared cut identity.

Save, reopen and resave the complete Ares- or Orca-authored family without
changing the live scene during save. For `N` connectors and `D` Dowels, expect
one shared nonzero cut ID with `connectors_cnt=N` and `check_sum=2+D`. Each half
has the same ordered bindings for volume ordinals `1..N`, matching type and both
tolerances. The solid at ordinal `0` has no binding. Each pin is one positive
volume with an ordinal-`0` Dowel binding, matched in model order to the Dowel
subsequence of the half bindings. Use the existing archive fields. Preserve
existing handling of incomplete or unsupported families and unrelated volumes.

## Ares destination

- In `crates/ares-core/src/plater/cut/one_sided.rs` and `plater/cut.rs`, remove the
  general list's exact-two and both-Plug-and-Snap requirements. Add Dowel to the
  existing tagged connector input and validate individual entries before editing
  the scene. Keep the dedicated methods as input adapters only.
- In `crates/ares-core/src/project/domain/cut.rs`, replace the separate Ares paths
  for Dowel and one-sided cuts with **one** ordered per-entry dispatch after the
  existing solid split. Reuse the Plug and Snap materializers in
  `project/domain/cut/one_sided.rs` and the Dowel hole and pin materializers in
  `project/domain/cut/dowel.rs`. Replace the per-kind cut paths; do not wrap them,
  regroup the list by kind, or cut the solid more than once.
- `Project::install_cut` in `project/domain/cut.rs` and family validation in
  `crates/ares-core/src/project/cut_information.rs` derive identity and
  completeness from the full result topology rather than the first connector's
  kind. Match the halves and the Dowel pins by their bindings and volume types.
  Replace the fixed Snap and Dowel family-size limits with the list and pin
  counts, using the existing typed 3MF reader and writer.
- Extend the existing `connectors` payload in
  `crates/ares-wasm/src/plater/transform.rs` and
  `web/packages/ares-wasm-js/src/{protocol.ts,publicExports.ts}` with
  `{ kind: "dowel", value: CutDowel }`. Keep the numeric-Z Cut form, the same
  WASM and package entry points, and the option exclusions. The list cannot be
  combined with a dedicated connector field, either keep flag, explicit
  placement, `keepAsParts`, or an oriented plane.

Defer tilted connectors, multi-solid or multi-instance cuts, KeepAsParts with
connectors, contour and groove cuts, new connector styles or shapes, nondefault
Snap proportions, connector spin and placement or collision authoring, toolbar
Cut UI, editing or re-cutting existing families, and slicing the overlapping
assembly as a whole.

## Public verification

Use the pinned Orca cut-plane connector-list probe and
`tests/parity/planar-cut/cut-frustum.3mf` at bed Z `5` mm:

| Entry | Center (bed XY mm) | Radius (mm) | Depth (mm) | Radius / height tolerance (mm) |
|---|---|---:|---:|---:|
| Round prismatic Plug | `[136.75, 135]` | `1.5` | `1.5` | `0.25 / 0.5` |
| Square prismatic Dowel | `[133.5, 134]` | `1` | `1` per side | `0.125 / 0.25` |
| Round Snap | `[133.75, 138]` | `1.5` | `1.5` | `0.125 / 0.375` |

- **`plug-dowel-snap`**: upper and lower bindings `[0, 1, 2]` after the solid;
  the Dowel tools carry the `Connector-2_A` and `Connector-2_B` names and the pin
  object ends in `-Dowel-Connector-2`.
- **`dowel-snap-plug`**: upper and lower bindings `[1, 2, 0]`; the Dowel tools
  and pin use `Connector-1`. Keep all per-kind parameters fixed across the two
  cases. Both yield three objects and nine volumes with `connectors_cnt=3`,
  `check_sum=3`, and one Dowel pin binding at ordinal `0`.

Keep the named existing compatibility cases: `single-plug` and
`two-plug-prism` for Plug; `dowel-one` and `dowel-two` for Dowel; `single-snap`
and `two-snaps` for Snap; `plug-then-snap` and `snap-then-plug` for the ordered
Plug/Snap pair. Keep their original geometry, request forms, and output checks.

Call the public Cut interface and compare the ordered objects and volumes, names,
mesh data, part types, transforms, and plate membership. Check the exact ordered
sidecar bindings and tolerances on save, reopen and resave for families created
by Ares and by Orca. Isolate upper, lower and pin members by removing or skipping
all other members and compare the complete ordered plate G-code with both the
official and seed-0 Orca references. Compare each ordering against its own
reference using only the existing generator/timestamp normalization. Do not
sort build items, volumes, bindings, or toolpaths. Exercise empty, malformed,
invalid-entry and conflicting requests without scene changes.
