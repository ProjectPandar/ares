# G-code by-object layer-count Z dedupe

Source-cited slice of OrcaSlicer v2.5.0 `40ecc66f` (`GCode.cpp`) counting the
sequential by-object layer total (`m_layer_count`).

## Upstream boundary

- **Branch selection:** `GCode.cpp:3499-3506` resets `m_layer_count` and selects
  the by-object branch with `print_sequence == PrintSequence::ByObject`.
- **Per-object collection:** `GCode.cpp:3507-3521` builds one Z vector per print
  object from:
  - `object->layers()` filtered on belt printers by
    `belt_object_layer_prints_something` (`GCode.cpp:2301-2312`: layer has
    extrusions, or its belt-brim `by_layer[id]` is non-empty);
  - `object->support_layers()` filtered on belt printers by
    `layer->has_extrusions()` (`Layer.hpp:317`: non-empty `support_fills`);
  - every `object->belt_brim_prologue()` band (`GCode.cpp:3518-3519`),
    unconditionally.
- **Dedupe:** `GCode.cpp:3522-3529` sorts the vector, applies `std::unique`, and
  decrements the count once for each adjacent pair whose distance is strictly
  below `EPSILON` (`1e-4`).
- **Instances:** `GCode.cpp:3530` adds
  `object->instances().size() * temp_layer_count`, so every print instance
  contributes its object’s deduped layer count.

The by-layer branch (`GCode.cpp:3532-3557`) also includes belt-brim prologue
bands and uses the same adjacent-EPSILON merge, but merges the Zs of all objects
into one print-wide count.

## Failure inventory on the Ares base

- `gcode_emit::layers::schedule::build` stores
  `object_layer_counts = objects.iter().map(Vec::len)` (`schedule.rs:334`),
  which is the object-layer count only. It omits support and raft layer Zs,
  belt-brim prologue bands, and the exact/EPSILON dedupe.
- `Schedule::m73_layer_count` (`schedule.rs:59-73`) sums those raw object-layer
  counts multiplied by instances; on belt printers it instead counts merged
  entries and ignores the by-object upstream formula entirely.
- The existing print-wide `raw_zs` path (`schedule.rs:249-256`) already performs
  unique plus adjacent-EPSILON dedupe for the by-layer count, but it is not
  attributed per object and cannot produce the sequential total.

## Destination

- Add a per-object Z collector under `gcode_emit::layers::schedule` that mirrors
  `GCode.cpp:3509-3529`, including:
  - physical object layers (truncated to the retained object-layer prefix on
    active belt-purge printers) and the belt print filter;
  - support layers, filtered by non-empty `support_fills` on belt printers;
  - all belt-brim prologue band Zs;
  - materialized raft support-layer Zs, filtered by non-empty raft extrusions on
    belt printers;
  - exact `unique`-style dedupe after sorting plus adjacent `EPSILON` decrement.
- Store the resulting per-object counts on `Schedule` and make
  `m73_layer_count` sum `count * instances.len()` for normal and belt
  printers; remove the belt-only `merged` special case.
- Keep the existing print-wide `raw_zs` layer count and `object_layer_counts`
  consumers (preamble max-Z calculation) unchanged.

## Included and deferred

- **Included:** sequential header/tail `m_layer_count` for by-object prints on
  normal and belt printers, including supports, raft layers, belt-brim prologue
  bands, duplicate/adjacent Z merge, and per-instance multiplication.
- **Deferred:** by-layer print-wide counting logic is unchanged; the >16-instance
  tie ordering and processor exclusion-volume tracking remain separate TODO
  290 items.

## Verification

Public Native-backed `orca_parity` tests compare complete Native and Ares output
for a by-object project with support/raft layer Zs that change the deduped
sequential layer count, in both the official and seeded lanes.
