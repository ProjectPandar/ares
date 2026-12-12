# Painted meshes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0. On the unsliced `--export-3mf` route the writer
emits per-triangle facet attributes for every volume with no route
restriction: `paint_supports`, `paint_fuzzy_skin`, `paint_seam` and
`paint_color` (`src/libslic3r/Format/bbs_3mf.cpp:355-358`), plus one
`paint_texture_N` attribute per texture-displacement layer slot
(`bbs_3mf.cpp:359-363`, emitted at `:7803-7807`); `paint_color` is
written from the volume's mmu segmentation facets at
`bbs_3mf.cpp:7781-7786`. The importer reconstructs all four facet
kinds and every texture slot from those attributes
(`bbs_3mf.cpp:4042`, `:4045`; selection rebuild `:5386-5398`, texture
`:5402-5412`).

Mesh-resource sharing (`SaveStrategy::ShareMesh`, requested by the
CLI saved-project route at `src/OrcaSlicer.cpp:8400`) reuses an
earlier volume's resource only when the mesh pointer, the geometry
and **all** facet annotations match: supported facets
(`bbs_3mf.cpp:7379`), seam facets (`:7380`), mmu segmentation facets
i.e. `paint_color` (`:7381`), fuzzy skin facets (`:7382`) and every
texture-displacement slot (`:7377-7378`). Differing facets allocate a
fresh resource and the first owner keeps the key (`:7387-7396`).

Prior slices admitted only unpainted meshes on this route; their
Deferred lists name painted facets, and the accepted non-ordinary
slice records the painted-shared case as deferred/unmeasured (a
painted part whose mesh and facet annotations all match is shared
upstream). Ares refuses every painted saved mesh at
`crates/ares-core/src/project/export/saved.rs:117-118`: the inspection
(`export/saved_inspection.rs:3-26`) scans the raw split-mesh bytes for
any non-empty `paint_*` attribute and refuses the whole export
(`painted saved mesh`, exit 243), although Native round-trips the same
project unchanged. Below the gate the pieces already exist for
`paint_color` only: the loader parses it
(`project/model_xml.rs:202-203`) into the domain mesh's mmu
segmentation facets, the sharing key already compares all four facet
sets (`export/mesh_resources.rs:165-173`) with differing facets
allocating fresh (`:148-157`), and the XML writer already emits
`paint_color` (`export/xml/mesh_model.rs:28-29`). `model_part`
currently defaults the export `paint_color` empty
(`export/geometry/saved_part.rs:71`), unreachable behind the gate,
and `is_unpainted_split_part` (`mesh_resources.rs:175-180`) excludes
every painted part from the sharing plan.

## The measured paint codes are GUI encodings

The test seeds paint unsplit triangles with the single-nibble codes
`4` and `8`. These are exactly the codes the GUI color-paint tool
writes for a two-filament project. Painting with filament `k` sets
the triangle state to `EnforcerBlockerType(k)` — `Extruder1 = 1`,
`Extruder2 = 2` (`src/libslic3r/TriangleSelector.hpp:24-35`; the
segmentation reader selects painted facets by
`EnforcerBlockerType(extruder_idx)`,
`src/libslic3r/MultiMaterialSegmentation.cpp:1280`).
`TriangleSelector::serialize` pushes, per unsplit leaf, the two
split-side bits then the two state bits
(`src/libslic3r/TriangleSelector.cpp:1742-1743`, `:1783-1785`), and
`FacetsAnnotation::get_triangle_as_string` packs each 4-bit group
into one hex digit with the first-pushed bit as the least significant
bit (`src/libslic3r/Model.cpp:4112-4134`, loop at `:4123`). An unsplit
triangle therefore encodes as `4 * (state & 1) + 8 * (state & 2)`:
filament 1 paints `4`, filament 2 paints `8`. The tracked GUI-saved
fixtures `tests/parity/painted-beam/` and
`tests/parity/painted-side-cut/` carry exactly these codes (`4`, `8`,
and `481` for a split segment), corroborating the derivation.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes:

- Paint faces with the color-painting tool, then save. Painting is a
  first-class GUI tool, so a saved project with `paint_color`
  triangles is routine; today none of them unsliced-round-trips in
  Ares at all.
- Clone a painted object. Cloning copies the object with its shared
  mesh (`src/slic3r/GUI/Plater.cpp:22529` `clone_selection`;
  `src/slic3r/GUI/Selection.cpp:3293`
  `paste_objects_from_clipboard`), painting included, so the writer
  reuses the owner's painted resource for the clone
  (`bbs_3mf.cpp:7371-7392`).
- Merge painted parts into one multipart object: both parts reference
  one painted mesh file and Native keeps it shared.

## Included

- On the unsliced route, saved meshes painted with `paint_color` are
  admitted: the inspection gate discriminates by attribute name and
  admits `paint_color` (still refusing `paint_supports`,
  `paint_seam`, `paint_fuzzy_skin` and `paint_texture_*`), `saved_part`
  carries the loaded mmu segmentation facets into the export
  `paint_color` the writer already emits, and the saved-route sharing
  plan admits painted split parts. The full-CLI-slice route keeps
  refusing every `paint_*` attribute exactly as today.
- Sharing compares exactly the facet sets of `bbs_3mf.cpp:7379-7382`
  — supported, seam, mmu segmentation (`paint_color`) and fuzzy skin
  (`mesh_resources.rs:165-173`) — no extra or missing set. The texture
  slots of `bbs_3mf.cpp:7377-7378` are not compared because texture
  paint has no Ares loader storage and stays refused at the gate, so
  every admitted mesh has empty texture facets on both sides.
  Differing `paint_color` allocates a fresh resource, as upstream.
- Measured shapes: two objects sharing one painted mesh (clone shape),
  two objects with differing paint codes (fresh resources), one
  multipart object whose two parts share one painted mesh, plus the
  existing unpainted shared-mesh control.

## Deferred

- `paint_supports`, `paint_seam` and `paint_fuzzy_skin` on the unsliced
  route: the loader parses all three (`project/model_xml.rs:200-207`)
  but the unsliced writer emits none of them today (only `paint_color`
  at `export/xml/mesh_model.rs:28-29`); the gate keeps refusing them.
- Texture displacement (`paint_texture_0..7`,
  `bbs_3mf.cpp:359-363`): no loader field exists, and upstream sharing
  compares every texture slot (`bbs_3mf.cpp:7377-7378`), so admission
  needs load, write and sharing together.
- `paint_color` admission on the sliced route (still refused there),
  parametric shapes, and the retained-settings
  `project_settings.config` refresh.

## Public verification

Generate each input at test time with live Native by round-tripping a
tracked seed carrying the shapes above (no committed Native output).
Run both executables with `--arrange 0 --export-3mf` (no `--slice`) and
compare whole archives (3D/Objects/*.model and model_settings object
records unordered, the rest strict), in both lanes, failing-first on
the final tests. The unsliced export cohort and the sliced-route
cohort run in both lanes against the tests base to show zero P->F and
no newly admitted or refused sliced shape.
