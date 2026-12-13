# Wipe tower installation at isolated tower-only entries

Upstream boundary: `src/libslic3r/Print.cpp` — `Print::_make_wipe_tower`
(`:5241`), tower-only install block (`:5257-5289`), reached when the tool
ordering reports a wipe tower (`:5253-5255`). The entries it installs come
from the raft separation-gap insertion (`GCode/ToolOrdering.cpp:1098-1128`)
and the continuity gap insertion (`ToolOrdering.cpp:1190-1210`); both are
already ported (`tool_ordering/partitions.rs`).

Ares destination: `ToolOrdering::install_tower_support_layers` in
`crates/ares-core/src/project_slice/gcode_emit/tool_ordering.rs`, called
from the layer schedule builder before schedule pairs are built; item 4
touches the skirt list construction in the same builder and the skirt
emission chunk loop.

## Included behaviour

The upstream loop visits every tool-ordering entry, not only the first
contiguous run:

1. An entry with `has_wipe_tower && !has_object && !has_support` is a
   tower-only entry. Each such entry needs a synthetic support layer in the
   front object so the schedule picks it up and the wipe tower is emitted
   at that Z. Raft layers with real support break the run, so inserted
   entries between raft layers (and between the raft top and the first
   object layer) are isolated runs of one.
2. If the front object's support layers already hold a layer at the same Z
   (within EPSILON), the entry is marked `has_support` and no second layer
   is inserted (`Print.cpp:5278-5282`).
3. Otherwise the entry is marked `has_support` and a synthetic support
   layer is inserted in ascending Z order with height
   `print_z - previous_entry.print_z` (or `print_z` for the first entry),
   source id `-1`.

The synthetic layer is `InstalledSupportLayer::for_wipe_tower` (id sentinel
`usize::MAX`, no slices or fills); schedule pairing then creates a
support-only pair at that Z and the existing tower emission path prints
the section.

4. Synthetic tower layers take no part in skirt marking or emission.
   Upstream marks skirt layers in the by-layer `ToolOrdering` constructor
   (`ToolOrdering.cpp:557`, `mark_skirt_layers` at `:615`), before
   `sort_and_build_data` (`:443-467`) inserts the virtual entries and
   before the installation above (`Print.cpp:5257`). The skirt layer list
   therefore excludes synthetic layers, and a chunk holding only a
   synthetic support layer emits no skirt. Including them instead lets
   the skirt gap walk step over the fill-less synthetic layer and mark
   the first object layer, moving the skirt block and shifting the
   derived progress lines.

## Why

The previous port installed only the first contiguous tower-only run. On a
plate cube with a three-layer raft, smooth timelapse and a prime tower at
`max_layer_height=0.28`, the raft gaps and the raft-to-object gap each
exceed `max_layer_height`, so virtual tower entries appear at the raft
midpoints and between raft top and first object layer, separated by raft
entries that carry support. Only the first inserted entry received a
synthetic support layer; the later isolated entries produced no sections
(54 layer sections against Native's 56) even though their extruders are
seeded by the insertion passes.

## Deferred / adjacent

- Tool-ordering marking and both insertion passes stay as ported; this
  slice changes only the installation loop.
- The call site and its tower-type condition stay as they are, including
  for by-object prints; the tower cohorts cover both sequences.
- No case in the verification set reaches the same-Z branch of item 2: a
  front-object support layer at a tower-only Z with no support extruders
  would be needed. The branch is ported for fidelity to the upstream loop
  and is not separately witnessed.

## Verification

Public-API parity cases over the full output, both lanes:

- Plate cube, raft of three layers, smooth timelapse, prime tower,
  `max_layer_height=0.28`: byte-equal (inserted entries between raft
  layers and above the raft all emit tower sections).
- Same geometry at `max_layer_height=0.36`: byte-equal (single inserted
  entry above the raft; first-run behaviour already matched).
- Existing raft-on-plate case without timelapse or prime tower: unchanged.
- Two-filament type1 tower, smooth timelapse, three-layer raft at
  `max_layer_height=0.28`: byte-equal (the type1 plan covers every
  inserted entry and each one is scheduled).
