# Spec — `--repair` keeps leaf facet paint through exact cleanup

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

Under `--repair`, `ProjectVolume::repair_mesh`
(`crates/ares-core/src/project/domain/repair.rs:38-64`) refuses any volume
whose faces change under `exact_cleanup`
(`crates/ares-core/src/project/export_stl/repair.rs`) when the volume carries
facet paint (`has_facet_state`, `repair.rs:66-76`) or any `face_properties`
(`repair.rs:54`), with reason `mesh repair cannot remap facet paint state of a
modified volume`. Native accepts: `ModelVolume::repair`
(`Model.cpp:3029-3048`) saves painting before `set_mesh` and restores it after,
remapping spatially through `TriangleSelector::remap_painting`
(`TriangleSelector.cpp:2498-2614`); the CLI passes `keep_painting=true`
(`OrcaSlicer.cpp:5253`).

Measured on the pinned upstream: inside the
class slice 1 already admits (duplicate facets dropped, degenerate facets
dropped, coincident vertices welded), Native's spatial remap lands leaf paint
on the identical geometric triangles for all four annotations (supported,
seam, MMU segmentation, fuzzy skin), including paint carried only by a dropped
duplicate copy. Seeded G-code after repair is byte-equal to the clean painted
control; for seam paint this also holds in the official lane.

## Upstream cite

- `src/libslic3r/Model.cpp:3029-3048` — `repair` condition: unchanged mesh returns
  before paint is touched (`:3036-3037`); otherwise save, `set_mesh`, restore.
- `src/libslic3r/Model.cpp:2164-2178` — `save_painting`: source mesh plus
  supported/seam/mmu/fuzzy `TriangleSplittingData`
  (`TriangleSelector.hpp:430-436`), model parts only (`:2166`).
- `src/libslic3r/Model.cpp:2179-2205` — `restore_painting`: reset, then
  per-annotation spatial remap (`TriangleSelector.cpp:2605` normal condition,
  `:2606-2608` cursor `select_patch`).
- `src/libslic3r/TriangleSelector.cpp:1717-1808` — `serialize`: only split or
  non-NONE triangles recorded; leaf states 0..2 in 2 bits, 3..17 and 18+ via
  extension nibbles (`:1764-1783`).
- `src/OrcaSlicer.cpp:5246-5261` — CLI transform position and
  warn-and-continue on failure (kept as-is; this slice does not change the
  refusal policy for unadmitted cleanup).

## Included behavior

- `exact_cleanup` gains only a provenance return: for each output face, the
  source face indices that mapped to it (first occurrence plus dropped
  same-parity duplicates; degenerate sources map nowhere). Admission logic,
  face order and the cyclic rotation are unchanged.
- When cleanup changes faces, each `FacetsAnnotation` is rebuilt over the
  output faces: for output face *j*, collect distinct non-empty code entries
  from its provenance group — none means no entry, exactly one distinct entry
  is transplanted verbatim to *j*, more than one distinct entry keeps the
  refusal. Transplant applies only to single-leaf entries (first code
  `& 3 == 0`, extension nibbles consumed exactly by the entry); split entries
  keep the refusal. Leaf codes are invariant under the output rotation and
  under vertex welding (identical vertex positions), so verbatim transplant is
  geometrically exact for this class.
- `face_properties` transplant the first provenance member's property per
  output face (including empty strings, preserving alignment); provenance is
  cached with the cleaned faces per shared geometry, while annotations are
  remapped per volume.
- Unchanged-face repair keeps today's early return and untouched paint.

## Deferred (stays refused after this slice)

- Everything `exact_cleanup` refuses today (multi-shell, open shell,
  opposite-coincident faces, self-intersecting or flat shells, single flipped
  facet refused at the closed-shell check before paint is consulted).
- Non-model-part paint and texture/UV channels: no Ares analogue on this path
  (upstream resets/drops them in `reset_extra_facets`, `Model.cpp:2147-2162`).

Split-tree paint and conflicting duplicate leaf paint were implemented
subsequently by the spatial remap in
[`cli-repair-paint-remap.md`](cli-repair-paint-remap.md).

## Failure mode

Same named refusal as today (`UnsupportedProjectFeature`, existing message)
for cleanup refusals; admitted cases slice normally. No
warn-and-continue change.

## Witnesses

Parity in `cli_repair_sliced`, `--repair --slice 1`, full G-code + result.json:

- Seam-blocker leaf paint on the cube front pair over the tracked Ender-3
  fixture: duplicate painted facet, prepended degenerate facet, and paint
  only on the dropped duplicate copy — byte-equal both lanes.
- Fuzzy leaf paint over `tests/parity/painted-fuzzy/stock-fuzzy-painted-face.3mf`
  (inside the bounded painted-fuzzy admission): duplicate and degenerate
  variants named `*_seeded`, byte-equal in the seeded lane and excluded from
  the official profile (official fuzzy noise is Native-vs-Native unstable).
- Fuzzy+seam leaf paint on the same volume (stock fuzzy fixture with seam
  blocker added to the painted pair), duplicate variant, seeded.

MMU-segmentation and supported-facet paint ride the same uniform transplant
loop; they are model-census-proven by measurement (leaf-identical after
Native repair) without a dedicated G-code witness in this slice — supported
paint is not G-code-visible on the cube witness and MMU changes only a few
seeded lines there.
