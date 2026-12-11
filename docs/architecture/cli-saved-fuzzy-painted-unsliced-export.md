# Fuzzy-skin-painted meshes in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0. On the unsliced `--export-3mf` route the writer
emits per-triangle facet attributes for every volume with no route
restriction, in the order `paint_supports`, `paint_seam`,
`paint_color`, `paint_fuzzy_skin`, then one `paint_texture_N` per
texture-displacement slot (`src/libslic3r/Format/bbs_3mf.cpp:355-363`,
emitted at `:7763-7807`); `paint_fuzzy_skin` is written from the
volume's fuzzy skin facets at `bbs_3mf.cpp:7790-7797`. The importer
reconstructs fuzzy skin facets from that attribute
(`bbs_3mf.cpp:4043`; selection rebuild `:5394-5401`).

Mesh-resource sharing (`SaveStrategy::ShareMesh`, requested by the
CLI saved-project route at `src/OrcaSlicer.cpp:8400`) reuses an
earlier volume's resource only when the mesh pointer, the geometry
and **all** facet annotations match: supported facets
(`bbs_3mf.cpp:7379`), seam facets (`:7380`), mmu segmentation facets
i.e. `paint_color` (`:7381`), fuzzy skin facets (`:7382`) and every
texture-displacement slot (`:7377-7378`). Differing facets allocate a
fresh resource and the first owner keeps the key (`:7387-7396`).

The accepted `paint_color` and `paint_seam` slices admitted only
those two facet kinds on this route and deferred the rest; Ares still
refuses every fuzzy-skin-painted saved mesh at
`crates/ares-core/src/project/export/saved.rs:117-118`: the
inspection (`export/saved_inspection.rs:29`) admits only
`paint_color` and `paint_seam` on the unsliced route and refuses
every other non-empty `paint_*` attribute (`painted saved mesh`,
exit 243), although Native round-trips the same project unchanged.
Below the gate the pieces already exist for `paint_fuzzy_skin`
except the export mesh field and the writer emission: the loader
parses it (`project/model_xml.rs:204-205`) into the domain mesh's
fuzzy skin facets (`project/load/mesh_prepare.rs:80-85`), the
sharing key already compares the fuzzy set
(`export/mesh_resources.rs:167-174`) with differing facets
allocating fresh, and the XML writer already emits `paint_seam`
and `paint_color` (`export/xml/mesh_model.rs:29-34`). `saved_part`
carries only the mmu segmentation and seam facets
(`export/geometry/saved_part.rs:30,33`); the export `Mesh` has no
fuzzy field (`export/geometry.rs:17-18`).

## The measured paint code is the GUI encoding

The test seeds paint unsplit triangles with the single-nibble code
`4`. This is the only code the GUI fuzzy-skin tool writes: fuzzy
skin paints a single state, `EnforcerBlockerType::FUZZY_SKIN =
ENFORCER = 1` (`src/libslic3r/TriangleSelector.hpp:24-35`; a higher
state in the file is reset to NONE by the GUI,
`src/slic3r/GUI/Gizmos/GLGizmoFuzzySkin.cpp:400`). The gizmo stores
painting into the volume's fuzzy skin facets
(`GLGizmoFuzzySkin.cpp:367`) and restores it by deserializing them
(`GLGizmoFuzzySkin.cpp:401`). `TriangleSelector::serialize` pushes,
per unsplit leaf, the two split-side bits then the two state bits,
and `FacetsAnnotation::get_triangle_as_string` packs each 4-bit
group into one hex digit with the first-pushed bit as the least
significant bit (`src/libslic3r/Model.cpp:4112-4134`). An unsplit
triangle therefore encodes as `4 * (state & 1) + 8 * (state & 2)`:
the fuzzy state paints `4`. The tracked fuzzy-paint fixture
carries exactly this code, corroborating the derivation.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes:

- Paint faces with the fuzzy-skin tool, then save. Painting is a
  first-class GUI tool, so a saved project with `paint_fuzzy_skin`
  triangles is routine; today none of them unsliced-round-trips in
  Ares at all.
- Clone a fuzzy-painted object. Cloning copies the object with its
  shared mesh (`src/slic3r/GUI/Plater.cpp:22529` `clone_selection`),
  painting included, so the writer reuses the owner's fuzzy-painted
  resource for the clone (`bbs_3mf.cpp:7371-7382`).
- Merge fuzzy-painted parts into one multipart object: both parts
  reference one fuzzy-painted mesh file and Native keeps it shared.
- Two objects differing in fuzzy paint (one painted, one
  unpainted): differing fuzzy facets allocate fresh resources.

## Included

- On the unsliced route, saved meshes painted with
  `paint_fuzzy_skin` are admitted: the inspection gate admits
  `paint_fuzzy_skin` alongside the already-admitted `paint_color`
  and `paint_seam` (still refusing `paint_supports` and
  `paint_texture_*` on this base), `saved_part` carries the loaded
  fuzzy skin facets into a new export-mesh field mirroring
  `paint_seam`, and the XML writer emits `paint_fuzzy_skin` in
  upstream attribute order (after `paint_color`,
  `bbs_3mf.cpp:7790-7797`). The full-CLI-slice route keeps refusing
  every `paint_*` attribute exactly as today.
- Sharing compares exactly the facet sets of
  `bbs_3mf.cpp:7379-7382` — supported, seam, mmu segmentation
  (`paint_color`) and fuzzy skin (`mesh_resources.rs:167-174`) —
  no change needed there; the texture slots of
  `bbs_3mf.cpp:7377-7378` are not compared because texture paint
  has no Ares loader storage and stays refused at the gate, so
  every admitted mesh has empty texture facets on both sides.
  Differing `paint_fuzzy_skin` allocates a fresh resource, as
  upstream.
- Measured shapes: two objects sharing one fuzzy-painted mesh
  (clone shape), two objects differing in fuzzy paint (one painted,
  one unpainted; fresh resources), one multipart object whose two
  parts share one fuzzy-painted mesh, plus the existing unpainted
  shared-mesh control.

## Deferred

- `paint_supports` on the unsliced route: a sliced-route admission
  on another accepted chain already defines the export-`Mesh`
  `paint_supports` representation, extension of that one field on
  the unsliced route waits for that chain to land; the gate keeps
  refusing it here.
- Texture displacement (`paint_texture_0..7`,
  `bbs_3mf.cpp:359-363`): no loader field exists, and upstream
  sharing compares every texture slot (`bbs_3mf.cpp:7377-7378`),
  so admission needs load, write and sharing together.
- `paint_fuzzy_skin`/`paint_seam`/`paint_color` admission on the
  sliced route (still refused there), parametric shapes, and the
  retained-settings `project_settings.config` refresh. That
  refresh is out of scope here in a specific way: Native trims
  retained filament-setting arrays to the used slot count on
  save, and its slot count is not idempotent for a project whose
  stored arrays disagree with its used slots (measured here:
  3 stored slots round-trip to 5, then to 4, under the same
  unsliced save). Ares retains the loaded arrays verbatim, so
  such a project differs in `project_settings.config` alone,
  independently of facet painting; the differing-shape seed
  carries stored arrays Native round-trips unchanged.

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
