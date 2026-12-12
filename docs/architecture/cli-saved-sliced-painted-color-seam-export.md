# Colour- and seam-painted meshes in saved sliced 3MF export

## Boundary

OrcaSlicer v2.5.0 slices a saved project whose part meshes carry
`paint_color` (mmu segmentation) or `paint_seam` facet painting and
writes the sliced package (`--slice 1 --export-3mf`) with both
attributes preserved. The writer emits every facet kind per
triangle with no route restriction, in the order `paint_supports`,
`paint_seam`, `paint_color`, `paint_fuzzy_skin`, then the texture
slots (`src/libslic3r/Format/bbs_3mf.cpp:355-363`, emitted at
`:7763-7810`); seam at `:7772-7777`, `paint_color` at `:7781-7786`,
codes from `FacetsAnnotation::get_triangle_as_string`
(`src/libslic3r/Model.cpp:4112-4134`). The importer reconstructs
both kinds (`bbs_3mf.cpp:4041-4042`).

Mesh-resource sharing (`SaveStrategy::ShareMesh`,
`src/OrcaSlicer.cpp:8400`) reuses an earlier volume's resource only
when the mesh identity and **every** facet annotation match:
texture slots (`bbs_3mf.cpp:7377-7378`), supported (`:7379`), seam
(`:7380`), mmu segmentation (`:7381`), fuzzy skin (`:7382`);
differing facets allocate a fresh resource (`:7387-7396`).

The accepted unsliced slices admitted `paint_color`, `paint_seam`
and `paint_fuzzy_skin` on the unsliced route only. On the sliced
route Ares still refuses every painted saved mesh at
`crates/ares-core/src/project/export/saved.rs:117-118`: the
inspection gate (`export/saved_inspection.rs:29-31`) admits the
three kinds only when the unsliced admit flag is set, although
Native slices and re-exports the same project with the painting
preserved. Below the gate the pieces for both kinds already exist:
the loader parses them (`project/model_xml.rs:202-207`) into the
domain mesh's mmu segmentation and seam facets
(`project/load/mesh_prepare.rs:72-94`), `saved_part` carries both
unconditionally (`export/geometry/saved_part.rs:30-33`), and the
XML writer emits `paint_seam` then `paint_color`
(`export/xml/mesh_model.rs:30-34`). The one gap below the gate is
the sliced sharing plan: `MeshResources::for_project(project,
false)` (`export/sliced.rs:310`) passes `admit_painted=false`
(`export/mesh_resources.rs:38,121,177-185`), so any painted
ordinary volume aborts the plan and the writer allocates a fresh
file per volume, where Native keeps one shared file for a painted
multipart object (`bbs_3mf.cpp:7371-7396`).

## The measured paint codes are GUI encodings

Colour painting sets the triangle state to
`EnforcerBlockerType(k)` with `Extruder1 = 1` (accepted
`paint_color` slice derivation); seam painting sets ENFORCER/BLOCKER
states (accepted `paint_seam` slice derivation). Per the encoding
derivation in those slices (two split-side bits then two state bits
per unsplit leaf, packed LSB-first by
`FacetsAnnotation::get_triangle_as_string`), an unsplit triangle
encodes as `4 * (state & 1) + 8 * (state & 2)`: filament 1 paints
`4` for colour, blocker paints `8` for seam. The measured seeds
carry exactly those codes on whole unsplit triangles (the wedge
project loads one filament, so filament 1 is the colour painter's
reachable code there), and the Native round-trip below confirms
Native preserves them verbatim on the sliced route. Painting a
filament that is not loaded is not a GUI-reachable state (the
painter palette offers loaded filaments only); measured on the
wedge seed it flips sliced process settings in Native alone
(prime tower on, independent support layer height off) and stays
out of scope with that cause.

## GUI reachability of the measured shapes

Each measured input is a state the GUI save writes, round-tripped
through Native unsliced export so the tracked test input is
Native-written bytes:

- Paint faces with the colour (mmu segmentation) tool, then slice
  and export. Painting is a first-class GUI tool; a saved project
  with `paint_color` triangles slices it unchanged today only in
  the unsliced route, and the sliced route refuses it outright.
- Merge colour-painted parts into one multipart object: both parts
  reference one painted mesh and the sliced writer keeps the single
  painted resource.
- The same two shapes with seam painting (`paint_seam="8"`): the
  seam painter is likewise a first-class GUI tool, merged the same
  way, and the sliced writer preserves the seam codes.

A cloned two-object painted shape was measured but is not in this
scope: on the sliced route it diverges from Native for reasons
independent of painting (below), so it stays with those causes.

## Measured slicing behaviour (Native first)

Plain-slice runs (`--slice 1 --outputdir out`, no export) on the
Native-written colour and seam inputs produce G-code identical to
Native (ordered lines, generated-by line excluded; 1597 lines for
both kinds and the unpainted control), so the slice pipeline
already consumes both kinds: mmu segmentation through the painted
region projection (`project_slice/region_slices/painted/
projection.rs:138`) and seam painting through seam placement
(`project_slice/seam_placement/paint.rs:28-56`). No slicing
behaviour is missing for these two kinds.

`paint_fuzzy_skin` on this route is different and stays deferred:
the fuzzy-paint slice admission
(`project_slice/state/painted_fuzzy.rs:11-59`) accepts only a
bounded composition (exactly one object, one instance, one volume,
classic generator, Ripple displacement) and refuses everything
else with `painted fuzzy-skin composition is outside the bounded
classic/Ripple domain`, while Native slices the measured
two-object and multipart fuzzy shapes (exit 0). Admitting fuzzy
sliced would need that pipeline widened, not just the gate.

Two pre-existing sliced divergences bound the measured shapes,
both reproduced on the unpainted control at this base: a cloned
two-object project is written by Native with the second object as
a component reusing the first object's mesh file plus thumbnail
metadata in `3D/3dmodel.model`, where Ares writes a full duplicate
mesh file and no thumbnail metadata (1968 vs 1827 bytes on the
control); the sliced sharing plan's single-object shape
(`mesh_resources.rs:38-41`) is the first cause and sliced-export
cover thumbnails the second. Neither is painting-specific, so
painted clones on the sliced route stay deferred with them.
The measured single-part and multipart shapes are otherwise
whole-archive identical on the sliced route (plate G-code banner
excluded by the comparator): one painted object file, Native and
Ares, for every measured shape.

## Included

- On the sliced saved-export route, saved meshes painted with
  `paint_color` or `paint_seam` are admitted: the inspection gate
  is a single admitted-kinds list shared by both routes (unsliced:
  colour, seam, fuzzy skin; sliced: colour, seam), with one clear
  spot where the sliced-route `paint_supports` exception from the
  other accepted chain composes at assembly (not pre-merged here:
  this base still refuses `paint_supports` sliced, and the
  unsliced route still refuses it). `saved_part` carry and writer
  emission already exist; no change expected there.
- The sliced sharing plan admits painted ordinary volumes by
  mirroring `bbs_3mf.cpp:7377-7396`: reuse requires the same mesh
  identity and equal facet annotations (the existing comparison in
  `mesh_resources.rs:121-150`); no Ares-only condition is added.
  Texture slots are not compared because texture paint has no Ares
  loader storage and stays refused at the gate on both routes, so
  every admitted mesh has empty texture facets. The selection-scope
  plan is included only if the sliced cohort reaches it with a
  painted shape; otherwise it keeps its fresh-resource fallback.
- Test inputs are the Native-round-tripped seeds, tracked as
  fixtures frozen by their sha256 (asserted in the tests); paired
  Native/Ares sliced-archive matches for colour single-part,
  colour multipart shared, seam single-part and seam multipart
  shared, in both lanes, failing-first on the final tests. The
  unsliced and sliced cohorts run in both lanes against the tests
  base to show zero P->F on both routes.

## Deferred

- `paint_fuzzy_skin` on the sliced route: needs the bounded
  fuzzy-paint admission (`painted_fuzzy.rs:11-59`) widened to the
  compositions Native slices (measured refusal above).
- Texture displacement (`paint_texture_0..7`) on both routes: no
  loader field, and the GUI-writable shape also carries the
  `texture_displacement` metadata key plus JSON/PNG layer members
  (`bbs_3mf.cpp:8266-8294,8409`), so admission needs load, write
  and sharing together.
- `paint_supports` on the unsliced route (HELD until the sliced
  chain lands) and its sliced exception composing at assembly,
  parametric shapes, and the retained-settings
  `project_settings.config` refresh.
- Painted clones (two-object shared-mesh projects) on the sliced
  route: blocked by the two pre-existing divergences above
  (sliced sharing plan shape and sliced cover-thumbnail metadata),
  measured on the unpainted control.

## Public verification

Run both executables with `--slice 1 --arrange 0 --export-3mf
export.3mf input.3mf` on each tracked Native-written fixture and
compare whole archives with the sliced comparator (plate G-code
generated-by line and plate JSON checked as in the existing sliced
harness), in both lanes, failing-first on the final tests. The
sliced and unsliced export cohorts run in both lanes against the
tests base to show zero P->F and no newly admitted or refused
shape beyond this scope.
