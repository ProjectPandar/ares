# Coloured model import (OrcaSlicer 2.5.5) — TODO 823, step 0 survey

Branch `w37/todo823-coloured-import-0101` from `origin/coord/line-0.1.122` (`177ef17c45`).
Original citations are OrcaSlicer v2.5.5 (`3c88cf761e`) under `OrcaSlicer/`.
Evidence for this step is outside the repository:

- window pictures: `~/ares-evidence/worker37/todo823/pictures/{mtl3,textured,glb,vertex2}-{dialog,after}.png`
- saved 2.5.5 projects: `~/ares-evidence/worker37/todo823/references/{mtl3,textured,glb,vertex2}.3mf`
- inputs and hashes: `~/ares-evidence/worker37/todo823/inputs/`, `~/ares-evidence/worker37/todo823/sha256.txt`

The 2.5.5 window was run on display `:283`; the `Import Model` dialog is a native
wx/OpenGL window, not a web view. No code is changed in this step.

## What Ares has today

- `crates/ares-core/src/project/obj.rs` and `project/obj/{parser,mtl,colour,number,opencv,tables}.rs`
  already port the OBJ/MTL parser with vertex colours, MTL `Ka`/`Kd`/`map_Kd`, UV validation,
  OpenCV 8-bit Lab and k-means (`docs/architecture/obj-colour-import.md`). That is the
  **assemble-list** colour path (`OrcaSlicer.cpp:896-973`), not the `Import Model` dialog:
  `Model::read_from_file` in Ares loads OBJ as plain geometry and the browser has no
  `texture_mesh`, `TexturePainting`, `TextureToColor`, or import dialog.
- GLB/glTF/FBX and SVG are refused by the direct positional CLI route
  (`docs/architecture/assimp-svg-import-refusal.md`; `crates/ares-cli/src/project_checks.rs:48-54`).
  The plater/browser routes have no GLB/glTF loader.
- W33's relief tool (`origin/w33/todo776-page-0101`) has a PNG decoder in
  `crates/ares-core/src/texture_displacement/png.rs` (libpng 1.6.59-compatible, 8/16-bit
  RGB/RGBA) and a browser picture-to-PNG conversion in `web/app/src/state/textureDisplacement.ts:265`
  for PNG/JPG/BMP; core has no JPEG decoder. Reuse that decoder/conversion path, not a second one.
- `crates/ares-core/src/filament_mixer/measured.rs` on this line has the measured blend lookup
  (`ColorDecomposeRecipe.cpp:377-489`), `lab_to_srgb_hex` (`:66-98`) and the compressed
  `standard_color_recipes.json` data; the full `ColorDecomposeRecipe` selection functions and
  `ColorDecomposeDialog` are not in the checked-out 0.1.122 tree. W41's TODO 738/812 work
  (`origin/w41/todo738-published-1230`, `origin/w41/todo812-gradient-swatches-0101`) is the
  source to take the `FilamentMixer`/colour-decomposition port from when it is merged.

## 1. The flow for the four kinds of input

All four paths end in `Plater::priv::run_textured_mesh_import_dialog` (`Plater.cpp:15786-15897`):
the dialog opens with `start_computation(true, true)` (`TextureImportDialog.cpp:1879`), so the
first computation is **Auto colour count** (`target_colors_num = 0`), smooth weight
`m_param_smooth / 10.0 = 0.5` (`:2322-2324`; defaults `m_param_color_count = 4`,
`m_param_smooth = 5` in `TextureImportDialog.hpp:391-392`), and mesh repair decision `Ask`
(`TextureImportDialog.hpp:355-356`). A successful first computation sets the displayed colour
count to the actual cluster count when it is 2..32 (`:2436-2438`), sets
`m_applied_color_count` / `m_applied_smooth`, and shows the mapping in the Ready state.
`has_importable_texture` (`Plater.cpp:321-332`) requires geometry and either
`precomputed_face_colors` or non-empty texture bytes.

| Input | Load and what is computed before the dialog | Compute path | Questions / defaults | After Confirm / Skip / Cancel | Project afterwards |
| --- | --- | --- | --- | --- | --- |
| OBJ with vertex colours (`v x y z r g b`) | `Model.cpp:357-457` `read_from_file` -> `load_obj` (`Format/OBJ.cpp:38-241`) keeps clamped `ObjInfo.vertex_colors`; at `Model.cpp:405-420` Ares/Orca build `TexturedMesh.precomputed_face_colors` as the **per-face average** of the three vertex colours (float average, `*255`, clamp, truncate to `size_t`) and carry `precomputed_vertex_colors`. No texture decode. | `face_colors_to_painting` (`TexturePainting.cpp:368-429`) -> `ClusterAndSmooth` (`TextureToColor.cpp:969-1060`). For a mesh with fewer than `oversampling_min_face_count = 10000` faces and matching vertex colours it takes the legacy vertex-colour route: quantize vertex colours into clusters (`quantize_vertex_colors`, `:400-450`) and split only across cluster boundaries (`adaptive_split_by_vertex_clusters`, `:455-585`); repair/re-clustering/smoothing are skipped. Larger meshes take the generic repair/cluster/smooth route. | Same initial Auto/0.5/Ask; Mesh repair dialog only on the generic route when the mesh is open/non-manifold; `Auto-merge same filament` checked by default (`:2202`). | Confirm: apply painted mesh to first model part, add new physical/mixed filaments, set object/first-part extruder to the lowest used 1-based filament, `ensure_on_bed` (`Plater.cpp:16040-16083`). Skip Matching: `on_skip_clicked` (`TextureImportDialog.cpp:4079-4088`) sets skipped and closes like Cancel; `run_textured_mesh_import_dialog` returns true with `skipped=true` and resets `texture_mesh`, so the object is imported as plain geometry and no filaments/painting are added (`Plater.cpp:15855-15859`). Cancel/X: returns false, `load_files` aborts the import (`Plater.cpp:15867-15870`, `:10053-10055`). | Plain object geometry; for vertex-colour route the geometry may be split into more faces/vertices and painted facets are written into `mmu_segmentation_facets`; for generic route the mesh may be repaired/remeshed and painted. No `layer_heights_profile` etc. is relevant. |
| OBJ with MTL colours | `load_obj` resolves `mtllib` and `mtlparse` (`Format/OBJ.cpp:42-78`; `objparser.cpp:380-672`), stores `Ka`/`Kd`/`map_Kd`; per face `face_color` is `clamp(Ka + Kd)` if every channel sum is `<= 1`, else `Kd`, alpha `Tr`, clamped (`Format/OBJ.cpp:128-190`). `Model.cpp:421-444` copies `face_colors * 255` clamped to `size_t` into `precomputed_face_colors` when `has_uv_png == false`. | `face_colors_to_painting` -> `ClusterAndSmooth` generic route: manifold check/repair decision, halfedge compatibility check, CIEDE2000 k-means/adaptive clustering, topological/geometric boundary smoothing (`TextureToColor.cpp:587-797`). | Same defaults. No vertex-colour route unless `precomputed_vertex_colors` is also present. Mesh repair dialog: "The mesh has non-manifold geometry or open boundaries. You can import it as-is or repair it before importing.", buttons "Import without repair" / "Repair and import" (recommended, accent) / "Cancel" (`:2562-2611`). | Confirm applies painted mesh (geometry may change from smoothing/repair), creates filaments (ΔE > 5 → new virtual physical when auto-merge is on; `do_auto_match` `:3550-3575`), sets extruder; Skip/Cancel as above. | Same as above; saved reference `mtl3.3mf` has filament colours `#26A69A` (existing), `#1135B2`, `#BF3F3F` and painted facets in `3D/Objects/test_two_color_sphere.obj_1.model`. |
| Textured OBJ (`map_Kd` + `vt`) | `load_obj` sets `has_uv_png` on `map_Kd` and stores per-face UVs (`Format/OBJ.cpp:160-210`); `Model.cpp:379-400` calls `obj_to_textured_mesh` (`Format/OBJ.cpp:262-405`) which copies vertices/indices, flips V (`1 - v`), builds per-face `uv_coords`/`uv_indices`, loads each referenced texture file as raw bytes into `TextureImage` (`width=-1,height=-1,channels=0`) and builds `material_ids`/`material_texture_map`/`material_colors`. `obj_to_textured_mesh` returns false if no texture loaded; then the OBJ is plain geometry. | `texture_to_painting` (`TexturePainting.cpp:285-366`): decode texture with OpenCV `imdecode` (or build multi-texture atlas `:150-275`), copy mesh/UVs (`build_tex2color_mesh`), run `tex2color::TextureToColor` (`TextureToColor.cpp:800-969`): linear subdivision to at least 10,000 faces (or explicit iterations, max 1,000,000), 7-point triangular Gaussian sampling (`:230-278`), repair/cluster/smooth. | Same defaults; texture decode/sampling uses the same CIEDE2000/adaptive settings. | Same as MTL. Saved reference `textured.3mf` has `#0000FE` / `#FE0000` (from the external JPEG, not white Kd) plus existing `#26A69A`. | Same. |
| GLB/glTF | `Model.cpp:445-457`: `load_assimp_textured_model` (`Format/AssimpImport.cpp:281-334`) uses Assimp flags `Triangulate | GenNormals | PreTransformVertices | SortByPType` and `FlipUVs` for `.glb`/`.fbx` (`:60-93`); concatenates meshes in scene order, only triangles, UVs or `(0,0)`, material index; materials read diffuse/base-color texture (embedded raw bytes or external file) and base/diffuse colour; `add_textured_mesh_to_model` (`Model.cpp:299-316`) builds `indexed_triangle_set`, merges duplicate vertices, removes degenerate faces, compacts vertices, then adds object named after the file basename. | Same `texture_to_painting`; multi-texture atlas when several textures and `material_texture_map` exist; face sampling per material. | Same defaults. FBX keeps its Ares refusal in this task (upstream routes it through the same Assimp path). | Same as MTL/textured; saved reference `glb.3mf` has `#6000BF` / `#E7001F` plus `#26A69A` and painted facets in `3D/Objects/two_color_png.glb_1.model`. | Same. |

After a successful import the plater model contains the object with the painted mesh
(`apply_painted_mesh_to_volume`, `TexturePainting.cpp:468-615`): the painted mesh replaces the
first model part's mesh, is aligned by `source.mesh_offset` and re-centred, UV channel is
resampled if it existed, other facet annotations are reset, and `mmu_segmentation_facets`
receives `EnforcerBlockerType::Extruder1 + filament_index` per face (up to `Extruder32` = 32,
`TriangleSelector.hpp:66`). New physical filaments are added with default virtual preset
`Bambu PLA Basic` (`TextureImportDialog.cpp:81-83, 420-480`) and `sidebar->add_custom_filament`;
new mixed filaments are created through `create_mixed_filament_from_result`
(`Plater.cpp:15948-16006`); existing mixed filaments are remapped after the new physicals.
If the object has several model parts, only the first part is painted and a warning is logged
(`Plater.cpp:16040-16060`). A failed initial computation falls back to geometry-only with the
warning "Texture import failed. The model appears to contain texture data, but the texture import
process could not be completed. The model will be imported as geometry only." (`Plater.cpp:15797`,
`:15860-15865`).

## 2. Every control of the `Import Model` window

The dialog is `DPIDialog` titled **"Import Model"** (`TextureImportDialog.cpp:1749`), initial
size 960×640 DIP, minimum 800×500 (`:1757,1782`), resizable, no minimize/maximize. It has a
left preview (weight 3) and a right column (weight 2) with parameters, mapping and buttons
(`:1884-1910`). State machine: `Idle` (initial computation starts inside `ShowModal`,
`:1879-1900`), `Computing`, `Ready`, `Error`; controls are disabled while `Computing`; Confirm
enabled only when `Ready` and `has_valid_result()`; Skip enabled in `Ready` or `Idle` (`:2260-2300`).

| Control | Label / text / tooltip | Rule and source |
| --- | --- | --- |
| Preview canvas | Original 3D view; tab buttons **"Original"** / **"Multi-Color"** | `TexturePreviewCanvas` (`:1025-1100`); left-drag rotates, right/middle-drag pans, wheel zooms, reset overlay button resets view (`:1430-1510`, `reset_view` `:1242-1251`). **Original** tooltip "Your input texture model", **Multi-Color** tooltip "Processed multi-color model" (`:1988-1997`). Multi-Color is hidden until a result exists (`:2005`, shown `:2495`); hovering a tab switches the preview and leaving restores FilamentMap when Ready (`:2010-2039`). Original shows precomputed face colours for OBJ or decoded textures via `sample_original_face_colors` (`:1790-1865`; `TexturePainting.cpp:699-758`). |
| Color Count label | "Color Count" | `:2063-2065`. |
| Preset colour buttons | "4", "8", "16" | Set colour count directly (`set_color_count_value`, `:3946-3954`; `on_color_preset_clicked` `:3997-4012`); button matching current count is styled Confirm (`:3936-3941`); disabled while computing. |
| Auto | "Auto"; tooltip "Automatically determine the optimal color count only and recompute filament mapping" | `on_color_preset_clicked` calls `start_computation(true)` (`:3997-4010`); `target_colors_num = 0` selects adaptive clustering and recomputes mapping; tooltip attached on first show (`:2130-2144`). |
| Color Count slider + spin field | numeric 1..32 (`max_filament_count = EnforcerBlockerType::ExtruderMax = 32`) | Slider range `1..max_filament_count()` (`:2087-2089`); `SpinInput` range 1..32, Enter commits (`:2089-2096`). Text edits clamp immediately; leading zero is normalised; over-max value rewrites to 32 with caret at end; empty/non-numeric ignored (`preview_spin_text_value`, `:3964-3995`); changed params show the orange hint and Confirm tooltip (`:2149-2153`, `:4106-4112`, `:4149-4158`). |
| Smooth Level label + slider + spin field | "Smooth Level"; numeric 0..10 (weight = value / 10.0) | `:2101-2118`; same spin text rules with range 0..10 (`:4038-4044`); default 5 (`TextureImportDialog.hpp:392`). Smooth weight 0 skips geometric smoothing; `>= 0.3` also runs topological smoothing (`ColorUtils.cpp:921-940`). |
| Apply | "Apply"; tooltip "Convert texture to painting using the specified color count and smooth level" | Calls `start_computation(false)` with current count and smooth (`:4046-4049`); disabled while computing (`:2266`). If the result has 2..32 clusters, the displayed count is replaced by actual (`:2436-2438`). |
| Parameters-changed hint | "Reminder: parameters changed, click Apply to take effect" (orange) | Shown when `is_params_dirty()` (`:2149-2153`, `:4106-4112`, `:4149-4158`); Confirm is disabled while dirty (`on_ok_clicked` returns unless `!is_params_dirty()`, `:4160-4163`). |
| Filament Mapping header | "Filament Mapping" | `:2167-2172`. |
| Auto-mix reset | icon button, tooltip "Reset filament mapping to the state before one-click mixing" | Hidden until auto-mix was applied; `reset_auto_mix` clears mixed references, reruns baseline `do_auto_match`, restores row order (`:2176-2186`, `:3070-3103`, `:3179-3220`); disabled while computing. |
| Auto-mix mode | button "One-click CMYW auto-mix" (default) or "One-click RYBW auto-mix"; tooltip "Choose the one-click auto-mix mode for texture color import" | Popup has exactly the two rows **"One-click CMYW auto-mix"** and **"One-click RYBW auto-mix"** (`:485-486`, `:903-1035`). Selecting one calls `set_auto_mix_mode` -> `apply_auto_standard_mix` (`:3095-3177`): for every mapping row it looks up `lookup_standard_recipe` (material `PLA Basic`), creates/reuses physical components and a virtual mixed filament, rewrites the row target; if no row matches, no change. Popup width at least 216 DIP, row height 32 (`:930-952`). |
| Auto-merge same filament | checkbox, default **checked**; tooltip "Automatically merge identical filaments into existing filaments in the project" | `:2198-2204`; `m_auto_merge_enabled = true` (`hpp:336`). Toggling reruns `do_auto_match` without recomputing the mesh (`:4051-4065`). When on: `match_clusters_to_filaments` against existing physical/mixed colours; clusters with CIEDE2000 ΔE > 5 get a new virtual physical filament (until cap 32) or nearest fallback (`:3550-3575`). When off: every cluster gets a virtual physical filament (`:3578-3605`), unused ones pruned on Confirm (`compact_used_virtual_filaments`). |
| Mapping row source | dashed source card with colour circle and `# RRGGBB` | Built from `m_current_matches` (`:3620-3720`); row height 32 DIP, source width 138 DIP, arrow 24 DIP, target minimum 239 DIP (`:3650-3690`). |
| Mapping row target | numbered filament card with swatch/name/chevron, tooltip = filament name | Click opens `FilamentSelectPopup` (`show_filament_popup`, `:3350-3472`); target index must be valid for `has_valid_result` (`:4090-4104`). Mixed targets draw component swatches joined by `+` (`:3730-3790`). |
| Filament selector popup | sections "Project Physical Filaments", "New Physical Filaments", "Project Mixed Filaments", "New Mixed Filaments" | `:500-620`; only non-empty sections are shown; section order matches the sidebar's final display order (`compute_display_numbers`, `:356-378`). Each row shows swatch + numbered display name; click selects target and closes (`:620-860`). |
| Decompose Color | text action in the filament popup; disabled when at filament cap | Opens `ColorDecomposeDialog` for the source colour (`:583-605`; `add_decomposed_mixed_filament` `:3244-3390`); on OK it adds/reuses physical components and a virtual mixed filament, sets the row target, compacts unused virtuals. The dialog is a separate 964-line window (`ColorDecomposeDialog.cpp:180-963`): **Target Color**, **Select Color Decomposition** with **Arbitrary Mode / Material List** and **Standard Mode / CMYW / RYBW** cards, material type combo with "Project Filament List"/"Standard Mode Recommendations", **Cancel**/**OK**; OK disabled when no valid card or filament cap would be exceeded; Material List supports at most 32 colours (`ColorDecomposeDialog.cpp:232-583,649-725`). Recipe selection is `recommend_from_physical_filaments` (`ColorDecomposeRecipe.cpp:250-331`) or `lookup_standard_recipe` (`:333-375`). |
| + Add Material | text action in the filament popup; disabled at cap; tooltip at cap: "The project supports up to 32 filaments. Extra filaments will be discarded." | Opens `ColorPickerDialog`; selected colour adds a virtual physical filament (`FilamentSelectPopup` `:583-620`). |
| Drop warning | orange plural text "The project supports up to 32 filaments. Extra filaments will be discarded." | Shown only in Ready when the most recent `do_auto_match` dropped a cluster at the 32-filament cap (`:2222-2230`, `:4114-4125`); flag resets at each `do_auto_match` entry (`:3480-3487`). |
| Confirm | "Confirm" (primary); tooltip while dirty "Reminder: parameters changed, click Apply to take effect" | `:2239-2248`, `:4149-4158`; enabled only Ready + valid result (`:2290-2295`); disabled while dirty; on OK saves matches from rows, compacts unused virtuals, closes wxID_OK (`:4160-4173`). |
| Skip Matching | "Skip Matching"; tooltip "Skip filament mapping and import as a single-color model" | `:2234-2237`; `on_skip_clicked` sets `m_skipped`, clears new filaments/matches, cancels computation, closes as Cancel (`:4079-4088`); caller imports geometry only without painting (`Plater.cpp:15855-15859`). |
| Window close / Escape | Cancel | `run_textured_mesh_import_dialog` sees wxID_CANCEL without `was_skipped`/fallback -> returns false, load aborts (`Plater.cpp:15867-15870`). |
| Progress dialog | "Processing" / "Computing texture colors..." with cancel button | `start_computation` creates a modal cancellable `ProgressDialog` for non-silent computations (`:2300-2310`); initial computation uses the load dialog's progress/cancel callbacks and shows "Matching textures to filaments" (`Plater.cpp:10047-10052`; `TextureImportDialog.cpp:2306-2309,2420-2426`). |
| Mesh repair question | title "Mesh repair"; text "The mesh has non-manifold geometry or open boundaries. You can import it as-is or repair it before importing."; buttons "Import without repair", "Repair and import" (accent/recommended), "Cancel" | `on_mesh_repair_decision_required` (`:2562-2611`); only when `Ask` and mesh is open/non-manifold (`TextureToColor.cpp:657-668`); Cancel cancels initial computation or restores Ready/Idle; other choices set decision and restart computation (`:2580-2611`). `RepairMesh` uses CGAL PMP (`Repair.hpp:109-252`). |
| Compute error dialog | title "Error"; text "Computation failed. Please adjust parameters and retry."; OK | Shown for non-initial failed computation (`:2512-2560`); initial failure sets fallback geometry-only (`:2545-2550`). |
| Texture import warning | title "Texture Import Warning"; text "Texture import failed. The model appears to contain texture data, but the texture import process could not be completed. The model will be imported as geometry only."; OK | Shown by `load_files` after dialog fallback (`Plater.cpp:10057-10063`). |

## 3. Libraries: what is really used, and Ares status

| Library / function | Use in the original (source lines) | Ares today / disposition |
| --- | --- | --- |
| OpenCV `cv::imdecode`, `cv::cvtColor` (`TexturePainting.cpp:36-61`) | Decode raw PNG/JPEG `TextureImage` bytes to BGR `CV_8UC3`; RGBA/RGB pixel buffers to BGR (`COLOR_RGBA2BGR`/`COLOR_RGB2BGR`). | **Has to be ported/reused.** W33 `texture_displacement::decode_colored_png` matches libpng for 8/16-bit PNG; W33 page converts JPG/PNG/BMP through browser canvas (`textureDisplacement.ts:265`). Core has no JPEG decoder. Decide decoder/tolerance (see Decisions). |
| OpenCV `cv::Mat`/`cv::Rect`/`cv::Vec3b` (`TexturePainting.cpp:150-275`, `TextureToColor.cpp:200-278`) | In-memory BGR texture buffer, vertical multi-texture atlas, bilinear 7-point sampling. No OpenCV clustering is called by `TextureToColor`. | **Replace with identical pixel buffers.** No library-specific maths beyond the decode step; can be pure Rust and bit-exact if pixel input matches. |
| OpenCV 8-bit Lab/k-means (`project/obj/opencv.rs`, `project/obj/colour.rs`) | Used by the **old** assemble-list OBJ colour path (`ObjColorUtils`, `OrcaSlicer.cpp:762-816`), not by `TextureToColor`. | **Has it.** Keep it for assemble-list; do not mistake it for the new CIEDE2000 pipeline. |
| CGAL `Surface_mesh<Exact_predicates_inexact_constructions_kernel::Point_3>` and mesh conversions (`CgalUtils.hpp:19-20,26-80`) | Convert `TriMesh` <-> CGAL mesh for repair/smoothing/cluster; `is_mesh_halfedge_compatible` custom checks (`:54-...`). | **Port the sequence and face order.** Ares already carries the same CGAL-version building blocks in `project/export_stl/repair` (`soup.rs`, `orient.rs`, `surface.rs`, `shells.rs`, `cracks/stitch.rs`, `cdt*.rs`/`cubic.rs`/`planar.rs`; see `docs/architecture/web-fix-model.md`), but `Repair.hpp` needs its own CGAL PMP order, limits and face/vertex iteration around them. |
| CGAL PMP repair (`Repair.hpp:109-252`) | `repair_polygon_soup`, `orient_polygon_soup`, `polygon_soup_to_polygon_mesh`, `remove_degenerate_faces`, `stitch_borders`, `duplicate_non_manifold_vertices`, `extract_boundary_cycles`, `triangulate_hole`; hole limits 500 per cycle / 5000 total (`:29-42`); `CGAL::is_closed` (`ColorUtils.cpp:859-918`); self-intersection check/removal (`ColorUtils.cpp:149-154`). | **Port the `Repair.hpp` sequence and limits around the existing blocks** (`cracks/stitch.rs` = `stitch_borders`; `cdt*.rs`/`cubic.rs`/`planar.rs` = `triangulate_hole`; `soup.rs`, `orient.rs`, `surface.rs`, `shells.rs`); they come from the same CGAL version, so the ordering and face indices can be equal to the last bit. |
| CGAL PMP smoothing and remesh (`ColorUtils.cpp:187-360,717-817`) | Topological label smoothing is pure topology; geometric boundary smoothing builds `CGAL::AABB_tree` (`:100-102,321`), uses `PMP::compute_face_normal`, `CGAL::centroid`, `AABB_tree::closest_point` (5 iterations, `:330-357`); `remesh_mesh` uses `PMP::isotropic_remeshing` + `remove_self_intersections` (not called by the dialog's `TextureToColor`/`ClusterAndSmooth` path today, only helper API). `mesh_cluster` uses `PMP::face_area` and face adjacency (`:1456-1650`). | **Port in plain doubles.** EPICK centroid of two points and projection onto a triangle are plain-double operations; keep the same order. The tree is built once while points move (old boxes, new triangles), so start with a plain nearest search over the current triangles and only add the traversal if a probe case differs. |
| CGAL in `mesh_cluster`/connected groups (`ColorUtils.cpp:1363-1420,1456-1650`) | Face groups and face adjacency via `faces_around_face`; `face_area`. | **Can be replaced identically** if face indices and CGAL face iteration order are preserved; otherwise tolerance. |
| TBB `tbb::parallel_for` (`TextureToColor.cpp:321,627,739,928`; `ColorUtils.cpp:1001,1298,1483,1501` etc.) | Independent face sampling, repair resampling, cluster assignment, k-means assignment, nearest-colour; no RNG in TextureToColor/ColorUtils. | **Replace with rayon/parallel map**; deterministic per-index results. Preserve per-index write semantics and tie rules. |
| Eigen / admesh `indexed_triangle_set` (`TriMesh.hpp`, `ColorUtils.cpp` includes) | `Vec3f` geometry, `indexed_triangle_set`; `AABBTreeIndirect` for repair resampling/remesh label transfer. | **Has it / replace with Ares types.** Ares has `IndexedTriangleSet`, `AABBTreeIndirect`-equivalent or must port the nearest-triangle query exactly. |
| Assimp v5.3.1/5.4.3 (`Format/AssimpImport.cpp:60-93,188-334`; `deps/Assimp/Assimp.cmake`) | Importer for `.glb/.gltf/.fbx`: `aiProcess_Triangulate | GenNormals | PreTransformVertices | SortByPType`; `FlipUVs` for `.glb/.fbx`; keeps hierarchy for pre-transform; removes points/lines; concatenates meshes in scene order; keeps triangles, UVs, material index; diffuse/base-color texture embedded or external; base/diffuse colour; error messages. | **Has to be ported or replaced.** Ares has no Assimp; pure-Rust glTF reader is needed for GLB/glTF; FBX keeps its refusal in this task. Assimp's triangulation, pre-transform float rounding, vertex order, normal/UV flip and material selection determine geometry; exact parity is a decision. |
| nlohmann JSON (`ColorDecomposeRecipe.cpp:138-192`) | Reads `resources/filament_mixing/standard_color_recipes.json` into standard recipe entries. | **Has data already.** Ares embeds compressed `standard_color_recipes.json.deflate` (`filament_mixer/data/`); deserialize with serde instead of nlohmann. |
| `ColorDecomposeRecipe` / `ColorDecomposeDialog` (`ColorDecomposeRecipe.cpp:114-489`; `ColorDecomposeDialog.cpp:180-963`) | Standard recipes, measured blend lookup, material-list decomposition, CMYW/RYBW auto-mix, decompose dialog and filament-limit precheck. | **Reuse W41 FilamentMixer/colour decomposition** (`measured.rs` + recipes data already on this line; take the rest from W41 TODO 738/812 when merged; do not write a second Lab/recipe implementation). |
| `boost::filesystem`, `ResourcePathUtils.hpp`, `nowide` (`Format/OBJ.cpp:262-405`, `AssimpImport.cpp:150-280`) | Resolve `mtllib`/`map_Kd`/Assimp textures relative to the model or absolute; case-insensitive resource path resolution. | **Has to be ported to the core adapter boundary** (no filesystem in WASM core; resolver callback in `project/obj.rs`/model loader as in `docs/architecture/obj-colour-import.md`). |

## 4. Window pictures and saved reference projects

The window pictures were taken with 2.5.5 on display `:283` using the same dialog
(initial Auto, Smooth 5, Auto-merge checked, Confirm, Save As). The textured OBJ copy in
`inputs/` has only `map_Kd` flattened from `textures/two_color.jpg` to `two_color.jpg` so the
probe can copy both files into the work directory; the JPEG bytes are the original extracted
from `two_color_jpeg.glb`. The vertex-colour OBJ is our own two-cube fixture (red left cube,
blue right cube; 16 vertices, 24 triangles).

| Case | Input | Input sha256 | Dialog picture | Saved 2.5.5 project | Saved sha256 | Filaments after Confirm |
| --- | --- | --- | --- | --- | --- | --- |
| MTL sphere | `test_two_color_sphere.obj` + `.mtl` | `ba348c998b0f…f8f38cb1` | `pictures/mtl3-dialog.png` | `references/mtl3.3mf` (36,708 B) | `18bdc3d49e73…6e9ef1` | `#26A69A`, `#1135B2`, `#BF3F3F`; object/part extruder 2; painted facets |
| Textured sphere | `textured.obj` + `textured.mtl` + `two_color.jpg` | `0113972bf23d…119a649b` | `pictures/textured-dialog.png` | `references/textured.3mf` (161,932 B) | `81316cd72ad6…f5374f1` | `#26A69A`, `#0000FE`, `#FE0000`; extruder 2; painted facets |
| PNG GLB | `two_color_png.glb` | `9196caa64850…e5d9ada8` | `pictures/glb-dialog.png` | `references/glb.3mf` (149,473 B) | `bb71a976e9ca…38c6d77` | `#26A69A`, `#6000BF`, `#E7001F`; extruder 2; painted facets |
| Vertex-colour OBJ | `vertex_colors.obj` | `964b70677ab3…2d5cad9b` | `pictures/vertex2-dialog.png` | `references/vertex2.3mf` (29,826 B) | `06a6380ee7f2…73d6bd8` | `#26A69A`, `#0000FF`, `#FF0000`; extruder 2; painted facets |

Every saved project hash differs from its input hash; the saved files are 3MF project
archives containing the new physical filaments, `Metadata/model_settings.config` with object and
part extruder 2, and painted triangle attributes in the `3D/Objects/*.model` member. The
original `two_color_sphere.obj`/`textured.obj` and the `two_color_png.glb` fixtures are from
`OrcaSlicer/tests/data/texture_import/` (the README documents their construction; the sphere is
from the RF47 PR discussion and the textured variant samples two halves of the JPEG extracted
from `two_color_jpeg.glb`).

## 5. Code steps and proofs against the original

Each step has a reference produced by the original 2.5.5 code and a red-first Ares test. The
probe follows `tools/chain-probe/mesh-boolean.cpp`: a small C++ executable linked against the
original `libslic3r` (TexturePainting/TextureToColor) and driven by JSON arguments, writing
deterministic JSON/archive artifacts.

1. **Texture probe (new `tools/chain-probe/texture-import.cpp`, plus a `.nix` derivation like
   `mesh-boolean.nix`).** Modes:
   - `paint --input <obj|glb> --mode face|texture --colors 0|4|8|16 --smooth 0..10 --repair
     ask|none|repair` -> `painted.json` (`vertices`, `indices`, `face_colors`, `cluster_colors`,
     `matches` against a fixed filament list) and `meta.json` (cluster count, repair decision,
     max deltaE).
   - `match --clusters ... --filaments ...` -> `matches.json` (indices, deltaE);
     `delta --rgb ... --rgba ...` -> CIEDE2000 values.
   - `apply --input ... --output project.3mf` to compare the painted facet states in a saved
     3MF against Ares.
   Cases: the four fixtures above, plus an open-mesh OBJ for Ask/ImportWithoutRepair/RepairAndImport
   and Cancel; Auto vs fixed counts; smooth 0/5/10; auto-merge on/off; ΔE boundary colours near 5.
   For closed fixtures with no repair, assert exact painted arrays/matches; for repair/smoothing
   record maximum vertex drift and painted-facet differences, and use the probe to decide the
   tolerance (see Decisions). This is the same native-probe pattern as the mesh-boolean slice.
2. **Core load.** Add the textured-model data and `has_importable_texture` to Ares; route the
   existing OBJ parser's `vertex_colors`, `face_colors`, `uvs`, `has_uv_png` through the
   `Model.cpp:357-457` OBJ branches; add the OBJ MTL texture resolver; keep plain OBJ and CLI
   behaviour unchanged. Proof: the probe's `painted.json` for the four fixtures and the saved
   facet states match; existing OBJ/assemble-list parity tests stay green.
3. **Core painting/apply.** Port `TexturePainting.cpp` and `TextureToColor/*` (CIEDE2000,
   farthest-point/adaptive clustering, smoothing, repair, sampling, `apply_painted_mesh_to_volume`)
   into `crates/ares-core`; add the session/action API and facet-state writer. Reuse the W33 PNG
   decoder and W41 FilamentMixer/recipe code where they apply. Proof: probe `painted.json`,
   `matches.json`, `apply` archive facet codes; the saved project has the same filament list,
   object/part extruder and painted facets as the reference; slicing the reopened project matches
   the reference layer heights/G-code where geometry is exact.
4. **Page window.** Build the `Import Model` dialog in the browser (native-looking non-webview
   window) with all controls from section 2, async worker computation with cancel/progress, mesh
   repair dialog, filament selector/mapping/auto-merge/auto-mix/Decompose Color, new physical and
   mixed filaments, and the plater apply result. Proof: browser tests against the four saved
   references (filament colours, painted facets, object/part extruder) and the dialog pictures;
   Skip Matching imports plain geometry; Cancel leaves the current model unchanged; mesh repair
   question buttons; keyboard/touch rules.
5. **GLB reader.** Add a pure-Rust GLB/glTF loader matching the Assimp path (flags, triangle
   filtering, vertex/UV/material order, texture embedding/external resolution, merge/compact);
   keep FBX refusal. Proof: probe `TexturedMesh`/`painted.json` and saved reference `glb.3mf`;
   malformed/missing-texture cases and both embedded PNG/JPEG; the two-color GLB must keep both
   colours and match the reference facet set.

## Decisions needed before code

1. **CGAL geometry cannot be equal to the last bit with a Rust replacement.** Repair
   (`repair_polygon_soup`/`orient_polygon_soup`/`stitch_borders`/`triangulate_hole`) and geometric
   boundary smoothing (`AABB_tree::closest_point`, `CGAL::centroid`, exact predicates) determine
   vertex coordinates, vertex/face order and labels. A Rust replacement can match the two-color
   fixtures' cluster colours and likely facet sets, but repaired or smoothed meshes will have
   different float coordinates and possibly different triangle order; the saved 3MF geometry and
   downstream G-code can differ. Need a decision: port the used CGAL algorithms exactly (large) or
   accept a measured geometry tolerance while requiring the painted facet set/colours to match
   (the probe will report max coordinate drift and facet mismatch; expected sub-0.01 mm on the
   smoothing-only fixtures, larger on repaired meshes).
2. **Colour clustering/smoothing tie rules.** `ColorUtils.cpp` uses C++ `std::sort` (deduplicate
   colours), `std::nth_element` (adaptive P99 radius), `unordered_map`/`unordered_set` iteration
   (geometric boundary polylines and flood fill), farthest-point ties and double-precision
   CIEDE2000; small ordering differences can pick different centres near the ΔE 5/25 thresholds and
   change the filament count/colours or painted facets. Decide whether to port the exact C++
   ordering/tie rules (recommended for the probe cases; Ares already has GCC-sort helpers) or allow
   cluster/colour differences within a tolerance. The probe will quantify the worst case.
3. **Image decode.** OpenCV `imdecode`/`cvtColor` is the original decoder; W33's core decoder is
   PNG-only and its page uses the browser canvas for JPEG. Browser canvas/libjpeg vs OpenCV
   libjpeg-turbo can differ by a few pixel levels (IDCT rounding, colour management, alpha), which
   can shift cluster centres or boundary labels. Decide whether to port libjpeg-turbo decode into
   core (and use it on the page) or accept a small pixel/cluster difference; PNG can be exact via
   the W33 decoder.
4. **Assimp GLB/glTF and W41 availability.** A pure-Rust glTF reader will not generally match
   Assimp's `Triangulate | GenNormals | PreTransformVertices | SortByPType | FlipUVs` vertex order,
   float pre-transform rounding, normals and material/texture selection; decide whether to port
   the needed Assimp subset/processing order or accept geometry differences (FBX stays refused
   either way). Also confirm that the W41 `ColorDecomposeRecipe`/`ColorDecomposeDialog` port
   (TODO 738/812) will be available for reuse; only the measured blend table and recipe data are
   on this line today, and `Decompose Color`/auto-mix need the selection functions and dialog.

## Decisions recorded (Lead, 2027-01-01)

The project rule is equality with the original, no tolerances.

1. **CGAL:** repair uses the existing CGAL-version blocks in
   `crates/ares-core/src/project/export_stl/repair/` with `Repair.hpp`'s own
   sequence and limits around them. Boundary smoothing is ported in plain
   doubles in the same operation order; start with a plain nearest search over
   the current triangles and only add the tree traversal if a probe case differs.
2. **Order:** port the C++ ordering (`std::sort`, `std::nth_element`, hash
   container insertion order), using `geometry/clipper/ordering/gcc.rs` and the
   libstdc++ orders in `fill/plane_path/ordering/source_order.rs` as helpers.
3. **Pictures:** PNG uses W33's core decoder (bit-equal). JPEG gets its own
   core decoder following libjpeg-turbo's integer path (islow IDCT, fancy
   upsampling, its YCC tables), baseline and progressive, proved equal to
   `imdecode`; not the browser canvas, so CLI and browsers give the same colours.
4. **GLB/glTF:** port the Assimp subset these files use with the same order and
   float operations; FBX stays refused. W41's `ColorDecompose*` arrives with the
   next batches; auto-mix and Decompose Color are the last step.

## Step 4 window decisions (2027-01-01)

The `Import Model` page window keeps the controls of table 2 up to the Filament Mapping rows,
the filament selector popup (Project Physical / New Physical / Project Mixed), Auto-merge, the
drop warning, Confirm, Skip Matching, Cancel, the mesh repair question and both error windows.
The auto-mix buttons, **Decompose Color** and **New Mixed Filaments** are left out completely in
this step because they need W41's recipes, which arrive with batch 10e.

The probe's `texture-import` executable links nixpkgs Assimp 6.0.5 (`assimp-6.0.5-lib`); the
release uses Assimp 5.4.3 (`deps/Assimp/Assimp.cmake`).

AABB hint speed (native, one thread, 298,662 faces, 200 closest-point queries): the previous
linear scan over all face reference points took **1714.3 ms**; the reference-point tree takes
**5.7 ms** (same sum of results). Scaled to the 10,000 border points x 6 passes case, that is
about **514 s** before and **1.7 s** after. The four/five GLB edge fixtures above were compared
with the probe bit for bit; the OBJ corner without a `vt` index now uses the upstream `uv = 0`
start and matches `probe/textured_missing_vt-load.json`.

## Step 4 review corrections (2027-01-01)

The Import Model window no longer waits artificially for the progress window: the tests hold the
worker's `textureImportCompute` reply at the browser seam instead. The painted mesh and match
state stay in `TextureImportHandle`; `compute` returns only cluster colours, `matchState` and
`retarget` update the engine state, `applyTexturedMeshImport(object, handle)` compacts unused
virtual filaments in core, and `previewMesh` sends transferred typed arrays (positions, indices,
face colours, UVs, face texture ids and decoded textures). The page has no colour distance,
cluster logic or match state duplication.

The preview is a small three.js view with the original's palette (`#EEEEEE`, dark `#4C4C55`),
camera (45 degrees, `dist = radius * 3 / zoom`, near/far `dist * 0.01 / 10`, model-view
`translate(0,0,-dist) * translate(pan) * rotateX(rot_x) * rotateY(rot_y) * translate(-centre)`,
start/reset `(-30, 30, 1, 0, 0)`), per-vertex light `0.5 + 0.8 * max(0, dot(n, normalize(0.5,1,1)))`
with flat face normals when the model has no vertex normals, texture repeat/linear sampling, the
original mouse values (0.5 degree per pixel, ±89 X limit, pan `dx/width * radius * 2 / zoom`,
wheel 1.1/0.9, zoom 0.1..20) and the 40 px `canvas_zoom` reset icon at 20 px with 0.78 opacity.
The Multi-Color tab follows the chosen filament colours.

Window corrections: the footer has only Confirm and Skip Matching; Project Mixed Filaments are
selectable and numbered by `compute_display_numbers` (existing physical, new physical, existing
mixed); errors are shown rather than swallowed; `SharedArrayBuffer` is always used for the
cancel flag; texture resources are only `.mtl`/picture files read once; painted files use each
file's own object count.

Measurement with the 298,662-face torus OBJ + PNG in a light-theme headless browser (window
opens -> Multi-Color clickable): before 280.981 s + 87.779 s (368.76 s total); after 6.132 s +
3.212 s (9.344 s total).


## Step 4 review corrections (continued)

The page reads `.mtl` and the picture types OpenCV `cv::imdecode` decodes in the original
(`libslic3r/TexturePainting.cpp:44`; PNG, JPEG, BMP, TIFF, WebP). Core decodes PNG and JPEG;
any other picture that reaches the engine returns the original Texture Import Warning instead
of silently importing a grey model. `flatShading` and `normals` are gone from the preview
protocol, geometry arrays are allocated once at their known length and retargeting only rewrites
the `aColor` attribute. The preview decodes textures to RGBA in core and disposes its renderer
with `forceContextLoss()` on unmount.

## Step 5: mesh repair

`TextureToColor.cpp:614-650` and `TextureImportDialog.cpp:2320-2360` are wired:
`texture_import/repair.rs` calls the existing `MeshRepair.cpp::repair_its` port
(`project/export_stl/repair.rs`) and resamples face colours from the nearest original face
with `AABBTreeIndirect::squared_distance_to_indexed_triangle_set` (`closest_facet`).
The face-colour route repairs open meshes (`open_mesh.obj` now matches
`open_mesh-paint-repair.json`: 8 vertices, 12 faces, one red face). The texture route welds
coincident positions before the open-edge check, as the probe's `two_color_png.glb` repair
result shows (8194 unique vertices, 16384 faces, same two cluster colours); a mesh that is
still open after welding goes through the same `repair_volume` path.

## Step 6: colour decomposition table

`filament_mixer/decompose.rs` ports `ColorDecomposeRecipe.cpp` over the bundled
`standard_color_recipes.json`: `lookup_standard_recipe` (CMYW/RYBW) and
`recommend_from_physical_filaments`, with the generalised measured-blend lookup for two and
three components (`measured.rs`). `ares-wasm` exposes `colorDecomposeRecipe` and
`colorDecomposeRecommend`. The Import Model window controls that consume these recipes
(auto-mix buttons, reset arrow, Decompose Color, + Add Material, New Mixed Filaments) are
not wired into the dialog yet; the state currently carries only physical virtual entries.

## Step 6: the Import Model mixing controls

The window now carries the one-click auto-mix control and reset arrow, the Filament Mapping
popup with the `New Mixed Filaments` group, the `Decompose Color` dialog and `+ Add Material`
(`TextureImportDialog.cpp:485-486,578-584,844,2176,2188,3105-3357`, `ColorDecomposeDialog.cpp`).
All decisions stay in core:

- `texture_import/mix.rs`: `auto_mix` (`apply_auto_standard_mix`), `reset_auto_mix`,
  `add_material`. It reuses existing/new virtual physical filaments by colour and PLA Basic
  (`find_or_add_base_physical`), reuses an identical mixed recipe, resets the dropped flag and
  compacts virtual filaments (`state.rs`, including mixed-component dependency closure and the
  full display-number order).
- `texture_import/decompose.rs` and `decompose/recipe.rs`: `decompose_dialog_state` computes
  the Material List (from existing physical filaments), CMYW and RYBW cards, visibility,
  single-base results, matched colours and the 32-filament limit warnings;
  `apply_decomposed_mixed` adds the required physical bases and one new mixed entry and retargets
  the row (`add_decomposed_mixed_filament`).
- `plater/textured_import.rs`: applies two- or three-component new mixed slots after the new
  physicals (`create_mixed_filament_from_result`), remaps existing mixed slots past new physicals
  and computes paint states; `NewSlot::Mixed` and `blend_color_multi` accept three components.

The page only renders the core state (`TextureImportMappingPanel`, `TextureImportMapping`,
`TextureImportDecompose`, `TextureImportDecomposeHost`, `TextureImportColorPicker`). Texts match
the original literals listed in `~/ares-evidence/worker37/todo823/step6/texts.md`; the original
window states are pictured in `~/ares-evidence/worker37/todo823/step6/{after-automix,decompose-popup,one-new-mixed}.png`.
The browser reference `tests/parity/texture-import/four_colors_automix.3mf` was saved by
OrcaSlicer 2.5.5 for `two_filaments.3mf` + `four_colors.obj` after CMYW auto-mix and Confirm.
