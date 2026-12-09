# Planar Cut with a tilted mixed Plug and Snap list

Ares predecessor: `5ddab320c09e3164c590ec08af71877a8a4e382d`.
OrcaSlicer v2.5.0: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Gap and upstream boundary

The accepted tilted connector-list path supports a singleton framed round Snap,
plus the already supported tilted Plug and Dowel entries, but rejects a valid
framed list that mixes a Plug and a Snap. This slice ports that missing mixed
case without introducing a second oriented-connector transport or changing the
numeric-Z APIs.

The upstream boundary is the connector traversal and materialization in:

- `src/libslic3r/CutUtils.cpp:100-166`, where
  `process_connector_cut` handles each connector volume by its type. Plug and
  Snap volumes are retained on the requested halves; the Snap upper-side
  connector is represented by the Native negative cylindrical hole and its
  lower-side connector remains a model part.
- `src/libslic3r/CutUtils.cpp:316-367`, where
  `Cut::perform_with_plane` walks the model volumes once and dispatches every
  unprocessed connector through the same cut matrix. The traversal has no
  mixed-kind exclusion and preserves source order.
- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3479-3499`, where the GUI applies the
  cut-frame rotation to each manual connector, shifts every non-Dowel connector
  by half its height along the plane normal, and preserves the connector
  vector's encounter order.
- `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:4092-4123`, where the GUI selects the
  Snap or Plug mesh, materializes one negative volume per connector in input
  order, applies the frame-aligned transform and tolerances, and increments
  the connector count by the complete list length.

The GUI remains an input-producer reference. This slice ports the behavior at
the existing Ares frame-scoped ordered-list API boundary.

## Ares seam and public boundary

The existing public request is already the correct transport:

```ts
await session.cut(object, instance, plane, {
  connectors: [
    {
      kind: "plug",
      value: {
        center: [plugX, plugY, plugZ],
        shape: "circle",
        style: "prism",
        radius: 1.5,
        depth: 1.5,
        radiusTolerance: 0.25,
        heightTolerance: 0.5,
      },
    },
    {
      kind: "snap",
      value: {
        center: [snapX, snapY, snapZ],
        radius: 1.5,
        depth: 1.5,
        radiusTolerance: 0.125,
        heightTolerance: 0.375,
      },
    },
  ],
});
```

The list remains nonempty, ordered, frame-scoped and mutually exclusive with
dedicated connector fields, keep flags, placement and `keepAsParts`. Each XYZ
center must be finite and lie on the supplied frame within the existing
`1e-9 mm` signed-distance tolerance. The two supported list orders are both
part of this slice:

1. `Plug, Snap`
2. `Snap, Plug`

Both entries retain their existing dimensions, tolerances, default round Snap
mesh proportions, and zero local spin. No shape or proportion selector is
added.

The direct Rust seam is the existing validation in
`crates/ares-core/src/plater/cut/one_sided.rs:99`. The guard currently rejects
a list longer than one whenever it contains `CutOrientedConnector::Snap`,
with `a framed Snap must be the only connector`. Remove only the mixed
Plug/Snap exclusion needed for this slice, while retaining the explicit
multi-Snap policy described below. The ordered materialization pass remains in
`crates/ares-core/src/project/domain/cut/oriented.rs:39-69`: it enumerates the
list, creates connector names from encounter order, and dispatches Plug and
Snap through their existing per-kind volume builders. The framed decoder in
`crates/ares-wasm/src/plater/transform/cut.rs:69-117` already decodes XYZ
entries and hands the ordered list to `cut_with_oriented_connectors`.

There is no parallel legacy oriented path. Numeric-Z dedicated and list forms,
the singleton framed Snap, and existing framed Plug/Dowel behavior retain
their current request shapes and semantics.

## Included behavior

Include exactly one solid and one instance cut with two entries in one proper
non-horizontal frame:

- one round prismatic Plug;
- one default round Snap;
- either encounter order, with no re-sorting by kind;
- both retained halves, using the existing default placement;
- existing live materialization, Save Project, reopen and resave behavior;
- the existing ordered family metadata, connector ordinals, tolerances and
  upper/lower volume types;
- isolated upper and lower member slicing against both pinned Native lanes,
  using the established output normalization only.

The Plug and Snap each produce one upper negative hole and one lower model-part
connector. The expected live topology is two objects and six volumes: each
object contains its solid plus its two ordered connector volumes. No detached
Dowel pin is created. The Plug and Snap records retain their own kind and
per-entry tolerances; ordinal names and archive entries follow the requested
order. Reopening must preserve that order and the complete family identity.

The Native witness uses `tests/parity/planar-cut/cut-frustum.3mf`, plane center
`[135.5, 136, 5]`, and a `+12°` rotation about bed Y. Use the on-plane Plug
center `[136.75, 135, 4.734304297912472]` and Snap center
`[133.75, 138, 5.371973982922539]`, radius/depth `1.5/1.5`, Plug tolerances
`0.25/0.5`, and Snap tolerances `0.125/0.375`. The two order cases use the
same two physical connector points and dimensions; only list order changes.
The Native probe already demonstrates two objects and six volumes for the
mixed tilted request.

## Multi-Snap policy

A list containing two or more framed Snap entries remains **deferred and
rejected without mutation**. This slice removes only the unnecessary
Plug+Snap restriction; it does not widen the framed Snap contract to multiple
Snaps. The reason is scope: homogeneous multiple-Snap persistence
and ordered-family behavior are a separate connector-list slice, and combining
that archive/materialization expansion with mixed tilted Plug/Snap would make
the first mixed-kind fix depend on an unverified multi-Snap family. Keep the
existing `a framed Snap must be the only connector` diagnostic for any framed
list containing more than one Snap, including `Snap, Snap` and
`Plug, Snap, Snap`.

The test must retain a no-mutation rejection for a two-Snap framed list so the
boundary is explicit. It must also retain the existing malformed, wrong-arity,
off-plane and mutual-exclusion controls.

## Compatibility controls and deferred behavior

The following existing controls are mandatory and must remain byte-equal to
their accepted-stack behavior, including saved-project bytes and isolated
member G-code where those controls already compare bytes:

- the singleton **Tilted round Snap** case in
  `web/e2e/planarCutTiltedSnap.spec.ts`, including its Save Project/reopen
  path;
- the tilted **Plug list** controls in
  `web/e2e/planarCutTiltedConnectorList.spec.ts`, including both
  `Tilted Dowel then Plug list` and `Tilted Plug then Dowel list` control
  families and their save/readback checks.

Also preserve numeric-Z Plug, Snap and Dowel behavior, the existing singleton
framed Plug/Dowel behavior, horizontal mixed-list behavior, and all existing
scene-unchanged rejection assertions. A changed control byte is a regression,
not a new expected value.

Defer:

- two or more framed Snaps and mixed lists with multiple Snaps;
- three or more tilted connectors or additional mixed kind combinations,
  including Dowel+Snap;
- nondefault Snap bulge or space proportions;
- alternate Plug shapes/styles, local Z spin, GUI authoring and collision
  checks;
- alternate placement/keep modes, multiple solids or instances, re-cutting,
  and slicing the overlapping assembled result as one object;
- new archive formats or a second public transport.

## Destination and implementation constraints

- Reuse `CutOrientedConnector` and the existing ordered dispatch. Do not add a
  legacy single-entry branch or a separate mixed-connector operation.
- Keep the per-kind frame transform, one-sided Snap hole/jaw materialization,
  Plug mesh/materialization, naming and atomic scene installation unchanged.
- Update the framed-list validation and any complete-family recognition needed
  for exactly two mixed entries, while retaining the explicit multi-Snap
  rejection and existing homogeneous behavior.
- Preserve connector order through live scene, archive metadata, reopen and
  isolated slicing. Do not sort entries or compare only aggregate counts.
- A validation or unsupported-request failure must leave the scene unchanged.

## Verification plan

The tests-only slice must add focused public-packages cases for both ordered
lists, each compared against the pinned Native receipt for live scene, saved
archive, reopen and isolated-member output in official and seeded lanes. Each
case must assert the ordered connector names/types/transforms, upper/lower
volume kinds, per-entry tolerance records, and the two-object/six-volume
topology. The test must include the reverse order as a separate Native case,
not as a permutation-only assertion.

It must retain the named singleton tilted Snap and tilted Plug list controls
as byte-equality checks, plus no-mutation controls for two Snaps, malformed or
wrong-arity centers, off-plane centers, and forbidden option combinations.
Production changes must follow the existing spec → tests-only → code-only
sequence. Complete verification remains the PR/Merge Queue CI requirement;
local focused validation uses CPUs 16–19 and does not start a whole-suite run.
