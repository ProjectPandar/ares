# Window 3MF plate pictures

Status: TODO 672 slice 4 design (approved with corrections); implementation follows.
Target upstream: OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`).

## Upstream boundary

`Plater::export_3mf` (`Plater.cpp:20525-20817`) regenerates pictures for every
plate before `store_bbs_3mf` (`bbs_3mf.cpp:6492-6634`), for Save Project,
Generic 3MF and sliced-file exports alike (only `Backup` skips them). Each
plate gets four 512×512 RGBA renders (`PartPlate.hpp:433-434`):

| member | camera | view | flags |
|---|---|---|---|
| `Metadata/plate_<N>.png` | Ortho | Iso | printable-only, show bed, transparent bg, plate box; no selection highlight |
| `Metadata/plate_<N>.png` small 128 | — | — | box average of primary (`bbs_3mf.cpp:6985-7020`) |
| `Metadata/plate_<N>_no_light.png` | Ortho | Iso | same as primary, `ban_light=true` |
| `Metadata/top_<N>.png` | Ortho | Top_Plate | show bed, transparent bg, `ban_light=false` |
| `Metadata/pick_<N>.png` | Ortho | Top_Plate | `for_picking=true`, `ban_light=true`, RGB = instance `identify_id` |

Pick RGB is the instance's `id().id`, not `SceneObject.id`: `3DScene.cpp:938-942`
sets `model_object_ID = instance->id().id` (window uses `use_loaded_id = false`);
it equals the writer's `identify_id` in `model_settings.config` and
`slice_info.config` (`bbs_3mf.cpp:8610-8619,8859-8882`) and the G-code's object
labels (`ModelInstance::get_labeled_id`, `Model.hpp:1442-1448`). In the window
that number is a run-time object counter, so it is different in every session;
what counts is that file, pick picture and G-code agree. Ares keeps the loaded
`identify_id` for all three (`ProjectInstance::identify_id`), new instances get
the next free one. A test proves every pick colour is an `identify_id` of that
plate in the same file.

What is drawn (`GLCanvas3D.cpp:7006-7025`): only printable model-part volumes
(no modifiers, negative parts, blockers, enforcers, wipe tower) whose
convex-hull box lies completely inside the plate build volume (min z = -1e10)
with max z > 0; objects sticking out are absent from all four pictures. The
bed is never drawn (`show_bed` is true for Iso but the bed call is commented
out). `printable_only` is false in all four calls; no axes, labels, gizmos,
selection or hover colours. `plateThumbnails.ts` draws the bed for the plate
bar, so its scene is not reused as is.

Iso camera: box of visible volumes, +1% in x/y and +2% in z
(`GLCanvas3D.cpp:7034-7052`), `select_view(Iso)`, `zoom_to_box`, orthographic.
Top_Plate centres on the plate build volume with
`zoom = min(w/plate_width, h/plate_depth)` (`:7042-7135`).

Shading uses the original thumbnail shader
(`resources/shaders/110/thumbnail.{vs,fs}`): its light constants,
`emission_factor = 0.1`, and `discard` below z = 0; not the viewport lights.
Colours pass through `adjust_color_for_rendering`. With `ban_light` the colour
is flat and alpha = `(255-(extruder_id-1))/255`, blending off. Painted parts
keep their painted colours, and in no-light every painted colour carries its
own alpha (`GLVolume::simple_render`, `3DScene.cpp`); pick is not painted.

PNG is encoded in core, not the page (2D canvas premultiplies alpha and would
damage no-light alpha codes): the page sends raw bottom-up RGBA rows from
`readRenderTargetPixels`; core encodes pictures with `gcode_thumbnails::png::encode`
and the 128 px small copy with `encode_saved_preview` (box average,
`bbs_3mf.cpp:6985-7020`), so the writer can be byte-compared with native for
the same pixels. Members are written primary (+small) first, then no_light,
top, pick, in plate order (`bbs_3mf.cpp:6539-6590`); root rels cover
relationships follow the written plate images. The current plate's
`Metadata/plate_<N>.json` first-layer bbox (`generate_first_layer_bbox`,
`Plater.cpp:14372-...`, `:20630-20635`) is already produced by slice 3's
`plate_json`; pictures add only the PNG members.

## Ares boundary

- **Main-thread capture.** WebGL lives only in the app's `Viewport` (the
  worker/core has no canvas). Extend the existing `viewport/plateThumbnails.ts`
  into a `platePictures` capture module: one 512 render target/canvas reused
  across all plates and views; `Top_Plate` uses the build-volume rectangle and
  `Iso` frames the plate's volume bounding box; primary/top/no_light use the
  scene's filament/volume colours with selection cleared; `pick` renders each
  object's instance `identify_id` as flat RGB bytes with depth test and no
  blend. Small 128 is box-averaged in core from the primary RGBA. All four
  views are rendered in the page; raw bottom-up RGBA rows (no page PNG
  encoding, no data URLs) are transferred to the worker, and core encodes the
  PNGs. The original always draws from the 3D editor volumes whichever page is
  open, including Preview exports (Ctrl+G).
- **Cost.** Four 512² renders + readbacks per plate; sequential with a yield
  between plates so many-plate projects keep the UI responsive. The capture is
  taken at export time only (no continuous invalidation), reusing one target
  and clearing it per view. Time is O(plates × 4 × 512²); no per-export cache.
- **No WebGL / context lost.** Export still succeeds: omit the PNG members
  that could not be rendered (and their rels/plate metadata entries) rather
  than fail Save Project, Generic 3MF or sliced file. Reusing a loaded file's
  pictures is only the fallback when nothing could be drawn
  (`bbs_3mf.cpp:6583-6628`); normally all are drawn again at every export.
  Never write placeholder or zero images.
- **Core/writer.** Add an optional `PlatePictures` argument (per plate:
  primary/no_light/top/pick raw bottom-up RGBA rows) to the shared `write_package`
  path (`saved_assets::PlateImages` already writes `Metadata/plate_<N>.png`,
  `_small.png`, `no_light`, `top`, `pick` and root rels). Callers: Save
  Project, Generic 3MF, sliced file; the same capture feeds all three. Worker
  protocol gains a pictures payload on export requests; `exports.ts` captures
  before calling the existing session methods; `FileMenu`/Save Project paths
  pass it through. No second 3MF writer and no renderer in Rust/WASM.
- **Tests.** Writer byte-exact with synthetic RGBA in both 2.5.5 lanes;
  browser E2E checks all three exports include the PNG members in native
  member order, 512 px primary/no_light/top/pick and 128 px small, pick colours
  equal `identify_id`s of that plate in the same file, an object half outside
  the plate is missing, a painted object, export from Preview (Ctrl+G), and
  export without WebGL omits pictures without failing. Pixel comparison against
  Native is renderer-dependent; browser checks dimensions and content.
