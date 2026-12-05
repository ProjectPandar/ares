# Planar Cut with ordered Plugs and Snaps

Ares base: `71891199748ff63dcdaec006057d1c6651efe6b0`. OrcaSlicer pin:
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Orca ownership

- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2413–2417,2451–2456,3880–3904` changes selected
  connector types and appends manual entries to one ordered `CutConnectors` vector.
  `:3479–3499,4070–4126` shifts each one-sided entry half its depth along the cut normal,
  makes its unit mesh, appends a transformed source volume, and increments the connector
  count by the list length. Neither insertion nor application groups entries by type or
  caps the number of Snaps. `:3521–3538` derives the checksum from the retained objects.
- `src/libslic3r/CutUtils.cpp:316–368` splits the solid and dispatches connector volumes in
  source order. `:100–136` copies the Plug mesh or makes a cylindrical Snap hole for the
  upper half and copies the authored peg to the lower half. `:28–57` expands only the hole
  for radius tolerance, height tolerance and the 0.05 mm overlap. `:404–408` adds separate
  objects only for Dowels; retaining both halves of a Plug/Snap cut leaves two objects.
- `src/libslic3r/Format/bbs_3mf.cpp:7883–7944,2718–2773,2317–2334` persists the shared
  identity and each connector's type and tolerances under its zero-based volume ordinal
  and one-based object ordinal. The connector records have no family-wide type field.

## Public Cut interface

Add `PlaterSession::cut_with_connectors(target: (usize, usize), z: f64,
connectors: &[CutOneSidedConnector]) -> Result<(), SliceError>` in `ares-core` and expose
`CutOneSidedConnector::{Plug(CutPlug), Snap(CutSnap)}`. The list must contain at least one
Plug and at least one Snap, in any order. There is no additional Snap-count limit: the
mixed list accepts three or more Snaps just as the Orca one-sided dispatch does. Keep
`plug`, `plugs`, `snap`, `snaps`, `dowel`, and `dowels` and their existing contracts,
including the exact pair required by the homogeneous `snaps` request.

Reuse the existing connector inputs. Centers are bed XY in millimetres, radius and
one-sided depth are positive finite, and tolerances are finite and nonnegative. Plug
entries share one already supported shape/style; Snaps are round with default space
`0.3` and bulge `0.15`. All entries use zero spin and already valid positions. Accept
one horizontal cut through one solid volume and instance that yields two nonempty
halves. Reject an invalid request without changing the scene. Preserve source plate
membership, upper Place on Cut, lower Keep Orientation, and the existing bed drop.
Keep the solid first on each half, then append one upper negative hole and one lower
positive peg per input entry as `Connector-1` onward, with distinct volume IDs. Do not
sort the list or split the solid separately for each kind.

In the browser package, add the tagged values and the numeric-Z `CutArgs` form below.
WASM deserializes the same `connectors` array in the existing Cut options JSON; the
transport and exported WASM function signatures stay unchanged.

```ts
export type CutOneSidedConnector =
  | { kind: "plug"; value: CutPlug }
  | { kind: "snap"; value: CutSnap };

// New CutArgs branch:
[object: number, instance: number, z: number,
 result: { connectors: readonly CutOneSidedConnector[] }]
```

The `connectors` result is mutually exclusive with `plug`, `plugs`, `snap`, `snaps`,
`dowel`, `dowels`, `keepAsParts`, either keep flag, `placement`, and an oriented `plane`.
Express exclusion in `CutArgs`/`PlaterEdit` and reject conflicting raw JSON options in
WASM before calling the core. An empty or single-kind `connectors` list is invalid;
use the existing homogeneous request for one kind.

## Complete mixed families

Save and reopen the two halves as one complete family with one instance each, a shared
nonzero `cut_id`, `check_sum=2`, and `connectors_cnt=N` for `N` input entries. The solid
at ordinal 0 has no connector binding. Each half has all `N` bindings at consecutive
ordinals `1..=N`, with type `0` for Plug and `2` for Snap. The corresponding ordinal
must have the same type and both tolerances on each half, regardless of the type at
ordinal 1; the bindings may differ across ordinals. One half has a solid then `N`
negative volumes, the other a solid then `N` model parts. Use the actual record count
for mixed families, including those with more than two Snaps. A missing half or
mismatched ordinal record makes the family incomplete.

Save leaves the live scene unchanged. Reopen and resave a complete Ares- or Orca-authored
family with the same identity, part types, volume order, transforms and bindings. No
archive fields change. Preserve the existing handling of homogeneous families, Dowels,
unsupported cut information, and standalone negative volumes.

## Ares destinations

- `crates/ares-core/src/plater/cut.rs` and `plater/cut/one_sided.rs`: expose the new
  request and validate the list before the edit. Reuse the existing per-entry sum type
  and ordered dispatch. `project/domain/cut.rs` and `project/domain/cut/one_sided.rs`
  split once, make the ordered pairs with the existing meshes and placement, and assign
  the shared identity. The existing calls are adapters to this one-sided path.
- `crates/ares-core/src/project/cut_information.rs` owns complete-family validation for
  save and reopen. Check one-sided bindings by ordinal and the two-half topology rather
  than requiring that all records have the first entry's kind. Reuse current load/export
  and the typed 3MF reader and writer.
- `crates/ares-wasm/src/plater/transform.rs`,
  `web/packages/ares-wasm-js/src/protocol.ts`, and `publicExports.ts` expose the mixed
  option and type through the existing Cut transport.

Defer mixed-in Dowels, differing Plug shapes or styles within a list, tilted-frame
connectors, nondefault Snap proportions, placement and collision authoring, editing
or re-cutting a saved family, the toolbar Cut UI, and slicing an overlapping assembly.

## Public verification

`ARES_ORCA_CUT_PLUG_SNAP_BIN` points to the pinned Orca plane-cut probe with modes
`plug-then-snap`, `snap-then-plug`, `single-plug`, and `single-snap`.

- Use `tests/parity/planar-cut/cut-frustum.3mf` at bed Z `5`, round/prismatic Plug at
  `[136.75, 135]`, and round Snap at `[133.75, 138]`. Both use radius and depth `1.5` mm.
  Plug radius/height tolerances are `0.25/0.5` mm; Snap tolerances are `0.125/0.375` mm.
  Keep these inputs fixed by kind for both orderings and the two singleton controls.
- In browser package E2E, call public `PlaterSession.cut` and compare the live ordered
  volumes, mesh data, transforms and plate membership with Native. Inspect exported 3MF
  part types and `cut_information.xml` for the exact ordered `[0, 2]` / `[2, 0]` bindings
  and tolerances, shared identity, checksum and count. Save, reopen and resave Ares- and
  Orca-authored complete families without rearranging or changing the scene during save;
  compare reopened geometry with Native readback of the same saved bytes. Keep both
  singleton controls (`connectors_cnt=1` with binding at ordinal 1).
- Slice plate 1 with each half isolated by dropping the other member from the public
  session or skipping its loaded identify ID in Native. Compare exact ordered G-code
  with official and seeded Orca (seed 0), using only the existing timestamp normalization.
  Compare each ordering against its own Native reference, not the other ordering.
- Exercise empty, single-kind, conflicting-option and invalid-entry requests without
  scene changes, and verify the public Cut/save/reopen path preserves a mixed list with
  at least three Snaps without inheriting the homogeneous pair limit. Keep existing
  connector and connector-free cases unchanged.
