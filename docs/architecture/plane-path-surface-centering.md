# Plane-path surface centering

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
copies `center_of_surface_pattern` into the fill group and passes it to the
generator for top solid infill and bottom surfaces. The Rust destinations are
`project_slice/group_fills` and `project_slice/fill_entities/plane_path.rs`.
See `src/libslic3r/Fill/Fill.cpp:939–951`, `:367`, `:396` and `:1453–1456`.

`Each_Model` requests connected-body preparation even when separated infills
are disabled. Visible Archimedean Chords and Octagram Spiral select the body
of the layer island with the greatest positive overlap. Reuse the connected
body lookup in `project_slice/prepare_infill/external_surfaces`. When no body
matches, use the whole print object's box. See `PrintObject.cpp:740–765`
and `Fill/Fill.cpp:1307–1329`, `:1482–1486`.

`fill/plane_path.rs` rotates the surface into the fill frame. `Each_Surface`
uses the snug bounds of that rotated surface, expanded by epsilon and fill
spacing. `Each_Model` uses the selected box rotated into the fill frame.
`Each_Assembly` uses the extended object box in that frame. Sparse infill
uses the rotated selected box and the sparse polyline clipper. This replaces
the previous fixed snug bounds for visible fills. Octree selection and fill
ordering are separate work. See `Fill/FillPlanePath.cpp:90–143`
and `Fill/FillBase.cpp:1715–1728`.

The public slice API and CLI comparison uses Archimedean Chords on two
disconnected cubes in one mesh. The per-surface control must match Native.
The per-model case shears both cubes so the top and body centers differ.
The per-model and per-assembly settings must change the Native top extrusion
paths relative to the control and match Native through the whole-output
comparator.
