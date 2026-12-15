# Preserve unchanged indexed volumes during repair

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` can inspect
several closed shells without replacing the volume. Distinct shells can
have vertices at the same position. Their original indices determine
which faces belong to each shell.

## When repair leaves the volume intact

Paths here are relative to `src/libslic3r`.

1. `MeshRepair.cpp:217–251,340–364` examines the original indexed faces.
   `take_closed_shells` extracts each vertex-connected part whose edges
   have opposite paired uses and whose vertices have a single fan.
2. `repair_soup` marks the volume modified if faces remain after that
   extraction. Only the remainder goes through `clean_soup`, which merges
   exact coincident points (`MeshRepair.cpp:421–451,1081–1087`).
3. Flat-shell removal, intersection repair, shell removal and reversal
   can still modify an extracted shell. `repair_its` also accounts for
   discarded nonfinite faces (`MeshRepair.cpp:1117–1166`).
4. When `stats.modified` stays false, `repair_its` returns before writing
   the halfedge-based triangle sequence at `MeshRepair.cpp:1168–1179`.
   `ModelVolume::repair` keeps the original mesh and painting
   (`Model.cpp:3029–3046`).

In the project repair path, check closure on the original indices before
merging coincident vertices across components. Preserve the original
volume only when every component qualifies and the shell checks establish
that nothing changed. Preserve vertex and face order, the first corner of
each face, shared geometry and facet annotations. Otherwise retain the
existing repair and failure handling. A component with a pinched vertex,
a face requiring reorientation or a shell requiring removal must still
reach that handling.

## Saved export checks

Use live OrcaSlicer resaves of `mesh-edge-pairing/arachne-split.3mf`,
`mesh-edge-pairing/split-original.3mf`,
`saved-sliced-plate-bbox/bridge-support-enabled.3mf`,
`support-blocker-sliced/bridge.stl` and
`support-blocker-sliced/x1c-porch-support-enabled.3mf` from `tests/parity`.
For `--repair --export-3mf`, compare archive member names and all
uncompressed member bytes. For both `--repair --export-stl` and
`--repair --export-stls`, compare relative file names and every binary
STL byte. A cyclic corner change is observable in all three exports.

## Deferred

- Face compaction after shell splitting for `shared-interleaved.3mf`,
  `shared-rotated.3mf` and `six-rotated.3mf`.
- Vertex compaction for `odd-reverse.3mf` and `contradiction-rollback.stl`.
- Pinched fan splitting for `overhang.stl`.
- Painted-fuzzy source metadata for modifier, negative, blocker and
  enforcer volumes.
