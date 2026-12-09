# P2: Typed perimeter path edits

This specification defines the first writable `posPerimeters` extension in Ares. It is
limited to a typed Rust hook over the existing perimeter result; it does not create a second
perimeter generator. Source citations refer to OrcaSlicer v2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

[Independent copies and planar Z](plugin-perimeter-copy-planar-z.md) revises
the copy request, collection order and physical-Z emission described here.

## Decision

Expose one typed `posPerimeters` callback after Classic/Arachne materialization and
redistribution. The callback may change the physical Z, bead height, volumetric flow
multiplier, and order of an existing wall path, or request one copy of that path. It may
not change the path's XY points, role, inset provenance, nominal layer, region, object,
tool, or layer schedule.

The callback sees the same typed perimeter vocabulary for both generators. The existing
`PreparedPostLayerRegionPerimeters` result remains the producer checkpoint and is edited in
place before fill preparation consumes it. It is a compatibility shell around the upstream
perimeter result, not an Ares-owned parallel pipeline.

With no attached capability selected for `posPerimeters`, this slice must take the existing
path and produce byte-identical output. Output produced with an active plugin makes no
OrcaSlicer parity claim, as required by ARD-0112 decision 6.

## Upstream source boundary

The owning upstream slice is the `Print::process` perimeter dispatch:

- `src/libslic3r/Print.cpp:3419–3451` calls `PrintObject::make_perimeters()` after
  `posSlice` and invokes the `posPerimeters` hook only after that step has completed.
- `src/libslic3r/PrintObject.cpp:520–624`, `PrintObject::make_perimeters()`, runs the
  prerequisite slice, calls `Layer::make_perimeters()` in parallel, and marks the perimeter
  step complete.
- `src/libslic3r/Layer.cpp:205–310`, `Layer::make_perimeters()`, groups compatible regions,
  materializes their shared perimeter collections, and assigns the resulting fill surfaces
  back to their source regions. The shared-region assignment is part of the producer
  contract; a hook must not silently split or merge those ownership records.
- `src/libslic3r/PerimeterGenerator.cpp:2093–2521`,
  `PerimeterGenerator::process_arachne()` and its traversal, produces Arachne extrusion
  entities. The Classic generator produces the corresponding loop and path entities in the
  same upstream perimeter step.
- `src/libslic3r/ExtrusionEntity.hpp:159–191` defines the upstream `inset_idx`, role,
  polyline, volumetric `mm3_per_mm`, width, and height facts. `inset_idx` is provenance,
  not a writable geometry field in this slice.

The Rust destination is `crates/ares-core/src/project_slice/perimeters.rs:90–115`,
after Classic and Arachne materialization and `groups::redistribute::apply`, before
`prepare_infill::prepare` in `crates/ares-core/src/project_slice.rs:254–279`. The relevant
Rust result types are `PreparedPostLayerRegionPerimeters`,
`PreparedLayerRegionPerimeterRecord`, `ExtrusionEntityCollection`, `ExtrusionEntity`, and
`ExtrusionPath` in `crates/ares-core/src/project_slice/perimeters/{layer_region,classic}/`.
The current `plugin_dispatch::object_step` call at the end of the perimeter preparation is
the dispatch seam; this specification changes its read-only step event into the typed
perimeter input/edit contract.

## Typed hook contract

The public projection belongs in `crates/ares-core/src/plugin.rs`; internal prepared
records remain private. The exact Rust names may follow the existing naming convention, but
the contract has these shapes:

- `HookInput::Perimeters(PreparedPerimeters<'_>)` identifies one recomputed print object.
  It contains the source object index, coordinate scale, and ordered layer/region records.
- Each exposed `PerimeterPath` has a callback-lifetime path identity, read-only XY points,
  read-only role, read-only `inset_index: Option<u32>`, read-only `nominal_layer`,
  read-only region identity, and the current physical Z, bead height, volumetric flow, and
  order. A missing inset index represents an entity for which the generator has no loop
  depth; it is not converted to an invented depth.
- `HookEdit::ReplacePerimeters(Vec<PerimeterEdit>)` carries edits keyed by the exposed path
  identity. `HookEdit::Unchanged` remains valid. Other edit variants are invalid for this
  input and return `PluginError::InvalidEdit` before any downstream result is published.
- A `PerimeterEdit` may set physical Z, bead height, flow multiplier, and an order within
  the path's existing layer/region collection. It may also request one duplicate of the
  source path. The edit does not contain replacement XY points or a replacement role.

The public projection must preserve enough information to distinguish a Classic loop, an
Arachne loop, an Arachne variable-width path, and a copy without exposing mutable internal
entity graphs. The callback receives a stable source identity for one invocation only; it is
not a serialized identifier and is not reused across a fresh perimeter computation.

### Edit semantics and validation

- Physical Z translates the path's physical Z for emission without creating a new nominal
  layer or extra slice plane. All points in the edited planar path use the requested path Z.
  Per-point Z profiles and sloped-wall subdivision are outside this contract.
- Bead height is positive and finite. The existing path width, role, and bridge/overhang
  route remain authoritative. Recompute the path's derived volumetric amount from the
  retained width and edited height before applying the flow multiplier.
- The flow multiplier is positive and finite and multiplies the derived volumetric amount.
  It is a multiplier, not a replacement for the resolved region flow or nozzle settings.
- Order is scoped to the source path's existing nominal layer and region collection. It may
  reorder those paths but may not move a path between objects, layers, regions, tools, or
  the shared compatible-region ownership group.
- A duplicate is a value copy with the same XY points, role, inset index, nominal layer,
  region, and source identity. It receives its own output identity and an explicit position
  in the same collection. The copy is not a second mutable alias. The first slice supports
  one duplicate request per source path; repeated arbitrary fan-out is deferred.
- An edit for an unknown identity, an identity from another object, a duplicate identity, an
  invalid order, or a non-finite/non-positive numeric value is rejected as an invalid edit.
  Rejection, cancellation, or a hook error publishes neither the partially edited perimeter
  result nor final G-code.

The host applies selected capabilities in declaration order. Each later capability sees the
accepted typed result from the preceding capability. Dispatch is once per recomputed source
object, after parallel materialization has joined, in stable object order; placed instances
reuse that one source-object result. No callback runs for an inactive selection, a skipped
shared object, or a perimeter result reused without recomputation.

## Downstream recomputation and invariants

The edit is applied to the materialized perimeter result, not to the Classic or Arachne
algorithm's inputs. There is no second perimeter pipeline and no rerun of the generator.
After accepting edits, the implementation must refresh the derived views that later stages
consume:

1. Preserve the edited path collection, explicit order, source identity, inset and nominal
   layer facts in the common wall source. Rebuild copied-path collection ranges and the
   shared-compatible-region assignment without changing the fill/no-overlap polygons or
   region ownership. This is safe for this first slice because XY geometry is read-only.
2. Recompute path-derived extrusion volume from width/height/flow, discard or regenerate
   any stale fitted-path records, and regenerate traversal/seam information that depends on
   wall order or duplicated paths. Do not retain an arc, seam, or range record that points at
   the pre-edit path sequence.
3. Run the existing `prepare_infill` and fill stages against the edited wall source. Their
   existing fill surfaces remain the authoritative boundaries for this slice; an edit does
   not smuggle a geometry-changing fill-boundary update into a perimeter callback.
4. Recompute all later consumers from the accepted result: curl estimation, contour and
   support inputs, extrusion-island grouping, print order, path simplification, motion
   emission, cooling/filter stages, processor analysis, and viewer move data where those
   stages are present. In Ares, curl estimation currently occurs after support and island
   preparation (`crates/ares-core/src/project_slice.rs:317–323`); it must read the edited
   walls rather than an earlier clean copy.
5. Carry physical Z, edited bead height, edited flow, explicit order, and duplicate identity
   through motion emission. The nominal layer identity remains the grouping key for layer
   markers, viewer grouping, and layer scheduling. A raised or lowered wall is still part of
   its original nominal layer.
6. Reuse ARD-0112 invalidation semantics for a later resident session: changing the selected
   capability, its declared perimeter step, or its resolved options invalidates from
   `posPerimeters` through its consumers while retaining a clean `posSlice` predecessor;
   removal clears prior edits and rebuilds the downstream result. This slice does not add a
   new reload protocol.

The final witness must show that a changed physical Z, flow/height, order, or duplicate is
observable in emitted G-code while nominal layer grouping remains unchanged. The same
witness must show that a no-op callback produces the base output and that an unattached
slice does not allocate or copy perimeter hook state.

## Fixtures and verification contract

Implementation starts with public API tests before runtime edits. Use synthetic, reproducible
fixtures rather than committed Native output:

- A Classic fixture exercises one ordinary loop and verifies that its read-only inset and
  role provenance are present, then changes height/flow and order. The final G-code must
  contain the changed extrusion amount and preserve its nominal layer.
- An Arachne fixture exercises an outer loop and an entity without a loop-depth provenance.
  The hook duplicates one path and changes its physical Z. The final G-code must contain
  both source and copy, with the copy in the requested order and the changed Z in the same
  nominal layer group.
- A no-plugin control compares complete generated bytes against the same Ares request at
  the accepted base and against the pinned OrcaSlicer request. No generated G-code or
  Native golden is committed; the test procedure generates both sides and records hashes.
- A chained-capability case verifies that the second typed callback sees the first one's
  accepted height, flow, order, and copy. A malformed edit case verifies typed rejection and
  no publication. A repeated slice with the same inputs verifies deterministic bytes
  independent of perimeter materialization parallelism.

The resulting E2E artifact must include the synthetic source/config inputs, invocation
metadata, complete output hashes, and a small parsed summary of path Z, extrusion amount,
copy count, and nominal-layer grouping. The parity control remains an unchanged no-plugin
comparison; plugin output is checked only for the typed behavioral contract.

## Non-goals

- No WASM guest ABI, JavaScript engine, hosted plugin adapter, SDK sample, or distribution
  work.
- No new hot-reload, file-watching, 3MF embedding, virtual-file, or plugin-option protocol.
- No `posSlice`, curl-estimate, infill, ironing, contour, support, wipe-tower, skirt/brim,
  simplification, ordered-layer, emitted-text, or final-G-code hook implementation.
- No XY point edits, path removal, path width edits, role edits, inset edits, region/object
  moves, tool changes, nominal-layer changes, extra slice planes, or sloped-wall profiles.
- No direct edits to fill/no-overlap polygons, fill surfaces, support footprints, or other
  downstream geometry representations. Geometry-changing perimeter edits require a separate
  contract and are deferred.
- No rewrite of the Classic or Arachne generators, no new Ares perimeter pipeline, and no
  public exposure of internal prepared entity graphs.
- No change to unattached or unselected output, no fallback behavior for invalid edits, and
  no committed generated G-code or Native golden files.
