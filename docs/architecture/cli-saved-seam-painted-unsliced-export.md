# Seam-painted meshes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0. On the unsliced `--export-3mf` route the writer
emits per-triangle facet attributes for every volume with no route
restriction, in the order `paint_supports`, `paint_seam`,
`paint_color`, `paint_fuzzy_skin`, then one `paint_texture_N` per
texture-displacement slot (`src/libslic3r/Format/bbs_3mf.cpp:355-363`,
emitted at `:7763-7807`); `paint_seam` is written from the volume's
seam facets at `bbs_3mf.cpp:7772-7777`. The importer reconstructs
seam facets from that attribute (`bbs_3mf.cpp:4041`; selection
rebuild `:5386-5398`).

Mesh-resource sharing (`SaveStrategy::ShareMesh`, requested by the
CLI saved-project route at `src/OrcaSlicer.cpp:8400`) reuses an
earlier volume's resource only when the mesh pointer, the geometry
and **all** facet annotations match: supported facets
(`bbs_3mf.cpp:7379`), seam facets (`:7380`), mmu segmentation facets
i.e. `paint_color` (`:7381`), fuzzy skin facets (`:7382`) and every
texture-displacement slot (`:7377-7378`). Differing facets allocate a
fresh resource and the first owner keeps the key (`:7387-7396`).

The accepted `paint_color` slice admitted only `paint_color` on
this route and deferred the other facet kinds; Ares still refuses
every seam-painted saved mesh at
`crates/ares-core/src/project/export/saved.rs:117-118`: the
inspection (`export/saved_inspection.rs:3-30`) admits only
`paint_color` on the unsliced route and refuses every other
non-empty `paint_*` attribute (`painted saved mesh`, exit 243),
although Native round-trips the same project unchanged. Below the
gate the pieces already exist for `paint_seam` except the export
mesh field and the writer emission: the loader parses it
(`project/model_xml.rs:206-207`) into the domain mesh's seam facets
(`project/load/mesh_prepare.rs:87-92`), the sharing key already
compares the seam set (`export/mesh_resources.rs:167-173`) with
differing facets allocating fresh (`:148-157`), and the XML writer
already emits `paint_color` (`export/xml/mesh_model.rs:28-29`).
`saved_part` carries only the mmu segmentation facets
(`export/geometry/saved_part.rs:30`); the export `Mesh` has no
seam field (`export/geometry.rs:17`).

## The measured paint codes are GUI encodings

The test seeds paint unsplit triangles with the single-nibble codes
`4` and `8`. These are exactly the codes the GUI seam-paint tool
writes. Painting sets the triangle state to `EnforcerBlockerType`
— `ENFORCER = 1`, `BLOCKER = 2`
(`src/libslic3r/TriangleSelector.hpp:24-35`). The seam gizmo stores
painting into the volume's seam facets
(`src/slic3r/GUI/Gizmos/GLGizmoSeam.cpp:296`) and restores it by
deserializing them (`GLGizmoSeam.cpp:332`).
`TriangleSelector::serialize` pushes, per unsplit leaf, the two
split-side bits then the two state bits
(`src/libslic3r/TriangleSelector.cpp:1742-1743`, simple-case push
at `:1783-1785`), and `FacetsAnnotation::get_triangle_as_string`
packs each 4-bit group into one hex digit with the first-pushed
bit as the least significant bit (`src/libslic3r/Model.cpp:4112-4134`,
loop at `:4123`). An unsplit triangle therefore encodes as
`4 * (state & 1) + 8 * (state & 2)`: enforcer paints `4`, blocker
paints `8`. The tracked seam-paint fixtures carry exactly these
codes, corroborating the derivation.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes:

- Paint faces with the seam-painting tool, then save. Painting is
  a first-class GUI tool, so a saved project with `paint_seam`
  triangles is routine; today none of them unsliced-round-trips in
  Ares at all.
- Clone a seam-painted object. Cloning copies the object with its
  shared mesh (`src/slic3r/GUI/Plater.cpp:22529` `clone_selection`),
  painting included, so the writer reuses the owner's seam-painted
  resource for the clone (`bbs_3mf.cpp:7371-7381`).
- Merge seam-painted parts into one multipart object: both parts
  reference one seam-painted mesh file and Native keeps it shared.

## Included

- On the unsliced route, saved meshes painted with `paint_seam`
  are admitted: the inspection gate admits `paint_seam` alongside
  the already-admitted `paint_color` (still refusing
  `paint_supports`, `paint_fuzzy_skin` and `paint_texture_*`),
  `saved_part` carries the loaded seam facets into a new
  export-mesh field mirroring `paint_color`, and the XML writer
  emits `paint_seam` in upstream attribute order (before
  `paint_color`, `bbs_3mf.cpp:7772-7785`). The full-CLI-slice
  route keeps refusing every `paint_*` attribute exactly as today.
- Sharing compares exactly the facet sets of
  `bbs_3mf.cpp:7379-7382` — supported, seam, mmu segmentation
  (`paint_color`) and fuzzy skin (`mesh_resources.rs:167-173`) —
  no change needed there; the texture slots of
  `bbs_3mf.cpp:7377-7378` are not compared because texture paint
  has no Ares loader storage and stays refused at the gate, so
  every admitted mesh has empty texture facets on both sides.
  Differing `paint_seam` allocates a fresh resource, as upstream.
- Measured shapes: two objects sharing one seam-painted mesh
  (clone shape), two objects with differing seam codes (fresh
  resources), one multipart object whose two parts share one
  seam-painted mesh, plus the existing unpainted shared-mesh
  control.

## Deferred

- `paint_supports` and `paint_fuzzy_skin` on the unsliced route:
  the loader parses both (`project/model_xml.rs:200-207`) but the
  unsliced writer emits neither today (only `paint_color` at
  `export/xml/mesh_model.rs:28-29`, plus `paint_seam` here); the
  gate keeps refusing them.
- Texture displacement (`paint_texture_0..7`,
  `bbs_3mf.cpp:359-363`): no loader field exists, and upstream
  sharing compares every texture slot (`bbs_3mf.cpp:7377-7378`),
  so admission needs load, write and sharing together.
- `paint_seam`/`paint_color` admission on the sliced route (still
  refused there), parametric shapes, and the retained-settings
  `project_settings.config` refresh.

## Public verification

Generate each input at test time with live Native by round-tripping
a tracked seed carrying the shapes above (no committed Native
output). Run both executables with `--arrange 0 --export-3mf` (no
`--slice`) and compare whole archives (3D/Objects/*.model and
model_settings object records unordered, the rest strict), in both
lanes, failing-first on the final tests. The unsliced export
cohort and the sliced-route cohort run in both lanes against the
tests base to show zero P->F and no newly admitted or refused
sliced shape.
