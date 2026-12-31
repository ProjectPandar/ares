# Texture displacement (2.5.5) — TODO 776, step 1 survey

Boundary: `OrcaSlicer/src/libslic3r/TextureBake/*` (4,151 lines), the texture
volume data in `Model.hpp/.cpp`, and reading/writing in
`Format/bbs_3mf.cpp`. The window (`GLGizmoTextureDisplacement.cpp`, 8,990
lines) and the UV editor are a later slice. The reference project
`~/ares-evidence/w33/todo776/tex-ref.3mf` was saved by the real 2.5.5 window
on display `:279` (base: `tests/parity/saved-fuzzy-painted/fuzzdiffer.3mf`,
Bambu Lab X1 Carbon, 4-triangle tetra painted on slot 0).

## (a) What the tool does, in plain words, and its settings

Texture displacement turns a height image (or a colour image's luminance)
painted onto part of a model into real geometry. Up to eight layers can be
painted on one volume; each layer has its own paint mask and image. The
gizmo's Paint controls are brush / face / connected-area flood fill, circle or
sphere brush, brush radius, smart-fill angle, Paint/Erase, and Select whole
model / Erase whole model (`GLGizmoTextureDisplacement.cpp:522-562,
7440-7560`). The View group offers Normal (real geometry), Fast (shaded
preview), Checker, Distortion, wireframe and Auto rebuild
(`:7560-7640`). The panel has Standard and Pro modes (`:7357-7390`); Standard
pins a fixed remesh + adaptive subdivision recipe (remesh 1.0 mm, sharp angle
40°, max edge 20 mm, detail 0.02 mm, min edge 0.1 mm, edge detail 0.4 mm,
colour detail 0.25 mm; `:6688-6740`) and exposes only the triangle budget.
Pro exposes the preparation controls (`:8377-8850`).

Per-layer settings (`TextureDisplacement.hpp:209-383`, panel
`:7846-8220`): `name`, `path`/`path_in_3mf`, `image_data`, `depth_mm`
(default 0.4 mm), `tiling_scale` (12.5 mm), `rotation_deg`, `offset`,
`invert`, `midlevel` (0 = outward only, 0.5 = mid-grey neutral), `smoothing`
(0..1 blur of the decoded height), `edge_smoothing` and
`edge_smoothing_amount`, `tile_enabled` and `tile_method`
(Repeat/MirroredRepeat), `projection_method` (Triplanar, Cylindrical,
Spherical, Unwrap LSCM, From view, Model UV), `lscm_seam_angle_deg`
(default 30°), `island_padding_mm`, `lscm_seam_edges`, `view_project_right`,
`view_project_up`, `view_project_projective`, `view_project_matrix`,
`islands`, `island_groups`, `lscm_uv_overrides`, `blend_mode`
(Add/Subtract/Multiply/Divide/Override), `color_enabled`. Live image
adjustments (`brightness`, `contrast`, `sharpness`, `blur`, `hue_deg`) are
preview-only and deliberately not serialized (`:328-338`; panel
`:5082-5190`).

Per-volume stack settings (`TextureDisplacement.hpp:386-473`, panel
`:8567-8850`): `displace_border` (default true), `smooth_enabled`,
`smooth_strength` (0.3), `smooth_iterations` (2), `smooth_skip_border`,
`pipeline_v2` (default true), `v2_refine_mm` (0 = automatic),
`v2_regularize`, `v2_max_triangles_k` (-1 = automatic, 0 = no
simplification), `v2_relocate`, `v2_flip_edges` (default true),
`color_mix_enabled`, `color_mix_count` (8), `color_despeckle` (2),
`active_slot`, `panel_mode`. The panel labels include "Displace up to the
border", "Smooth result"/"Passes"/"Ignore outer ring", "Experimental:
classic bake pipeline", "Align mesh to texture edges", "Clean up slivers",
"Quality" (Auto/Resolution), "Triangles"/"Budget", "Subdivide", "Preview
subdivision", "Remesh", "Target edge", "Keep sharp edges" and the
`Bake`/`Stop`/`Close` buttons (`:8483-8990`). LSCM/UV-editor controls add
"Open UV editor", seam marking, "Capture current view", "Project only on
visible", "Projection frame", "Opacity", "Apply projection frame" and island
join/cut/average commands (`:8000-8230`, `:2950-3520`).

## (b) `TextureBake` functions, lines, inputs, outputs, threads, libraries

All functions are deterministic: no random number generator is used in
`TextureBake/*` or `TextureDisplacement.cpp` (no `rand`, `random`, `mt19937`
or time-seeded choice). Parallelism is Intel TBB (`tbb::parallel_for`,
`tbb::parallel_reduce`, `tbb::parallel_sort`); callbacks documented as
concurrent (`PipelineSettings::painted`, `paint_within`, `SubdivideWithinFn`)
must be thread-safe. Libraries: TBB, Boost.Log and Boost.Filesystem in
`TextureBakeDebug.cpp`/`TextureBakePipeline.cpp`; `Vec3f/Vec2f/Matrix` from
`Point.hpp`/Eigen; no CGAL, admesh, nlohmann JSON, OpenGL or wxWidgets in
`TextureBake/*`. (CGAL appears in `TextureDisplacement.cpp`'s LSCM unwrap and
mesh preparation, outside this boundary; nlohmann JSON is in
`TextureDisplacement.cpp`.)

| Function (`file:line`) | Inputs → outputs | Notes |
|---|---|---|
| `weld_vertices` (`TextureBakeIndex.cpp:11-28`) | positions + quantisation grid → `WeldResult {vertex_id, unique_count}` | open-addressed `QuantizedPointMap` (`TextureBakeIndex.hpp:15-154`); grids 100 µm export, 10 µm geometry, 1 µm decimation (`:19-21`). Serial. |
| `to_soup` / `to_indexed_triangle_set` (`TextureBakeMesh.cpp:14-44`, `:46-78`) | indexed mesh (+ per-face excluded/color) → `TriSoup` and back | `TriSoup` is non-indexed `pos/nrm/exclude_weight` (`TextureBakeIndex.hpp:157-166`); `to_indexed_triangle_set` welds at geometry grid, drops zero-area triangles, optionally carries `face_color`. Serial. |
| `to_indexed`, `to_indexed_fast`, `to_non_indexed`, `subdivide` (`TextureBakeSubdivide.cpp:283-312`, `:312-395`, `:395-425`, `:426-492`) | `TriSoup`, target edge mm, excluded flags, fast/safety cap/within callback → `SubdivideResult {geometry, face_parent_id, safety_cap_hit}` | global marked-edge red-green refinement; 30° sharp-edge split, 12 iterations max, 16M safety cap, graded `SUBDIVIDE_GRADE=1.0` (`TextureBakeSubdivide.hpp:22-33,62-90`). TBB `parallel_for`/`parallel_reduce` in passes and indexers (`TextureBakeSubdivide.cpp:127,167,325,407,465`). |
| `regularize_mesh` (`TextureBakeRegularize.cpp:56-400`) | `TriSoup`, `face_parent_id`, max edge, `RegularizeOptions` → `RegularizeResult {geometry, face_parent_id, collapse_count, reject_stats}` | short-edge collapse with aspect/slack/normal/link gates; TBB parallel scan at `:303`. |
| `relocate_to_contours` (`TextureBakeRelocate.cpp:32-211`) | `TriSoup`, `HeightSampleFn`, `RelocateSettings`, locked flags → `RelocateResult {geometry, moved, rejected}` | tangential Newton steps onto height-map contour; TBB `parallel_for` at `:101,123`. |
| `flip_edges_to_height` (`TextureBakeFlip.cpp:22-219`) | `TriSoup`, `face_parent_id`, `HeightSampleFn`, `FlipSettings`, locked flags → `FlipResult {geometry, face_parent_id, flipped}` | chooses quad diagonal by midpoint height error; TBB `parallel_for`/`parallel_sort` at `:80,113,132`. |
| `apply_displacement` (`TextureBakeDisplace.cpp:20-292`) | `TriSoup`, `HeightSampleFn`, `DisplaceSettings`, `DisplaceBounds`, progress → `TriSoup` | one smooth area-weighted normal per unique welded position; copies move identically; TBB `parallel_for` at `:131,228,242,280`. |
| `decimate` (`TextureBakeDecimate.cpp:105-572`) | `TriSoup`, target triangles, harvest flags/tolerance, locked faces, progress, optional `face_color` → `DecimateResult {geometry, face_color, locked_over_budget, target_cost_detail}` | quadric error metric with crease quadrics, flat harvesting, valence cap; TBB `parallel_for` over faces at `:166`. |
| `count_edge_defects`, `count_area_slivers`, `resolve_t_junctions` (`TextureBakeRepair.cpp:32-60`, `:62-73`, `:75-241`) | `TriSoup` (+ `RepairOptions`, optional `face_color`) → counts / `TriSoup` | T-junction split fan; export grid 100 µm; serial (hash maps). |
| `clamp_below_bottom`, `snap_bottom_to_flat` (`TextureBakePipeline.cpp:33-49`, `:51-127`) | `TriSoup` + bottom Z (+ tolerance) → in-place / moved count | bottom-plane clamp and gated snap; serial. |
| `run_pipeline` (`TextureBakePipeline.cpp:129-403`) | input `TriSoup`, `HeightSampleFn`, `PipelineSettings`, bounds, `PipelineMode`, excluded flags, progress, optional debug recorder and colour sampler → `PipelineResult` | stage order `subdivide → [regularize → re-subdivide] → [paint] → [relocate] → [flip] → displace → [decimate] → bottom clamp/snap → [repair]` (`TextureBakePipeline.hpp:4-15`); `Bake` keeps parent map and skips decimate/repair, `Export` does the full sequence (`:38-44`); TBB at `:224,304`. |
| `BakeStageRecorder`, `bake_stage_topology`, `dump_bake_stages` (`TextureBakeDebug.cpp:31-227`) | stage meshes/timings → snapshots/OBJ files | debug-only capture, no effect when disabled (`TextureBakeDebug.hpp:15-126`). |

The height callback is supplied by the caller (`HeightSampleFn`,
`TextureBakeDisplace.hpp:24-25`); `TextureDisplacement.cpp`'s
`build_texture_displacement` (classic path `:3495-3608`) or the v2 pipeline
(`:2726-3025`) prepares it from the decoded layer textures, projection,
paint masks and blend modes. The GUI jobs run these on the UI job worker
(`TextureDisplacementBakeJob.cpp:41-93`, `TextureDisplacementPrepareJob.cpp`).

## (c) What a project stores, and when the mesh is baked

The real window's saved archive (`tex-ref.3mf`, 19 members) stores:

- `3D/Objects/<name>_<id>.model` (and root `3D/3dmodel.model` for the object
  definition): every painted triangle carries one XML attribute per used slot,
  `paint_texture_0` … `paint_texture_7`, whose value is the `FacetsAnnotation`
  triangle code string (the same encoding as `paint_supports`/`paint_color`;
  in `tex-ref.3mf` four triangles have `paint_texture_0="4"`). Upstream reads
  them at `bbs_3mf.cpp:4046-4051` and `:5930-5935` (into the interim geometry
  arrays at `:860-883`) and rebuilds `ModelVolume::texture_displacement_facet
  (slot)` at `:5412-5424` and `:5605-5617`; the writer emits them at
  `:7808-7821`.
- `Metadata/model_settings.config`: the volume's metadata has
  `<metadata key="texture_displacement" value="Metadata/texture_displacement/
  <volume-id>.json"/>` (writer `bbs_3mf.cpp:8297-8302`; reader at `:3357-3388`,
  called from the volume metadata loops `:5438-5439` and `:5624-5625`).
- `Metadata/texture_displacement/<volume-id>.json`: UTF-8 JSON with
  `"version": 1`, `"options"` (all `TextureDisplacementOptions` fields,
  `TextureDisplacement.cpp:5768-5790`) and `"layers"` (all
  `TextureDisplacementLayer` fields: `slot`, `name`, `path`,
  `path_in_3mf`, `depth_mm`, `tiling_scale`, `rotation_deg`, `offset`,
  `invert`, `midlevel`, `smoothing`, `edge_smoothing`,
  `edge_smoothing_amount`, `auto_connect_islands`, `tile_enabled`,
  `tile_method`, `projection_method`, `blend_mode`, `color_enabled`,
  `lscm_seam_angle_deg`, `island_padding_mm`, `view_project_right`,
  `view_project_up`, `view_project_projective`, `view_project_matrix`,
  `lscm_seam_edges`, `islands`, `island_groups`, `lscm_uv_overrides`;
  `:5792-5851`). Reader defaults missing keys, rejects invalid JSON or
  wrong-typed numeric arrays, and rejects a slot outside 0..7
  (`:5854-5978`). `preview_adjust` is not stored (`TextureDisplacement.hpp:
  328-338`); `path` is informational, images come only from the archive
  (`bbs_3mf.cpp:3366-3383`).
- `Metadata/texture_displacement/<volume-id>_<slot>.png`: the raw encoded
  PNG bytes for each non-empty layer (`bbs_3mf.cpp:8283-8294`), written with
  `MZ_NO_COMPRESSION`; JSON is deflated (`:8299`). Upstream extracts every
  member under the prefix case-insensitively into
  `m_texture_displacement_files` (`:2100-2105`), and `_apply_texture_displacement`
  restores the PNG into `layer.image_data` (`:3374-3384`). The window's
  archive is 317,344 bytes for `Bark.png` at `104_0.png`, 1,185 bytes JSON.
- Model UV (`ModelVolume::texture_uv`, `Model.hpp:984-1002`) is a runtime
  channel for imported textured OBJ; it is not stored by the 3MF writer.

**When is the mesh baked?** Only when the user presses `Bake` (or Standard
mode's `bake_standard`) in the gizmo. `bake` snapshots the painted parts and
queues `TextureDisplacementBakeJob` (`GLGizmoTextureDisplacement.cpp:6647-6686`;
`TextureDisplacementBakeJob.cpp:41-93`). `finalize` commits only parts whose
mesh actually moved (`TextureDisplacementBakeJob.cpp:97-137`): it replaces
`volume->set_mesh(...)`, gives a new volume id, transfers the other facet
paintings across a topology change, merges colour into
`mmu_segmentation_facets`, clears the consumed texture paint masks, and keeps
the layer definitions/options (`:180-286`). Slicing alone does **not** bake:
no slice path calls `build_texture_displacement`; an unbaked project slices
its undisplaced base mesh, while a baked project's saved mesh is ordinary
displaced geometry and slices normally. (The 3MF still carries the layers and
options after Bake; only the paint masks are cleared; `:259-274`.)

## (d) What Ares does today (open, save, slice) — data loss

Reference command-line check on `tex-ref.3mf` with the current Ares binary:
`ares --export-3mf out.3mf tex-ref.3mf` fails (return `-13`, "Project export
to out.3mf failed"); `ares --slice 1 --outputdir slice tex-ref.3mf` succeeds
(exit 0) and slices the base tetrahedron without relief.

| Stage | Ares today | Result for texture data |
|---|---|---|
| Open | `project/model_xml.rs:270-286` parses only `paint_supports`, `paint_color`, `paint_fuzzy_skin`, `paint_seam`, `face_property`; unknown triangle attributes (`paint_texture_0..7`) are ignored. `project/load/mesh_prepare.rs:65-85` builds only the four known facet annotations. Volume metadata is parsed generically but only known keys are copied into `Project`; `texture_displacement` metadata is ignored. `saved_assets.rs:170-176` treats `Metadata/texture_displacement/*` as unknown archive members and skips them; no PNG/JSON is loaded. | Paint mask, layer JSON and PNG are not loaded. |
| Save (CLI unsliced `--export-3mf`) | `project/export/saved.rs:121-126` calls `saved_inspection::has_painted_triangles`; `saved_inspection.rs:8-13` admits only `paint_color`, `paint_seam`, `paint_fuzzy_skin`, `paint_supports`, so any `paint_texture_*` returns deferred `"painted saved mesh"` and export fails. Even if admitted, `saved_part.rs:78-87` carries only the four known annotations and `saved_assets.rs:170-176` drops the JSON/PNG members; `saved_assets.rs:207-213` only preserves `Auxiliaries/*`. | Export errors today; without the refusal the data would be dropped. |
| Save (browser) | Browser project save uses the same `project/export` writer and loaded `Project` (no texture fields); model XML writes only the four paint attributes (`export/xml/mesh_model.rs:76-87`), model settings write only known volume metadata (`export/geometry/saved_part.rs:45-65`), and unknown archive members are skipped on load (`saved_assets.rs:170-176`). | Saving loses `paint_texture_0..7`, the `texture_displacement` metadata key, the JSON and the PNG. |
| Slice | `--slice 1` succeeds (exit 0) on `tex-ref.3mf`; Ares slices the stored mesh. It does not read or apply any texture layer, and it does not bake automatically. | Unbaked relief is missing; a project already baked in OrcaSlicer slices its baked mesh normally. |

So yes: a texture-displacement project loses its stored data in Ares today
(CLI export refuses; browser save drops it). This is the loss step 2 repairs.

## (e) Slices, with sizes, most useful first

Line counts are upstream source lines; sizes are implementation estimates for
the Ares rewrite slice, not including tests or GUI.

| Order | Slice / upstream boundary | Size | Why first |
|---|---|---|---|
| 1 | **Project data round-trip**: `Model.hpp/.cpp` texture fields, `Format/bbs_3mf.cpp` texture read/write (`:359-365,860-883,1220-1224,2100-2105,3357-3388,5412-5424,5605-5617,7808-7821,8275-8302`) + `TextureDisplacement.cpp:5768-5978` JSON schema + Ares model/load/export/saved-assets wiring. | ~400–600 lines Rust (opaque image bytes + parsed/validated JSON + per-slot facet codes; archive members) | Fixes the observed loss first; every later slice needs the project to survive open/save and gives the probe a saved fixture. |
| 2 | **Bake core primitives**: `TextureBakeIndex.cpp/.hpp` (28+160), `TextureBakeMesh.cpp/.hpp` (78+24), `TextureBakeSubdivide.cpp/.hpp` (492+99), `TextureBakeRegularize.cpp/.hpp` (400+74), `TextureBakeRelocate.cpp/.hpp` (211+73), `TextureBakeFlip.cpp/.hpp` (219+58), `TextureBakeDisplace.cpp/.hpp` (292+69), `TextureBakeRepair.cpp/.hpp` (241+54), `TextureBakeDecimate.cpp/.hpp` (572+76), `TextureBakePipeline.cpp/.hpp` (403+175), `TextureBakeDebug.cpp/.hpp` (227+126). | ~2,800 lines Rust for the deterministic mesh pipeline (cpp implementation ~3,163 lines + headers ~988) | Needed for any bake; start with `weld/to_soup/to_indexed` + `apply_displacement` and compare one stage at a time via `tools/chain-probe`, then subdivision/regularize/flip/decimate/repair/pipeline. |
| 3 | **Height decode and sampling**: `TextureDisplacement.cpp` `decode_height_texture`/`DecodedHeightTexture::sample`/`sample_color`, `sample_layer_height`, projection methods and `blend_displacement` (classic topology-preserving `build_texture_displacement:3495-3608`). | ~1,500–2,000 lines (subset of the 5,980-line file) | Turns the stored PNG + layer JSON + paint masks into `HeightSampleFn`; first end-to-end classic bake against the original. |
| 4 | **Default v2 pipeline wiring and colour**: `TextureDisplacement.cpp:2726-3025` (pipeline request), `recommend_v2_resolution:523-525`, colour sampling/quantization and despeckle. | ~1,000–1,500 lines plus palette callbacks | Matches the default Bake button; colour adds filament-slot creation and facet colour, which can follow height-only. |
| 5 | **Preparation, LSCM/UV and GUI**: `GLGizmoTextureDisplacement.cpp` (8,990), jobs, `TextureProjectorFrame`, UV editor, CGAL remesh/LSCM (`TextureDisplacement.cpp` unwrap/remesh/subdivide/cut functions). | large, deferred | Explicitly outside this boundary; the tool's window and UV editor come later. |

The most useful first slice is therefore (1) project persistence, followed by
(2) `TextureBake` primitives starting with `weld_vertices`/`to_soup`/
`to_indexed_triangle_set` and `apply_displacement` (the step 3 probe slice).

## Pipeline v2, the classic switch and edge smoothing

`TextureDisplacementOptions::pipeline_v2` is stored in the 3MF JSON
(`TextureDisplacement.cpp:5780, 5875`) and defaults to true. The classic
`pipeline_v2 = false` path is not reachable in the window: its switch sits
behind `static constexpr bool SHOW_PIPELINE_DEV_CONTROLS = false`
(`GLGizmoTextureDisplacement.cpp:8609-8627`), so the default v2 build is the
only path the port implements. `edge_smoothing`,
`edge_smoothing_amount`, `smooth_enabled`, `smooth_strength`,
`smooth_iterations` and `smooth_skip_border` act only in that classic path
(`TextureDisplacement.cpp:3323, 3429`); they are read and written with the
rest of the layer/options JSON but change nothing in the v2 bake.
`smooth_mesh_vertices` (`TextureDisplacement.cpp:3615`) has a second caller,
the "Smooth baked mesh now" button (`GLGizmoTextureDisplacement.cpp:6405`),
which comes with the tool slice (E).
