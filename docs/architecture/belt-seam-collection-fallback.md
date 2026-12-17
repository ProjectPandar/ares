# Per-collection seam perimeter fallback

## Source boundary

OrcaSlicer v2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`,
`src/libslic3r/GCode/SeamPlacer.cpp:474-543::extract_perimeter_polygons`.

For each `LayerRegion` and each `ExtrusionEntityCollection`, upstream records
`const size_t collection_begin = polygons.size()` at line 485 before visiting
the collection's entities. After visiting them, lines 507-513 append the
collection fallback when `polygons.size() == collection_begin`: all collection
entity points are collected into one polygon, the region is recorded, and the
collection boundary type is recorded. A collection is not a loop, so its
boundary type is `nullopt`. The fallback condition is therefore local to the
current collection; earlier collections in the same layer do not suppress a
later collection's fallback. Lines 536-541 are a separate layer-level dummy
polygon used only when the whole layer extracted no polygons.

## Rust destination

`crates/ares-core/src/project_slice/seam_candidates.rs` ports this extraction
through `extract_perimeter_polygons` and `extract_collection`. The per-entity
external-role and loop checks already follow the cited upstream rules. The
fallback at the end of `extract_collection` tests the whole shared `polygons`
vector with `polygons.is_empty()`. That is layer-local state, not the starting
length of the current collection. Once an earlier collection has emitted a
polygon, a later collection without an external-role perimeter loses its
fallback polygon.

The owning rewrite slice is the collection-local fallback condition in
`extract_collection`: record `let collection_begin = polygons.len()` before the
entity loop and enter the fallback when `polygons.len() == collection_begin`.
The fallback still collects every entity's points in collection order, uses the
region's external flow width, and stores `boundary_hole: None`. Existing
external-loop classification, candidate extraction order, geometry, winding,
and the layer-level dummy in `extract_perimeter_polygons` remain unchanged.
The existing Rust extractor is a partial compatibility shell around the cited
upstream extraction boundary; this slice only restores the missing local
condition.

## Included and deferred behavior

Included is per-collection fallback extraction for a collection that adds no
external-role polygon, preserving fallback geometry and candidate order when a
previous collection already added polygons to the layer. This affects seam
candidate and perimeter association inputs downstream.

Deferred are belt kinematics, coordinate remapping, bounds placeholders, path
emission, M73 progress placement, seam alignment and string fitting, painted
seam handling, Precise Seam, and any region or collection ordering change. No
compensation is added to the G-code writer or belt post-processing.

## Behavior check

The witness is the unmodified
`tests/parity/adaptive-cubic-bodies/mk4-stock.3mf` (SHA-256
`6f46e288bcfca5a18be1e44fab089ac2cbac70542c6ee173ad5492bc19084814`). Its
`machine_start_gcode` retains the M555 first-layer bounds placeholder
expression, which is evaluated by the existing slicing pipeline; no fixture
rewrite is needed to reach G-code. The saved MK4 project is sliced with the
`--belt-printer=1` override for the witness below.

`crates/ares-cli/tests/orca_parity/belt_print/seam_fallback.rs` compares the
complete output, excluding only the generated-by header line, for:

- belt enabled with aligned seams, using `--belt-printer=1`, which exercises
  the per-collection fallback and must match Native outer-wall, seam, and M73
  order;
- the belt-disabled control, using `--belt-printer=0`, which must remain
  unchanged;
- the nearest-seam control, using `--belt-printer=1 --seam-position=nearest`,
  which must remain unchanged.

The checks use the public Native, API, and CLI slicing surfaces through the
existing whole-output comparator and do not commit Native G-code output.
