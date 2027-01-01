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
  **Ares gap:** `ModelVolume::texture_uv` is a per-corner vector
  (`indices.size() * 3`, checked by `has_texture_uv()` at `Model.hpp:999`);
  the OBJ loader fills it from `obj_info.uvs` with V flipped
  (`Model.cpp:356-379`), it is reset when topology changes
  (`Model.cpp:2174`, `TexturePainting.cpp:562-579`), and the 3MF loader does
  not populate it. `add_texture_layer` starts a layer as `ModelUV` only when
  `mv->has_texture_uv()` (`GLGizmoTextureDisplacement.cpp:4305-4312`); bake
  copies it only then into `TextureDisplacementBakeVolume.model_uv`
  (`TextureDisplacementBakeJob.cpp:338-358`), and sampling uses it at
  `TextureDisplacement.cpp:3612`. Ares has no such field today:
  `ProjectVolume` (`crates/ares-core/src/project/domain.rs:323`) and
  `ProjectMesh` (`crates/ares-core/src/project/domain/mesh.rs:11`) store no
  UV channel, and the OBJ reader (`crates/ares-core/src/project/obj.rs`)
  keeps only `has_uv_png`/face colours for import, not per-face UVs. So no
  Ares volume has a UV channel yet: `add_texture_layer` defaults to
  Triplanar, `BuildTextureDisplacementRequest` has no `model_uv`, and the
  page must grey out `Model UV` (with the "no UV channel" explanation) just
  as the original does. Adding the runtime UV channel and OBJ/3MF load paths
  is a separate slice; it is not guessed here.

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

## (f) Standard panel controls (top to bottom)

`GLGizmoTextureDisplacement.cpp:7350-8970`; Standard is `m_panel_mode == 0`
(`pro_mode() == false`). Pro-only controls are marked **Pro**.

| Control | Kind | Default | Range / step | Tooltip | Disabled / hidden | Line |
|---|---|---|---|---|---|---|
| Standard / Pro | two-button segment | Standard | — | "Standard - pick a texture, paint where it goes, press Bake. Everything the mesh needs is done for you in that one step." / "Pro - the mesh preparation is yours to run: Remesh, Subdivide and Bake as separate steps, with every setting on show. For when Standard's result is not what you wanted and you know why." | disabled while a bake/prepare job runs | 7370-7395 |
| Dock / Undock panel | icon button | docked | — | "Detach this panel so it can be dragged anywhere over the 3D view, or dock it back beside the toolbar." | — | 7398-7406 |
| Paint / Erase | icon toggle pair | Paint | — | "Paint - add the active layer where you click or drag. The right button erases, and so does Shift." / "Erase - remove the active layer where you click or drag. The right button paints." | disabled when no layer is active | 7438-7460 |
| Brush | icon toggle | on | — | "Brush - paint over the surface by dragging" | — | 7474-7484 |
| Face | icon toggle | off | — | "Face - click individual triangles" | — | 7484-7488 |
| Connected area | icon toggle | off | — | "Connected area - flood-fill the region reachable without crossing an edge sharper than the angle threshold" | — | 7488-7493 |
| Select whole model | icon button | — | — | "Select whole model - paint every face of the model with the active layer" | "Wait for the bake to finish." / "Add a layer first." | 7495-7504 |
| Erase whole model | icon button | — | — | "Erase whole model - clear the active layer's paint from every face" | "The active layer has no paint yet." | 7504-7525 |
| Radius (brush) | slider + edit | 1 mm | 0.4-8 mm, "%.2f mm" | "Brush size" | only in Brush mode | 7530-7545 |
| Circle / Sphere | icon toggle pair | Circle | — | "Circle - paints everything under the brush as seen from the camera" / "Sphere - paints only within a ball around the point under the cursor" | only in Brush mode | 7545-7560 |
| Angle threshold | slider + edit | 30° | 1-89°, step 1 | "Angle threshold - the fill stops at edges sharper than this" | only in Connected area mode | 7560-7575 |
| View: Normal / Fast / Checker / Distortion | icon toggles | Normal | — | "Normal - the real geometry, exactly what Bake will produce. Slower to update" / "Fast - the relief is only shaded on, not built, and only for the layer you are active on" / "Checker - a test grid instead of the texture. Where the squares stay square the projection is right" / "Distortion - blue-to-red stretch heatmap over the unwrap. Opens the UV editor if needed" | Distortion disabled unless active layer is LSCM | 7580-7650 |
| Wireframe | icon toggle | off | — | "Wireframe - overlay the mesh edges; independent of the view above" | — | 7650-7655 |
| Auto | checkbox | on | — | "Rebuilds the preview as soon as anything changes. Turn it off on a heavy model if painting or dragging a slider starts to stutter - the preview then waits until you let go." | — | 7655-7665 |
| Texture layers | heading + list | one layer on first open | up to 8 | "Drag onto another layer to reorder. The first layer sits on the bare surface; each one after blends over the layers below." | — | 7670-7840 |
| Add layer | button "+ Add layer" | — | — | "Adds another texture layer over the same paint" | disabled at 8 layers | 7680-7695 |
| Layer row: picker, name, summary | button | first library texture | — | "Pick a different image for this layer. The paint, depth and tiling stay as they are." | — | 7710-7750 |
| Layer row: Adjust image | icon button | — | — | "Brightness, contrast, sharpness, blur and hue, shown on the image and on the relief before you commit." | — | 7755-7765 |
| Layer row: Move up / Move down | icon buttons | — | — | "Move up - applied earlier" / "Move down - applied later" | ends of list | 7770-7785 |
| Layer row: Remove | icon button | — | — | "Remove this layer" | — | 7785-7795 |
| Depth | float row | 0.4 mm | 0.01-10 mm, step 0.001 | "Height of the relief: how far white in the texture lifts the surface, in millimetres. Black does not move it at all, unless Midlevel says otherwise." | — | 7795-7810 |
| Tile size | float row | 12.5 mm | 0.2-200 mm, step 0.01 | "How wide one copy of the texture is on the model. Smaller repeats the pattern more often and makes its detail finer; with Tile off, this is the size of the single copy." / ModelUV: "Mapped by the model's own UV layout, which is already the placement - one copy of the texture covers it exactly, so there is no tile size to set." | disabled for Model UV | 7810-7835 |
| Rotation | float row | 0° | 0-360°, step 1° | "Turns the texture on the surface, in degrees - for lining a pattern up with an edge of the model." | — | 7835-7845 |
| Midlevel | float row | 0 | 0-10, step 0.01 | "Which gray stays where the surface already is. At 0 the texture only pushes outwards; at 0.5 mid-gray stays put, so darker grays cut in and lighter ones still push out - one image both embosses and engraves.\n\nWhat cuts in has to fit: inside a sharp corner or through a thin wall, a deep cut can pass through the other side." | warning "Deep inward displacement may self-intersect." when depth > 1 mm and midlevel > 0 | 7865-7890 |
| Smoothing | float row | 0 | 0-1, step 0.01 | "Blurs the image before it is used, which rounds off hard steps and removes speckle from a noisy photo. Raise it if the relief looks harsh or grainy; it costs fine detail." | — | 7890-7902 |
| Edge fade | checkbox | off | — | "Flattens the relief as it approaches the edge of the painted area, so it blends into the bare surface instead of stopping at a step." | classic path only (no effect in default v2) | 7900-7910 |
| Edge fade amount | slider | 0.5 | 0.02-1, step 0.01 | "How far in the fade reaches, as a share of the painted area. Small values soften a narrow band at the edge; 1 flattens almost all of it." | disabled when Edge fade off | 7910-7915 |
| Invert | checkbox | off | — | "Turns the relief inside out: what stood out is cut in, and the other way round. The same as using a negative of the image." | — | 7915-7925 |
| Colors | checkbox | off | — | "Prints the painted area in the texture's colors as well as its relief. Each color is matched to the nearest of your loaded filaments; anything you did not paint keeps the object's own." / "This texture is a grayscale height map, so it has no colors to apply. Import a color image to use this." | disabled for grayscale textures | 7925-7945 |
| Mix filaments | checkbox | on | — | "Interleaves two filaments to fake the colors in between, so a handful of filaments can cover a photo or a gradient. An image of flat colors prints the same either way. Off uses one filament per area." | only when Colors is on | 7945-7955 |
| Mixed colors | int row | 8 | 1-32 minus physical filaments | "The most mixed filaments a bake may add. They are picked from the texture's colors, and only the ones the bake actually uses are created." | only when Colors and Mix filaments on | 7955-7975 |
| Denoise | int row | 2 | 0-6, step 1 | "Cleans up single stray triangles of the wrong color, which detail finer than the mesh leaves behind. Raise it if the result looks speckled, lower it if small features are being swallowed." | only when Colors is on | 7975-7990 |
| Mapping | six icon toggles | Triplanar | — | "Triplanar - projects the texture from all three axes at once and blends between them, so a patch wrapping around a sharp edge has no seam." / "Cylindrical - wraps the texture around the painted area's own center, for round shapes." / "Spherical - wraps the texture around the painted area's own center in both directions." / "Unwrap - flattens the painted area and maps the texture onto it with as little stretching as possible. The area is cut into pieces at its sharp edges first (see Seam angle), so each piece can lie flat on its own." / "From view - projects straight onto the painted area from where you are looking, like a slide projector." / "Model UV - uses the texture coordinates the model itself came with, so a texture made for that model lands exactly where it was painted. Nothing is unwrapped, and Tile size does not apply: the model's own layout is the placement." | Model UV disabled without a UV channel | 7990-8060 |
| Open UV editor | button | — | — | "Opens the UV editor, where you can see how the texture is laid out over the painted area and edit the seams and islands." | only when Mapping is Unwrap (LSCM) | 8060-8075 |
| Not unwrapped yet | text | — | — | — | only when Mapping is Unwrap and no unwrap yet | 8075-8080 |
| Capture current view | button | — | — | "Projects the texture onto the painted area from where you are looking now, like a slide projector." | only when Mapping is From view | 8080-8095 |
| Project only on visible | checkbox | off | — | "Paints only the faces you can actually see right now - facing you and not hidden behind other parts." | only when Mapping is From view | 8095-8110 |
| Projection frame | checkbox | off | — | "Opens a window you drag over the model. Whatever you can see through it is what the projector captures." | only when Mapping is From view | 8110-8120 |
| Opacity | int row | 120 | 20-255, step 1 | "How solid the frame window looks while you place it. Lower to see the model through it." | only when Projection frame on | 8120-8130 |
| Apply projection frame | button | — | — | "Projects the texture through the frame from where you are looking now and stores the result as this layer's placement." | only when Projection frame on | 8130-8140 |
| Placed by projection frame / Clear | text + button | — | — | — | only after a frame was applied | 8140-8150 |
| Tile | checkbox | on | — | "Repeats the texture across the painted area. Off places one copy, like a decal, at the size set by Tile size." | — | 8150-8160 |
| Repeat / Mirrored repeat | icon toggles | Repeat | — | "Repeat" / "Mirrored repeat - every other tile is flipped, so edges meet seamlessly" | disabled when Tile off ("Turn Tile on to choose how the texture repeats.") | 8160-8175 |
| Blend | combo Add/Override/Subtract/Multiply/Divide | Add | — | "The base layer has nothing beneath it to combine with, so it always adds." / "What this layer does where it overlaps the ones below. Add and Subtract pile relief on or carve it away. Override replaces them, so only this layer's relief is left where it is painted. Multiply and Divide scale what is underneath, which turns this layer into a mask over it - there, Depth acts as a strength, and 1 mm leaves white areas untouched." | disabled on the base layer, which shows Add | 8175-8210 |
| Adjust placement | icon toggle | off | — | "Adjust placement - drag the handle on the model to move the texture" | — | 8210-8220 |
| More settings / Fewer settings | link (last line of the card) | collapsed | — | — | arrow down for More settings, up for Fewer settings; underlined on hover | 8232-8256 |
| Image adjust dialog | modal | — | — | Brightness/Contrast/Sharpness/Blur/Hue sliders; "Save as copy" writes to library | opened from Adjust image | 5050-5180 |
| Mesh preparation (Subdivision, Remeshing, Result options) | section | — | — | — | **Pro only** | 8375-8710 |
| Wiki guide / Video guide | icon buttons | — | — | opens wiki and YouTube | — | 8860-8870 |
| Bake | primary button | — | — | "Turn the painted height maps into real geometry. The mesh is remeshed to an even density and refined where the texture bends first, so the detail has vertices to land on - all in one step." / no paint: "Nothing is painted yet." | disabled when no part is painted or a job runs; label "Preparing..."/"Baking..." | 8870-8900 |
| Stop | button while busy | — | — | "Stops the bake. Whatever it had already finished stays on the model, and can be undone." | replaces Close while busy | 8900-8910 |
| Close | button | — | — | "Closes the tool without baking. Your paint, layers and settings stay with the model." | — | 8910-8920 |
| Result note | disabled text | — | — | "Model: N triangles - the bake refines to the resolution above, up to its budget" plus skipped unpainted layer names | under Bake | 8920-8965 |

Panel state and first open (`GLGizmoTextureDisplacement.cpp:3961-4033`):
`store_panel_state` writes `active_slot` and `panel_mode` into the volume's
options; it is called from `update_model_object` (`:3925`, whenever paint or
another edit flushes), `set_active_layer` (`:4044`), and the Standard/Pro
button (`:7388`), not from `on_shutdown`. On first open
`update_from_model_object(first_update=true)` restores `panel_mode` always
and restores `active_slot` only when the stored slot still holds a layer
(`:3965-3975`). If the layer stack is empty on first open, it calls
`add_texture_layer()` and returns (`:4016-4023`); `add_texture_layer` takes
its own `Plater::TakeSnapshot` ("Add texture displacement layer", `:4303`),
so the automatic first layer is its own undo step (and the only undo step
for that opening).

Window texts: tool name "Texture Displacement"; panel headings "Paint", "Texture layers", "Result" (Pro); dialogs: "Choose a texture image (height map)" with wildcard "Images (*.png;*.jpg;*.jpeg;*.bmp)|*.png;*.jpg;*.jpeg;*.bmp"; errors "Maximum number of texture displacement layers reached.", "Could not load the selected texture.", "Nothing is painted, there is nothing to bake.", "The bake produced no displacement, so nothing was changed and the paint was kept. Check that the painted layer has a texture and a non-zero depth.", "The triangle budget limited the detail: this resolution needs %1% triangles, the budget kept %2%. Raise Budget or use a coarser Resolution for the full detail."; undo names as listed in (f) table and layer actions.

Shipped picture library (`resources/textures/displacement/`): 44 PNG files, 5,444,493 bytes total (5.3 MB): Bark, Basket Weave, Bricks, Bricks weathered, Bubbles, Camouflage, Carbon Fibre, Chainmail, Chevron, Cobblestone, Colour Bricks, Cracked Earth, Diamond Plate, Fine Knurl, Grid, Hammered, Herringbone, Hexagons, Hex Tiles, Honeycomb, Knurl, Leather, Mosaic Tiles, Noise, Perforated, Pyramids, Quilt, Ripples, Roof Tiles, Rope, Sand Ripples, Scales, Slate, Star Tiles, Stone Wall, Studs, Tartan, Terrazzo, Triangles, Waffle, Waves, Weave, Wood Grain, Wood Planks. The tree has no separate licence file beside the images; they ship with OrcaSlicer under the project licence, and user-imported images are copied to `<data_dir>/textures/displacement` after conversion to 8-bit grayscale PNG (`TextureLibrary.cpp:238-388`).

## (h) Web page P1 (open, choose a picture, paint, bake)

Shown controls, in table (f) order and Standard only: Paint/Erase, Brush, Select
whole model, Erase whole model, Brush size with Circle/Sphere, the active
Texture layers row (thumbnail, name, painted summary), Depth, Tile size,
Rotation, Bake/Stop, Close and the result note. The toolbar button
`toolbar_texture_displacement.svg` and key `D` open it, not in Assembly View
(`Shortcuts.cpp:123`, `GLGizmoTextureDisplacement.cpp:576-579`); opening an
empty stack adds the first library layer (`Bark`) under its own snapshot
"Add texture displacement layer". The picture picker lists the 44 shipped
pictures from `OrcaSlicer/resources/textures/displacement` (served through
`resourceAssets("textures/displacement")`, requested only while the picker is
open with `loading="lazy"`) plus "Import custom texture" for PNG/JPG/BMP.
The page converts an own file to an opaque PNG for the bake; for now it
stays in the project and is not added to a personal texture library (the
original copies it to the user folder and remembers it there).

Not shown yet (no dead buttons): Standard/Pro switch and Dock/Undock; Face
and Connected area with Angle threshold; View Normal/Fast/Checker/Distortion,
Wireframe and Auto; Add layer, Adjust image, Move up/down and Remove; More
settings (Offset, Midlevel, Smoothing, Edge fade and amount, Invert, Colors,
Mix filaments, Mixed colors, Denoise, Mapping, UV editor and projection
frame, Tile and Repeat/Mirrored, Blend, Adjust placement); Pro preparation
(Subdivide, Remesh, Result options, Budget/Resolution) and the live relief
preview; the shortcut help button. Own textures are not listed back in the
picker. Those are P2-P4.

## (i) Web page P2: Normal/Fast preview, Auto, cancel and measurements

Design answers (`GLGizmoTextureDisplacement.cpp:2422-2620`, `TextureDisplacementPreviewJob.cpp`):

- Starts: `rebuild_preview()` after a paint flush, layer/option/texture change, open, undo reload or Auto re-enabled; `queue_preview_job()` runs only while the gizmo is On, the owner exists and a part is painted, keeping one job in flight and one pending rerun (`:2502-2518`, `:3953`, `:4025`, `:4051`, `:4376`, `:8688`).
- Cancels: every `rebuild_preview()` and `on_shutdown()` increments the shared `m_preview_generation` (`:597`, `:2428`); the worker's `still_wanted` aborts at the next poll, stale completions are dropped and mark a rerun, and `cancel_all` delivers `finalize(canceled)` as an empty result (`TextureDisplacementPreviewJob.cpp:47-80`).
- While running: the old preview stays (or the base model if none); no progress status is posted; an empty/cancelled result keeps the old preview and only a current non-empty result replaces it (`:2574-2612`).
- Paint colours: `color_settings_for(*owner)` gives palette, pure palette and despeckle (`:5752-5761`); the job builds quantizers once and writes index+1 per triangle, and the handler groups runs with index 0 as neutral 0.8 grey and others as their palette RGB (`:2470-2498`); no mixed slots are created by a preview.
- Resolution: the preview runs Bake's `build_texture_displacement()` with `v2_max_triangles_k = 0` (`:2525-2527`), full resolution with no export budget/simplification/repair (measured: one-part-input preview 229,376 triangles against Bake's 5,000); constants: 8 layers, 64 palette entries, 2048 px height upload, 24 parallax steps, `PREFER_PURE_DE = 2.0`, refine auto `v2_refine_mm = 0`. The caller passes the options to `compute_texture_parts(object, &options, progress)`; `preview_texture_displacement` sets `v2_max_triangles_k = 0` when `pipeline_v2`.
- Undo/switch/close: undo reload calls `update_from_model_object(false)` and rebuilds; switching object reopens via `on_shutdown()` which bumps generation, clears preview models and pending work, and the completion handler refuses to queue when not On (`:581-600`, `:2502`).


1. A preview job starts from `rebuild_preview()`: after a paint flush
   (`update_model_object`, `:3953`), a layer switch (`:4051`), a texture or
   layer-option change (`:4376`, `:4329`, `:8688`), opening the tool or an
   undo/redo reload (`:4025`), and after the Auto checkbox is turned back on
   (`:7622`). `queue_preview_job()` returns unless the gizmo is `On`, the
   owner exists and at least one part is painted (`:2502-2511`); it keeps one
   job in flight and collapses later requests into one pending rerun
   (`:2514-2518`, `:2616-2619`).
2. What cancels it: every `rebuild_preview()` first increments the shared
   `m_preview_generation` counter (`:2428`); the worker polls that counter in
   `still_wanted` (`TextureDisplacementPreviewJob.cpp:47-52`) and
   `build_texture_displacement()` returns an empty mesh as soon as it no
   longer matches. A completion whose generation is stale is discarded and
   marks a pending rerun (`:2569-2573`). `on_shutdown()` also increments the
   counter and clears the pending flag (`:597-598`); a worker `cancel_all()`
   reaches `finalize(canceled)` and returns an empty result
   (`TextureDisplacementPreviewJob.cpp:73-80`).
3. What is shown while it runs: the previous preview stays on screen (or the
   base model when there is none yet); an empty/cancelled result keeps the
   old preview rather than blanking it (`:2574-2578`). A preview deliberately
   reports no progress status (`TextureDisplacementPreviewJob.hpp:58-61`),
   and only a current, non-empty result replaces the whole preview
   (`:2579-2612`).
4. Paint colours: `color_settings_for(*owner)` (`:5752-5761`) supplies the
   palette, pure palette and despeckle passes; the preview job builds the
   quantizers once (`TextureDisplacementPreviewJob.cpp:29-42`) and writes a
   palette index + 1 per triangle (`:57-63`). The completion handler groups
   triangles by entry (`group_preview_by_color`, `:2470-2498`): index 0 is
   `GLVolume::NEUTRAL_COLOR` (0.8 grey), each other run uses its palette
   entry's RGB. A preview never creates mixed filament slots; only Bake does.
5. Full resolution or budget: the preview runs the same
   `build_texture_displacement()` as Bake; for `pipeline_v2` it sets
   `v2_max_triangles_k = 0` (`:2525-2527`), which makes `settings.max_triangles`
   zero, selects `PipelineMode::Bake` and skips the export budget,
   simplification and repair. The refinement length still uses the bake's
   automatic recommendation (`v2_refine_mm = 0`). Constants: at most 8
   layers (`TEXTURE_DISPLACEMENT_MAX_LAYERS`), `PALETTE_MAX_ENTRIES = 64`,
   `HEIGHT_TEX_MAX_PX = 2048`, `PARALLAX_STEPS = 24`, `PREFER_PURE_DE = 2.0`.
6. Undo, switching object and closing: undo/redo reloads the model and calls
   `update_from_model_object(false)` -> `rebuild_preview()` (`:4025`); a
   different object reopens the gizmo, so `on_shutdown()` bumps the
   generation, clears `m_preview_glmodel`/`m_part_previews` and pending work
   (`:581-600`); the completion handler checks `m_state == On` before
   queueing a follow-up (`:2502`). On close the in-flight job aborts at its
   next poll and its result is ignored.

Core: `compute_texture_parts(object, &options, progress)` in
`crates/ares-core/src/plater/texture_displacement/compute.rs` is the one run
shared by `bake_texture_displacement` and `preview_texture_displacement`
(`preview.rs`, takes `&self`, returns the meshes and palette, never edits the
project). The preview passes its full-resolution options (`v2_max_triangles_k
= 0`); `build_texture_displacement` is the one pipeline in both paths.
Meshes cross wasm-bindgen as typed arrays (`Float32Array` vertices,
`Uint32Array` indices sorted by palette entry, flattened `(entry, start,
count)` runs, `Float32Array` palette), transferred from the worker; the page
builds one indexed geometry with one `addGroup` per run and one
`MeshStandardMaterial` per entry, no unindexed copy or vertex colours.

Page: the View row has Normal (default) and Fast plus the Auto checkbox
(tooltips from `:7600-7626`). Normal preview runs in the plater worker
(`previewTextureDisplacement(object, cancel)`), sharing the Bake cancel-flag
protocol: every edit first stores 1 into the running preview's
`SharedArrayBuffer` flag and bumps the generation, so the worker aborts the
old run before it reads the edit request; painting never waits for a stale
preview. Auto off skips rebuilds while a field is being dragged and rebuilds
when the field or stroke is released; paint releases always rebuild, as
`update_model_object` does. The Fast view uses the active layer's height
upload (`textureLayerHeight`, box-filtered to 2048 px, plus
`textureLayerFrame` for cylindrical/spherical centres) and patches the
Prepare `MeshStandardMaterial` with the original
`texture_displacement_shaded` triplanar/cylindrical/spherical bump,
parallax (24 steps), rotation/tiling/aspect/offset/invert/midlevel and
paint-weight rules; three.js standard lighting and flat shading are the
Prepare view's own, so the shading matches the rest of the model. Checker,
Distortion and Wireframe remain for P4; LSCM/Model UV/From view Fast paths
stay on the triplanar shader until those mappings are wired.



## (j) Web page P2 corrections (part A)

1. Full resolution restored: preview options set `v2_max_triangles_k = 0` for
   `pipeline_v2` (`:2525-2527`). Core test
   `window_preview_meshes_match_oracle` runs the three window inputs against
   `ARES_TEXTURE_BAKE_BIN` with that option; vertices match bit for bit and for
   uncoloured parts the indices do too (coloured parts hold the same triangles
   sorted by palette entry). The page's one-part-input shows 229,376 triangles.
2. No JSON meshes: typed arrays transferred from the worker (vertices,
   entry-sorted indices, run triples, palette); one indexed geometry and
   material per entry on the page (`group_preview_by_color`, `:2470-2498`).
3. One trigger: every edit changes the scene; the panel effect on `[scene,
   object.id, activeSlot, loading, previewKick]` is the only place that
   refreshes state and requests the preview. Height is loaded only for Fast
   (`[view, object.id, activeSlot, pictureUrl]`), never on Normal edits. Auto
   off holds previews while a field is dragged (local layer state only) and
   commits once on release; paint releases always rebuild.
4. Faults: preview, height, refresh and paint failures reach `showToolError`;
   no `.catch(() => undefined)` remains in the texture path.
5. Product state carries no measurements; the viewport probe keeps only
   `{ parts: [{ volume, triangles }], palette }`.
6. One wasm image call with a `color` parameter (`textureLayerImage`) and one
   core upload (`layer_texture_rgba`), replacing the duplicate height/colour
   pair; the colour upload is reserved for step B3.

Measurements after corrections (headless Chromium 156, SwiftShader, CPUs
16-19, one worker; `a-timings.json`): mouse-up to preview visible: cube
2668.7 ms; one-part 9318.6 ms; two-parts 12235.1 ms; new-mixed 8752.9 ms
(earlier run 3428/10352/14310/9087 ms). Breakdown on one-part-input:
worker core run 3141.7 ms, typed-array pack 3.7 ms, JS geometry/materials
0.28 ms, render dispatch 0.03 ms, state refresh 42.9 ms, release paint
9.8 ms; the remaining ~6.1 s is the headless SwiftShader raster/present of
the 229 k-triangle frame. The core run is 99.7% of the preview request.
Native core profile on one-part-input (release test, temporary stage timers,
reverted): `flip_edges_to_height` 52.3%, `apply_displacement` with its layer
sample callback 25.8%, `subdivide` 12.4%, `clamp_below_bottom` 9.5%. On
new-mixed-filaments (colour enabled) the shares are 45.2%, 28.4%, 10.8%,
`clamp_below_bottom` 9.8% and the colour sampler 6.6%.


## (k) Core preview speed (before B3)

Original `flip_edges_to_height` (`libslic3r/TextureBake/TextureBakeFlip.cpp:22-207`) visits every
half-edge in every pass (up to 3 passes, stopping early when a pass flips none): it builds a
sorted half-edge list keyed by the undirected edge, keeps manifold runs of two, tests level
quads/planarity/convexity/gain, sorts the surviving candidates by gain, applies the best
non-conflicting flips, and rebuilds normals after each pass. Our Rust port
(`crates/ares-core/src/texture_bake/flip.rs`) does the same work on the same data (same pass
count, same filters, same early stop); it does not visit more edges.

Measurements on one CPU (`ARES_TEXTURE_BAKE_BIN`, `s4_build`, one-part-input preview options,
`taskset -c 16`, `TBB_NUM_THREADS=1`):
- whole-painted one-part input (the state the window fixtures store): original probe 1.21-1.52 s;
  our native Rust stage profile ~1.00 s (flip 526 ms, displace 259 ms, refine 125 ms, bottom
  95 ms); our browser wasm core was 1.21 s before repairs and 1.08 s after them.
- after an erase stroke (partial paint: `settings.painted` and `paint_within` are active):
  original probe 4.18-4.84 s for the same erased project; our browser wasm core 3.14 s before
  repairs and 3.21 s after them (the difference is within machine noise). The partial-paint
  state is the 3.1 s case: most of its extra time is the AABB-tree `painted`/`paint_within`
  queries during `paint()` and `subdivide`, plus the same per-sample sampling cost.

Three largest causes of the browser core run (shares of the whole-painted one-part profile):
1. Per-sample height sampling in `flip_edges_to_height` (52.3% of the core run) and
   `apply_displacement` (25.8%) = 78.1% together: every sample constructs `UvTransform` (two
   `cos`/`sin` per sample), triplanar samples three planes, and `DecodedHeightTexture::sample`
   wraps with f32 `% 1.0` and divides every texel by 255.
2. `subdivide` (12.4%): the refinement pass before flip/displace; with partial paint it also
   calls `paint_within` (AABB tree) for every too-long edge.
3. `clamp_below_bottom` (9.5%): the bottom clamp after displacement.

Repairs (all bit-preserving): `PreparedLayer` caches `UvTransform` once per layer and
`sample_height` uses it; the texel tap takes an exact in-range fast path before `%` and uses a
precomputed `[f32; 256]` byte-to-float table built by the same division; `flip_edges_to_height`
uses unstable sorts and builds candidates directly from the half-edge run; `paint_within` and
`painted` use iterative tree queries with a within-distance early return and containing-child
first. Proof stays `window_preview_meshes_match_oracle` plus all 26 bake cases in `texture_bake`
(all 28 tests pass; the probe shim's `TextureProjectionMethod` enum order was corrected to the
pinned header: `ViewProjected = 4`, `ModelUV = 5`).

The original itself needs 4.2-4.8 s on one CPU for the partial-paint (erased) state, above the
1.5 s browser goal; our browser core is 3.21 s for that state and 1.08 s for the whole-painted
state. Per the Lead's stop rule the next lever for the partial-paint case is another engine
(helper engines); stopped here before B3.

## (l) P5 control table: Unwrap / UV editor, Model UV, projection frame

Source: `GLGizmoTextureDisplacement.cpp` 2.5.5; core: `crates/ares-core/src/texture_displacement/`.

| Control | Source lines | Effect on saved file | Effect on bake | Ares core today / page build-on |
|---|---|---|---|---|
| Mapping: Unwrap (LSCM) | 7990-8055 | `projection_method: 3`; LSCM seam edges, islands, island groups, UV overrides, seam angle and island padding in layer JSON | samples the layer's LSCM UVs; unwrap computed from painted patch and seam angle | core has layer fields and `sampling/layer.rs` LSCM branch; no CGAL/LSCM unwrap; page shows read-only name (P5) |
| Mapping: Model UV | 7990-8055 | `projection_method: 5` | samples `ModelVolume::texture_uv`; Tile size ignored | core has enum/field and Tile size disable; no `texture_uv` storage/loader yet; page shows read-only name |
| Open UV editor | 8057-8072 | none (opens pane) | none | no UV editor pane; page has Mapping row only |
| Not unwrapped yet / N islands | 8075-8080 | none | reflects unwrap state | no unwrap cache; not shown yet |
| Seam angle (LSCM) | 7990-8060 tooltip; layer `lscm_seam_angle_deg` | `lscm_seam_angle_deg` | cuts unwrap at edges sharper than angle | field exists (default 30), no unwrap consumer |
| Island padding (LSCM) | layer `island_padding_mm` | `island_padding_mm` | packing gap, negative = auto | field exists (default -1), no packer |
| Projection frame | 8110-8120 | `view_project_projective: true`, `view_project_matrix` (12 floats), sets `tile_enabled: true` on Clear | `project_uv_projective` uses matrix; behind-projector points sample 0 | core has `project_uv_projective` and sampling branch; page has no frame window/Apply; projective layers show "Placed by projection frame." + Clear (implemented) |
| Opacity | 8120-8130 | none (UI only, 20-255, default 120) | none | no frame window yet |
| Apply projection frame | 8130-8140 | stores projective matrix and paints visible faces inside frame; replaces layer paint | bake uses projective uv; frame clip applied in visible-face pass 1 (`uv_clip`) | core has projective matrix field and `uv_clip` clip test in `select_texture_visible_faces`? currently no uv_clip parameter; paint selector exists |
| Placed by projection frame. / Clear | 8126-8136 | Clear: `view_project_projective: false`, `tile_enabled: true` | returns to axis projection (`view_project_right/up`) | core fields exist; page text + Clear implemented |
