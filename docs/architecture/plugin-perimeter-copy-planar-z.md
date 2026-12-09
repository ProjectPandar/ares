# Independent perimeter copies and planar Z

This revises the [typed perimeter edit contract](plugin-p2-pos-perimeters.md)
under [ARD-0112 decision 7](ard-0112-plugin-host.md#decisions). The existing
`Perimeters` callback cannot emit two differently placed passes of one outer
wall: it edits the source before cloning it, appends the clone without a
projected path ID, then sends a Z edit to the slope-dependent contour writer.
Subdividing a vertical wall into two half-height passes needs independent copies
and ordinary planar extrusion at an explicit height. This specification covers
the core prerequisite, not the subdivision sample.

## Source and destination

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Print.cpp:3446–3453` invokes `posPerimeters` after
`PrintObject::make_perimeters()`. Ares keeps that seam: `project_slice/perimeters.rs`
materializes and redistributes the existing Classic/Arachne collections before
`project_slice/perimeter_plugin.rs` projects and applies edits to
`PreparedPostLayerRegionPerimeters`. The public edit types remain in
`crates/ares-core/src/plugin.rs`. No generator or producer checkpoint is replaced.

`src/libslic3r/GCode.cpp:9474–9497,10083–10105` distinguishes ordinary extrusion
flow from Z-contoured flow, and `src/libslic3r/Flow.cpp:225–238` defines ordinary
volume per unit length from width and bead height. Preserve both source writer
branches: the Ares extension belongs at the materialized perimeter path and its
travel and extrusion emission in `project_slice/gcode_emit/motion/`, not in
`posContouring`, a second perimeter generator or a G-code text pass. OrcaSlicer
does not implement this writable seam; output with edits makes no parity claim.

## Copy and order contract

- Keep `HookInput::Perimeters` and `HookEdit::ReplacePerimeters`. Replace
  `PerimeterEdit::duplicate: bool` with an optional copy request containing its
  own optional `z`, `height` and `flow_multiplier` and required `order`. The
  existing fields on the edit apply only to the original. The request's `id`
  names the source; it does not alias the copy or name a future path ID.
- A copy starts from the source as it appeared at the beginning of the
  callback, before any part of this response changed it. Omitted overrides
  preserve its values. A loop copy retains the complete loop; copy overrides
  apply to its constituent paths, using each path's own width. A bare path or
  an addressed subpath of an open multi-path is copied as a bare path. Role,
  points in XY, width, inset provenance, object, region, nominal layer, tool
  assignment and existing emission phase are inherited. Allow one copy per
  addressed loop or bare/subpath source in a response; do not duplicate a loop
  once per constituent path.
- Original and copy orders target zero-based entity positions in the **resulting**
  collection, including new copies. Reserve requested positions first and fill
  remaining positions with the unpositioned originals in their previous relative
  order. A callback may set the order of a grouped original only once. Reject
  conflicting or out-of-range positions within a collection. Positions cannot
  cross collections or override the slicer's existing tool and phase scheduling.
- Reproject the accepted result before the next selected `Perimeters` capability
  on that object. Every projected path, including each copy and each of its
  subpaths, has a distinct ID within that invocation; a later capability can
  edit a copy by its new ID separately from the original. IDs are not persistent
  handles and callers must not carry them between callbacks or slices.
- Resolve IDs, validate positions and reject non-finite/out-of-range Z or
  non-positive/non-finite bead height, flow multiplier or derived extrusion
  volume before publishing the edit. Unknown or repeated source IDs and multiple
  copy requests for one loop are invalid. Failed edits or cancellation publish no
  partial edited result or export. Fill and no-overlap boundaries, ownership and
  layer scheduling remain unchanged because the edit never changes XY coverage.

## Physical Z and flow

An explicit `z` sets an absolute plane in the same object print-Z frame as
`PerimeterPath::z`, before the printer's configured Z offset. A second edit sets
another absolute plane, not a delta from the previous edit. The nozzle reaches
that plane before any positive XY extrusion, including when consecutive paths
start at the same XY. The plane is independent of both bead height and the
nominal layer Z. Travel, lift, wipe and retraction continue using the motion
writer's live position. A following unmodified path returns to its usual Z
before extruding. The edit does not create a layer, change a nominal marker, or
require an extra XY slice. Rebuild or discard affected fits and prepare seams
from the accepted geometry through the existing stages.

Bead-height or flow edits give the path the normal volume from retained width
and effective bead height, multiplied by the supplied multiplier (default 1).
A Z-only or order-only edit leaves the current volume unchanged. Never multiply
planar extrusion by `(height + z_diff) / height`, which produces effectively
zero extrusion when lowering a half-height pass by half a layer. Preserve the
existing contour and scarf behavior for paths without a planar Z edit;
do not reinterpret a planar Z override as either of those path profiles. The
witness uses ordinary planar paths and does not expand support for combining
edited paths with spiral vase or other nonplanar modes.

## Failing-first checks

Use the public Rust `PluginSliceSession` and `slice_project_plate_processed`
interface with deterministic generation metadata and a synthetic vertical
prism. Use an ordinary 0.45 mm outer wall ordered after an inner wall and a
fixed 0.20 mm schedule. On the second nominal layer, require this export order:
lower outer at 0.30 mm, original inner at 0.40 mm, upper outer at 0.40 mm. Require
both outer passes to use the unedited XY outline and 0.10 mm bead height; use a
fixed seam so a changed outline or shifted start is observable. Track modal XYZ
and positive XY extrusion, separating retract/unretract moves. At 0.10 mm bead
height the ordinary 0.45 mm bead has approximately 0.042854 mm³/mm before
configured ratios (about 0.526 of the ordinary 0.20 mm bead), not 0.5 of the
full-height flow and not near zero. Exercise a distinct multiplier on one copy
and confirm the other pass's extrusion is unaffected. Require all nominal layer
markers and unaffected wall geometry, height and Z to match the unattached
export.

The initial core witness can compile on the old interface: one capability
requests a copy and the next tries to address that copy and move it to the lower
plane, returning `Unchanged` if the copy is not exposed. Require both callbacks
to run successfully and the verifier to fail on
the emitted paths, not on missing types or a failed slice. Also isolate the
downward Z edit on an existing half-height path so a copy failure cannot hide a
flow regression. On the revised interface, exercise copy attributes in the
creating response and edit a copy again from the following invocation. Check a
conflicting position yields a typed error rather than publishing G-code.

Keep the no-plugin early exit before allocating any perimeter projection or edit
state. Run the existing no-plugin controls and compare complete bytes from
identical base and candidate inputs with no attached session. Keep the parity tests and
reference comparisons unchanged; run the focused official and seeded controls
under the canonical reference environments. Keep repeatable fixture and export
artifacts outside the repository. Retain the workspace fmt, Clippy and wasm32
checks and the standalone staggered sample checks.

### Staggered sample migration

Do not edit the existing staggered-perimeters sample test files or fixture.
The accepted sample intentionally divides by the old contour factor for raised
walls. Under corrected core semantics, leaving that compensation in place
would under-extrude raised walls. After only adapting the sample's edit syntax,
run its unchanged export witness against the revised core and capture the
failing flow assertion **before** removing the compensation. Then remove the
division in the sample source, update its README and require the same witness
to pass with its original Z, order, flow ratios and layer grouping.

Selected staggered export byte equality is not part of its contract: the
corrected planar path can change Z travel or extrusion command formatting, and
the flow no longer passes through compensating floating-point operations.
Compare base and candidate selected export bytes with identical metadata and
report whether they change, distinguishing emission differences from physical
wall behavior. The unattached byte-equality requirement is unchanged.

## Non-goals

No new hook, layer plan, XY or width edit, arbitrary path insertion, sloped-wall
sampling, new seam-placement policy, hosted ABI, or subdivision sample. Do not
change the plugin-free emitter's behavior or migrate the staggered witness to
new expectations.
