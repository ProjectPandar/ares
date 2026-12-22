# Repair paint remap — spatial TriangleSelector port

This slice removes the remaining `--repair` paint refusal when exact cleanup
changes a painted volume: split-tree paint and conflicting duplicate leaf
paint now go through Native's spatial remap. Rust destination:
`crates/ares-core/src/project/facets_annotation/selector/` (selector tree
helpers and a new remap module), called from
`crates/ares-core/src/project/domain/repair.rs` (`ProjectVolume::repair_mesh`).

## Upstream boundary

- `Model.cpp:3029-3048` — `ModelVolume::repair(keep_painting, ...)`: if cleanup
  changed the mesh, save painting, `set_mesh`, then `restore_painting`; the CLI
  passes `keep_painting=true` (`OrcaSlicer.cpp:5253`).
- `Model.cpp:2164-2178` — `save_painting` stores the source mesh plus the four
  `TriangleSplittingData` annotations (`supported`, `seam`, `mmu`, `fuzzy`) for
  model parts.
- `Model.cpp:2179-2205` — `restore_painting` resets the old annotations and
  calls `TriangleSelector::remap_painting` once per non-empty annotation.
- `TriangleSelector.cpp:2498-2617` — `remap_painting`: deserialize source
  painting, collect every unsplit leaf with `state != NONE`, build target
  `TriangleSelector`, and for each painted source leaf visit target faces whose
  padded bbox overlaps the leaf bbox; keep faces passing the normal and
  overlap tests (`:2508-2589`), then call
  `select_patch(face_idx, TriangleCursor::build_cursor(source, leaf), state,
  Identity, triangle_splitting=true, highlight=0, UnitZ,
  select_partially=true)` (`:2597-2608`), finally serialize the target tree.
- `TriangleSelector.cpp:2369-2494` — `TriangleCursor`: centroid, face normal
  direction, radius `max(min centroid-to-edge distance, 0.1)`, barycentric
  point test, clipped-edge visibility and 5-degree normal gate.
- `TriangleSelector.cpp:301-375` — `select_patch`: edge limit
  `min(sqrt(radius_sqr)/5, 0.05)` cached by cursor radius, BFS over visible
  neighbouring original faces.
- `TriangleSelector.cpp:970-1100`, `:1408-1470` — recursive selection,
  subdivision when an edge exceeds the squared edge limit, `special` side
  rotation, and `perform_split`.
- `TriangleSelector.cpp:1717-1808` — `serialize`: only split or non-zero roots;
  leaf states `0..2` in two bits, `3..17` and `18+` with extension nibbles.
- `TriangleSelector.cpp:148-259` — exact barycentric and
  dominant-axis 2D segment-intersection predicates used by cursor overlap.

## Determinism

Witness `r2-paint-conflict.3mf` (cube 12 faces plus a duplicate of face 0;
first copy `paint_seam="8"` state 2 BLOCKER, duplicate `paint_seam="4"` state 1
ENFORCER) was run three times in the official lane and three times in the
seeded lane with Snapmaker U1 stock presets: all exits 0. Every run produced
the same `3D/Objects/cube_1.model` sha256
`096e112bd78a609e67625e00d1cc0479cbf18af68e4957d0ec68dcd736c339da`
and normalized `plate_1.gcode` sha256
`0184235b60098c73f25007058cd9350e966302541ebfc1e6506da5e908a83e4f`;
`result.json` differs only in timing fields. This is stable, not unstable, so
the typed refusal is replaced by the spatial port rather than kept with an ARD.

## Ares included behavior

- `Selector` retains root source-triangle identity (`Triangle::source_triangle`),
  root face normals, edge limit, and old cursor radius. `perform_split`
  propagates `source_triangle`, neighbours, `special` side, and old leaf state
  to children exactly as upstream.
- For a changed mesh, `repair_mesh` first tries the existing exact provenance
  leaf transplant; when that cannot prove a single leaf per output face
  (split trees, conflicting duplicate copies, or any other non-leaf entry), it
  runs the spatial remap over the source geometry and the cleaned target
  geometry for that annotation. All four annotations use the same path.
  Changed-face `face_properties` keep the existing provenance transplant.
- `remap_painting`:
  - Empty annotation returns empty.
  - Source selector is built from the pre-repair mesh and source annotation;
    painted leaves are collected in selector storage order (unsplit, state
    `!= NONE`).
  - Target selector is built from the cleaned mesh. Both geometries remain in
    the same centred mesh frame: upstream `repair_mesh` replaces the mesh with
    a new `TriangleMesh` whose `init_shift` is zero, so
    `restore_painting`'s target transform is identity; Ares keeps
    `mesh_preparation.init_shift` only for volume placement and does not apply
    it to mesh coordinates.
  - A minimal serial AABB tree over target faces reproduces
    `AABBTreeIndirect::build/traverse` ordering, and each painted leaf visits
    all target leaves whose bbox intersects the leaf bbox padded by `0.01`.
    The normal test is `dot(target_normal, source_normal) >= cos(5 deg)` after
    the upstream sign convention. Overlap tests every vertex pair inside the
    opposite triangle and all nine edge pairs with the dominant-axis 2D
    projection and `1e-10` denominator cut.
  - Each matching target face calls `select_patch`. `TriangleCursor` uses
    upstream f32 barycentric precomputation, centroid/normal/tolerance
    (`0.01`), radius floor (`0.1`), and edge splitting threshold. Recursive
    selection checks vertex-inside count, normal pointer intersection, and
    clipped edge intersection; it unselects/selects whole triangles, subdivides
    partial triangles down to the edge limit, sets partial leaves when
    `select_partially=true`, and merges identical-state child leaves.
  - Result serialization writes only roots with splits or non-zero state using
    the existing nibble encoding and child order (`0..=splits`).
- The port does not change exact-cleanup admission, face properties, or the
  unchanged-mesh early return.

## Deferred (unchanged)

- Everything `exact_cleanup` refuses today (multi-shell, open shell,
  opposite-coincident faces, self-intersecting/flat shells, non-finite
  vertices) keeps its existing error.
- Non-model-part paint and texture/UV channels have no Ares analogue on this
  path; upstream resets/drops them in `reset_extra_facets`
  (`Model.cpp:2147-2162`).

## Witnesses

`crates/ares-cli/tests/orca_parity/cli_repair_sliced/export_routes.rs`:

- `--repair --export-3mf` on the conflicting-duplicate cube witness compared to
  Native: object model XML (geometry and `paint_seam` split tree) must match
  byte-for-byte; Native emits 12 faces with face 0 `paint_seam="4"` and the
  adjacent coplanar face carrying the cursor split tree.
- `--repair --slice 1` with the stock Snapmaker U1 presets on the same witness:
  compare status/stderr/stdout, output inventory, `result.json` comparison
  bytes, and G-code in both official and seeded lanes.
