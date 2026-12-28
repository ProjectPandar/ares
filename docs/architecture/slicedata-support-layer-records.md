# Exported slice-data support-layer records

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `TreeSupport::plan_layer_heights` (`Support/TreeSupport.cpp:3591-3606`)
  creates one tree support layer per planned height with
  `support_layer_nr = m_raft_layers` and increments it per entry. The
  `SupportLayer` keeps that id in `PrintObject::add_tree_support_layer`
  (`PrintObject.cpp:1436-1440`, `stInnerTree`). `draw_circles`
  (`TreeSupport.cpp:2843-2850`) stable-partitions away layers whose height is
  below `EPSILON` after those ids are assigned, so the surviving layers keep
  their original id offsets (for example `20..88` and `15..76` on the belt
  witnesses `belt-tree-support/hybrid-cantilever.3mf` and
  `belt-tree-support/slim-shelf.3mf`).
- `Print::_make_wipe_tower` (`Print.cpp:5257-5289`) inserts a virtual support
  layer into `m_objects.front()` for every tool-ordering layer that has a wipe
  tower but neither object nor support. `PrintObject::insert_support_layer`
  (`PrintObject.cpp:1449-1451`) stores id `size_t(-1)` (`18446744073709551615`
  in JSON), interface id `0`, `height = lt.print_z - previous_layer_print_z`
  (with `previous_layer_print_z = 0` at index 0), `print_z = lt.print_z`, and
  `slice_z = lt.print_z - 0.5 * height`.
- `Print::export_slicedata` (`Print.cpp:6756-6798`) exports every support
  layer, including those synthetic tower layers, in current vector order.

## Ares boundary

- `crates/ares-core/src/project_slice/support_material/tree/non_organic/drawing.rs`
  keeps the zero-height filter after drawing; each `LayerAreas` carries the
  id assigned at its creation position (`raft_layers` plus the planned-layer
  index), and `raft_layers.rs` assigns ids `0..raft_layers` to the raft prefix.
  `support_material/tree/non_organic/toolpaths.rs` uses that carried id only
  for `InstalledSupportLayer.id`; all positional queries run on the compacted
  drawn list, as in upstream after `draw_circles`.
- `crates/ares-core/src/project_slice/support_material/install_layers.rs`
  gives `InstalledSupportLayer::for_wipe_tower` the upstream `slice_z`
  (`print_z - 0.5 * height`) while keeping id `usize::MAX`, interface id `0`.
- `crates/ares-core/src/project_slice.rs`, `project_slice/consume.rs` and
  `project_slice/gcode_emit/orchestration.rs` capture slice data after
  `gcode_emit/layers/schedule.rs` has built the tool ordering and installed
  the tower support layers once. Both the exported slice data and the
  G-code emitter then see the same installed support-layer vector; there is
  no second installation.

## Included behaviour

- `--export-slicedata` on `belt-tree-support/hybrid-cantilever.3mf` and
  `belt-tree-support/slim-shelf.3mf` exports the same 69/62 support layer
  records with native ids `20..88` and `15..76` while leaving emitted G-code
  unchanged.
- `--export-slicedata` on
  `support-continuity/raft28-type1-smooth-tower.3mf` exports the six native
  support records interleaved as `[0, MAX, 1, MAX, 2, MAX]` at print heights
  `[0.2, 0.35, 0.5, 0.65, 0.8, 1.0]`, with synthetic heights `[0.2, 0.15,
  0.3, 0.15, 0.3, 0.2]` and slice heights `[-1, 0.275, -1, 0.575, -1, 0.9]`;
  G-code stays identical.
- `support-blocker-sliced/x1c-porch-support-enabled.3mf` with
  `enable_support=1`, `support_type=tree(auto)`, `support_style=tree_slim`,
  `support_on_build_plate_only=0`, `raft_layers=3` and `--slice 0` keeps the
  first layer above the raft (`; Z_HEIGHT: 0.9` on the ordinary X1C printer):
  positional first-layer rules still see the compacted support-layer index,
  while exported support ids keep their original creation offsets.

## Deferred

- No change to tree-support geometry or layer heights; only the surviving
  record ids and the export ordering are corrected.
- No change to loaded-slice-data replay; its records already carry their
  serialized support layers.

## Failure modes

- Filtering zero-height tree layers inside `Drawing` before assigning ids
  restarts the surviving ids at `0` and loses the native gaps left by the
  dropped planned layers; leaving them in the positional list shifts
  `get_support_layer(m_raft_layers)` and the first-layer `layer_id == 0` rules,
  dropping the first layer above a raft (for example `; Z_HEIGHT: 0.9` in the
  X1C porch project).
- Installing tower-only support layers inside the G-code schedule after the
  slice-data snapshot leaves them absent from the exported cache even though
  emitted G-code contains the corresponding tower passes; keeping the
  synthetic layer's `slice_z` at `-1` also diverges from the native record.
