# Plugin hooks and shared-clone geometry reuse

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) detects equal
print objects in `Print::process` (`Print.cpp:3314-3380`) and excludes the
shared clones from slicing, perimeter generation, infill, ironing, contouring,
support generation and overhang lift detection (`Print.cpp:3427-3551`). The
shared clones only mark those steps done; `hook_after` (`Print.cpp:3420-3423`)
never dispatches a slicing-pipeline hook for them. After the per-object steps,
`copy_layers_from_shared_object` (`Print.cpp:3155-3179`) and
`copy_layers_overhang_from_shared_object` (`Print.cpp:3182-3192`) give each
clone the representative's layers (`Print.cpp:3590-3592`).

Ares shares clone geometry in `crates/ares-core/src/project_slice/shared.rs`
(`SharedLayout`). Geometry stages run once per representative geometry slot,
and `expand_island_order` inserts the clones back after island ordering and
before curl estimation, seam placement, simplification and emission.

The plugin interface (ARD-0112) dispatches object hooks once per recomputed
print object, not once per placed copy, and does not dispatch for
shared-without-recompute results (`plugin-p1-core-seam.md`). The infill and
ironing observation hooks (`plugin-pos-infill-observation.md`,
`plugin-pos-ironing-observation.md`) dispatch after their object's fill and
ironing work joins and assert the same per-print-object cardinality.
`docs/plugin-system.md` states that object hooks get one print object's result.
With a plugin attached, plugin output makes no OrcaSlicer parity claim; with no
plugin attached, output stays byte-identical (ARD-0112 decision 6).

Hooks dispatched before `expand_island_order` — `Slice`, `Perimeters`,
`PrepareInfill`, `Infill`, `Ironing`, `Contouring` and `SupportMaterial` — see
the geometry-slot object vectors. When a project has shared clones, those
vectors omit the clone print objects, so a selected hook runs only for the
representatives. Hooks dispatched after the expansion
(`EstimateCurledExtrusions`, `DetectOverhangsForLift`, `SimplifyPath`,
`WipeTower`, `SkirtBrim`, `GCodePostProcess`) already see every print object.

## Decision

Shared-clone geometry reuse stays enabled when no plugin session is attached or
when the attached session declares none of the pre-expansion object hooks:
`Slice`, `Perimeters`, `PrepareInfill`, `Infill`, `Ironing`, `Contouring`,
`SupportMaterial`.

When the attached `PluginSliceSession` declares any of those hooks, the
geometry layout keeps every print object as its own geometry slot, as if the
shared-clone reuse were not present:

- `SharedLayout` performs no clone redirects, so `keeps`/`keeps_full` retain
  every print object and `geometry_len` equals `full_len`.
- Planning, compensation, conical overhang, perimeter preflight/contexts and
  the post-region stages run once per print object with its own identity.
- Every pre-expansion object hook receives one callback per print object in
  stable object order and configured capability order.
- `expand_island_order` becomes a no-op because there are no clone slots to
  expand.

The predicate reads the attached session's declared capability steps; plugin
selection is resolved later in the preparation pipeline. A session that
declares a pre-expansion hook but selects no capability in
`slicing_pipeline_plugin` still uses per-object geometry, runs no hook, and
must produce the same export bytes as an unattached slice.

## Invariants

- With no plugin attached, or with a session declaring no pre-expansion object
  hook, the shared-clone layout, stage vectors and output bytes are unchanged.
- A hook attached to a project with shared clones receives one call per print
  object, matching the existing per-print-object hook contract; no test
  expectation changes.
- No hook is dispatched for an unselected capability; hook edits and errors
  keep their existing rejection and no-output guarantees.
- Plugin output makes no OrcaSlicer parity claim; output without a selected
  hook remains byte-identical to the unattached slice.

## Verification

- The infill and ironing selection-order tests on
  `tests/parity/multi-instance-brim/control.3mf` dispatch for both print
  objects in selection order.
- A no-plugin byte-identity witness slices the same shared-clone project with
  no session, an attached session with an empty selection, and a selected
  unchanged observer; the three G-code byte streams are identical.
- The shared-clone G-code witnesses from the layer-reuse port keep their
  recorded byte hashes, and the shared-layer parity tests stay green in both
  reference lanes.
