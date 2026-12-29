# Window STL export (File menu and object/multi-selection menus)

Status: slice 1 design. Upstream: OrcaSlicer v2.5.5
(`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). Paths below are relative to
`src/slic3r/GUI` unless noted.

## Source boundary

### Menu rows and enable predicates

- File > Export (`MainFrame.cpp:3144-3148`):
  - `Export all objects as one STL...` (`_L("Export all objects as one STL") + dots`,
    tooltip `Export all objects as one STL`) -> `Plater::export_stl()` (defaults
    `extended=false, selection_only=false, multi_stls=false, FT_STL`).
  - `Export all objects as STLs...` (tooltip `Export all objects as STLs`) ->
    `Plater::export_stl(false, false, true)`.
  - Both are enabled by `MainFrame::can_export_model()` (`MainFrame.cpp:2034-2037`):
    plater exists and `model.objects` is non-empty. There is no save, slice or
    busy check.
- Object menu (`GUI_Factories.cpp:1075-1115, 1728-1750, 1761-1815`):
  - `Export as one STL...` (empty tooltip) appears directly in
    `create_common_object_menu` (`:1728-1750`) and again in the `More` submenu
    appended by `create_extra_object_menu` (`:1791-1811`). The single-object
    menu has no `Export as STLs...` row.
  - Predicate: `selection.is_single_full_instance() ||
    selection.is_single_full_object()`.
- Multi object/instance menu (`GUI_Factories.cpp:1436-1457, 2206-2321`): the
  `More` submenu contains `Export as one STL...` (same predicate:
  `is_multiple_full_instance() || is_multiple_full_object()`) and
  `Export as STLs...` (predicate: `is_multiple_full_object(nullptr)`). Volume-only
  multi-selection menus pass `export_op=false` and have no export rows.
- The rows are appended unconditionally and greyed by `wxEVT_UPDATE_UI`
  (`wxExtensions.cpp:73-77, 108-114`), not hidden.

### `Plater::export_stl` behavior

`Plater::export_stl` is at `Plater.cpp:20151-20412` (FFF; SLA is out of scope).

1. It returns immediately when `model.objects` is empty. After the file/directory
   dialog path is known, a `selection_only` call whose selection is not
   `is_single_full_object()` or `is_multiple_full_object()` returns with **no
   output**. Thus the native menu predicate admits `SingleFullInstance` and
   `MultipleFullInstance` and opens the dialog, but the handler writes nothing
   (no empty STL). In the page those rows are greyed out and no dialog/download
   happens.
2. FFF mesh creation (`mesh_to_export_fff_no_boolean`, `:20198-20240`):
   - `csg::model_to_csgmesh(mo, Identity, back_inserter,
     mpartsPositive | mpartsNegative | mpartsDoSplits)` (`ModelToCSGMesh.hpp:26-82`)
     iterates `mo.volumes`: `ModelPart` is a Union part, `NegativeVolume` is a
     Difference part; `ParameterModifier`, `SupportBlocker`, `SupportEnforcer`
     and precise-seam subtypes are omitted. A splittable volume
     (`its_is_splittable`, `MeshSplitImpl.hpp:203-216`) is emitted as a stack
     Push, its `its_split` pieces as Union parts, and a Pop. Each part carries
     `(trafo * volume.get_matrix()).cast<float>()`.
   - If every part is Union (`csg::is_all_positive`), `csgmesh_merge_positive_parts`
     (`CSGMesh.hpp:107-120`) materializes each part in order using
     `its_transform(mesh, Transform3f, true)` and `its_merge`. This is the normal
     no-negative path: positive volumes and split pieces are transformed in
     float32 and merged; `its_transform` swaps each triangle's first two
     vertices when the part determinant is negative.
   - Otherwise the pinned window checks the CGAL meshes and calls
     `csg::perform_csgmesh_booleans` / `MeshBoolean::cgal::cgal_to_triangle_mesh`
     in a `try/catch`.
   - If the resulting mesh is empty (boolean check failure, CGAL exception, or
     empty output), it pushes the plater error notification with the exact text
     `Unable to perform boolean operation on model meshes. Only positive parts
     will be exported.` and falls back to merging every `ModelPart` volume
     transformed by `its_transform(vol_mesh, vol.get_matrix(), true)` (double
     transform, negative determinant swaps face winding). Negative volumes,
     modifiers and splits are ignored in this fallback.
   - Instances: `instance_id == -1` copies the composed mesh once per
     `mo.instances` entry with `m.transform(i->get_matrix(), true)` and merges
     them in instance order; a valid non-negative id transforms the single
     instance. Instance transforms use the double `Transform3d` overload and
     also swap face winding for negative determinants. The non-printable flag is
     not consulted: every instance selected by the branch is exported.
3. File menu branches:
   - `selection_only=false, multi_stls=false`: merge `mesh_to_export(o, -1)` for
     every object in model order into one mesh; no origin translation; one binary
     STL to the chosen file.
   - `selection_only=false, multi_stls=true`: for every object in model order,
     `mesh_to_export(o, -1)`, then `mesh.translate(-o->origin_translation.cast<float>())`;
     write one file per object via `Slic3r::store_stl(path, &mesh, true)`.
4. Selection branches:
   - Single full object: if `instances.size() > 1`, merge all instances; if
     `instances.size() == 1`, transform that instance. If `instances.size() == 1`,
     translate the result by `-origin_translation.cast<float>()`.
   - Multiple full objects, one STL: merge `mesh_to_export(object, instance)` for
     every selected `(object, instance)` pair in `Selection::get_selected_object_instances()`
     order (object index ascending, instance index ascending); no origin
     translation.
   - Multiple full objects, STLs: for each selected `(object, instance)` pair,
     `mesh_to_export(object, instance)`, translate by
     `-object->origin_translation.cast<float>()`, write one file named from
     `object->name`.
5. `origin_translation` is the `ModelObject` field accumulated by
   `ModelObject::center_around_origin()` (`Model.cpp:1896-1907`). The window
   load path (`Plater.cpp:9883,10339-10366`) runs it for loaded objects;
   clipboard copy preserves it (`Selection.cpp:2147`); split to objects starts
   each result at zero (`Model.cpp:2233-2360`), assemble clears it after
   centering (`GUI_ObjectList.cpp:3378-3380`), and cut clones preserve it
   (`Model.cpp:2130-2139`, `CutUtils.cpp:302-399`). Paste placement keeps the
   copied origin (`Selection.cpp:3324-3349`). Transforms apply the accumulated
   f32 vector only in the three branches above.
6. Binary output: `Format/STL.cpp:43-57` with `binary=true` ->
   `TriangleMesh::write_binary` -> `its_write_stl_binary`
   (`TriangleMesh.cpp:1793-1825`): 80 zero header bytes, uint32 LE triangle
   count, then per triangle 3 float32 normal `(v1-v0).cross(v2-v1).normalized()`,
   3 float32 vertices, 2 zero attribute bytes. `store_stl` ignores write
   failures (returns true); an empty `TriangleMesh` still writes an 84-byte
   file.
7. Names and dialogs:
   - File one STL: `Priv::get_export_file(FT_STL)` (`Plater.cpp:10555-10655`)
     opens a save dialog titled `Export STL file:` with wildcard
     `STL files (*.stl)` and overwrite prompt. Suggested name comes from
     `get_export_file_path(FT_STL)` (`:10507-10553`): if `obj_idx > 0` and
     selection is single full object -> `object->get_export_filename()`
     (`Model.cpp:2618-2636`), else `get_project_name()`; falls back to selected
     object export name / first printable object / first object / `Untitled`,
     then `replace_extension("stl")`. On Windows a differing extension is
     appended and an existing target asks confirmation.
   - File STLs / multi STLs: `wxDirDialog` titled `Choose a directory` with
     `wxDD_DIR_MUST_EXIST`; cancel returns. Per object/instance `get_save_file`
     (`Plater.cpp:20322-20352`) takes `object->name`, repeatedly trims leading and
     trailing `.`/spaces and strips any of the known extensions
     (`.gcode.3mf`, `.zip.amf`, `.stl`, `.3mf`, `.obj`, `.step`, `.stp`,
     `.amf`, `.xml`, `.drc`, `.ply`, `.svg`, `.oltp`, `.gltf`, `.glb`, `.fbx`,
     `.usd`, `.usda`, `.usdc`, `.usdz`, `.abc`, longest first,
     case-insensitive), uses `object` if the base becomes empty, appends `.stl`,
     and while that path exists appends `(1)`, `(2)`, ... . No overwrite prompt
     and no surfaced failure if the path cannot be opened (for example a name
     containing `/` whose directory is absent).
8. The pinned CLI (`OrcaSlicer.cpp:8400-8440`) is a different route:
   it calls `store_stl(path, ModelObject*)` -> `ModelObject::mesh()`
   (`Model.cpp:1703-1714`), which merges only ModelPart volumes with no negative
   subtraction, no splits, no selection/origin branch, and names files
   `obj_<n>_<name>.stl`. It is not the window oracle.

## Ares destination boundary

### Core

- New window-export module under `crates/ares-core/src/project/export/`
  (for example `window_stl.rs`), driven by `PlaterSession` methods in
  `crates/ares-core/src/plater/` (new `export.rs` or `save.rs` beside
  `save_project`). All geometry, selection, name and byte decisions stay in
  Rust; no slicing or reloading of the session is performed.
- Add `origin_translation: Point3d` to `ProjectObject` (default zero, preserved
  by clone/paste). There is no deferred window state: 3MF load keeps its stored
  matrices (only `ensure_on_bed(is_project_file)` grounds instances); non-3MF
  model loads apply the original volume centring (`volume = T(shift)*V`,
  `instance = I*T(-shift)`, `origin_translation = shift`) with the
  `transformation` Euler-angle/scale ports. Export and views read the stored
  matrices; the upstream branch post-translations (`-origin_translation.cast<float>()`)
  apply to those frames. The field is not serialized to 3MF.
- Implement the upstream FFF mesh builder explicitly:
  - sort a borrowed volume sequence with the stable `sort_volumes(true)` order
    (`Model.cpp:1527-1565`); the native GUI load calls it before export;
  - collect positive/negative volumes, run an exact raw `its_split` equivalent
    for splittable volumes (same neighbor traversal, face/vertex output order;
    reuse the neighbor indexing in `mesh_slicer` and a non-centering split
    helper; do not use the UI `split_mesh` which centers and flips), apply
    volume transforms as float32 matrices with determinant winding swap, and
    merge with `its_merge` ordering;
  - implement instance transforms as double transforms with winding swap,
    matching `TriangleMesh::transform(..., true)`, and merge copies in instance
    order;
  - the fallback path and exact notice string are ported verbatim for any object
    with a negative volume: the upstream CGAL subtraction is deferred (the
    current core has no 3D mesh CSG Boolean), so every non-all-positive object
    uses the upstream fallback: positive ModelPart volumes only, with the exact
    notice text. When CGAL is ported later it replaces only this branch.
  - `origin_translation.cast<float>()` post-translations are applied exactly in
    the single-instance/single-full-object, all-objects-STLs and
    multiple-object-STLs branches; not in all-one or multiple-one.
  - Cut, assemble, copy/paste and clone keep `origin_translation` where the
    original does (cut preserves it on each result, `Model.cpp:2130-2139`;
    assemble leaves zero origin, `GUI_ObjectList.cpp:3378-3380`; clipboard
    copy preserves it, `Selection.cpp:2147`); split-to-objects keeps the
    stored result matrices and sets result origin 0 (`Model.cpp:2233-2360`).
  - write binary STL with the existing core binary STL writer; non-finite vertex
    behavior follows the existing writer; write failures are represented as
    bytes only (browser always receives bytes).
- Selection API:
  - `WindowStlTarget { object: u32, volume: Option<u32>, instance: Option<usize> }`
    uses scene/core object and volume ids and instance indices.
  - `PlaterSession::export_stl_selection(&self, project_filename: &str,
    targets: &[WindowStlTarget], multi_stls: bool) -> Result<WindowStlExport,
    SliceError>` and `PlaterSession::export_stl_all(&self, project_filename:
    &str, selection: &[WindowStlTarget], multi_stls: bool)`. The
    `WindowStlTarget` JSON fields are `object` id, optional `volume` id and
    optional `instance` index. `project_filename` is the loaded file's name
    (the native `m_project_name` source).
  - Classify targets with the native full-object/full-instance rules:
    whole-object target selects all instances; instance target selects that
    instance; volume targets are not full. A single object with all instances
    selected is SingleFullObject; multiple objects each with all instances
    selected is MultipleFullObject. SingleFullInstance and
    MultipleFullInstance (and volume/partial selections) are refused so the
    browser never downloads an empty file; all-one/all-STLs have no selection.
  - Return `WindowStlExport { files: Vec<WindowStlFile>, notices: Vec<String> }`
    where each file has the upstream-sanitized native `get_save_file` name (for
    multi-file modes, including duplicate `(1)` suffixes and skipped paths the
    native `store_stl` cannot open on the probe platform) and binary STL bytes.
    One-file modes return one file whose name is the native
    `get_export_file_path(FT_STL)` suggestion after `replace_extension("stl")`
    (`Plater.cpp:10507-10553,10572-10578`): if exactly one full object with
    index > 0 is selected, `object->get_export_filename()`; else the project
    name; then the selected/first printable/first object and `Untitled`
    fallbacks (`Model.cpp:2618-2636`, `Model.cpp:1080-1095`). The same rule
    names File > `Export all objects as one STL...` using the current
    selection passed from the page. The browser saves `result.names[0]`;
    multi-file ZIPs keep the existing document-stem wrapper name.
  - Multiple STLs are packaged as one ZIP by the WASM adapter (stored entries,
    deterministic), preserving each core file name and bytes. The browser
    downloads that single ZIP.

### WASM and web

- New `crates/ares-wasm/src/plater/export.rs` (wired from `plater.rs`):
  - `PlaterSession::exportStl(targets_json: Option<String>, multi_stls: bool)`
    parses the JSON target list, calls the core session method, and returns an
    object with `bytes` and `notice` (empty/null when no notice); multi-file
    output is a ZIP byte array. Add `zip` to `ares-wasm` normal dependencies
    (workspace version already used by core; no new crate download).
  - Update `web/packages/ares-wasm-js` only for transport: request kinds
    (`platerExportStl`), worker dispatch and `PlaterSession.exportStl` method;
    selection JSON uses the existing `FilamentTarget` shape (`object`, optional
    `volume`, optional `instance`).
- `web/app/src/state/exports.ts`:
  - calls the session method, triggers the existing `download` helper, and
    surfaces the exact fallback notice through app state when present;
  - one-file downloads use `result.names[0]` directly (core computes the
    native suggestion from the selection, which File menu passes as the current
    `filamentSelection`); multi-file ZIPs remain `<stem>_STLs.zip`.
  - no geometry, selection, naming-base or byte logic in TypeScript beyond
    menu/menu-name/download/notice.
- `web/app/src/shell/FileMenu.tsx`: replace the two disabled STL rows with
  three-ASCII-dot labels (`Export all objects as one STL...`,
  `Export all objects as STLs...`), enabled when the scene has objects and a
  plater session; keep DRC rows as they are.
- `web/app/src/sidebar/ObjectMenu.tsx`: add `Export as one STL...` for a single
  object/instance target and `Export as one STL...` / `Export as STLs...` for
  multi-object selections (the flat web object menu renders them directly
  rather than inside the native `More` submenu). Enable only for
  `SingleFullObject` / `MultipleFullObject`; render them disabled for
  `SingleFullInstance` / `MultipleFullInstance` and volume selections instead
  of invoking a no-op export. Menu classification lives in `state/exports.ts`
  using scene objects/instances and `filamentSelection`.
- `web/app/src/shell/ExportNotice.tsx` (rendered by `Shell.tsx`): notification
  area displays export notices (`Unable to perform boolean operation on model
  meshes. Only positive parts will be exported.`) with the existing warning
  styling and a close button. `exportNotices` is the only store field added for
  this notice. Ctrl+G stays on G-code until slice 3.

## Included / deferred

Included: all File/object/multi menu STL rows; positive-part merging; split
volumes; instance transforms, unprintable instances, mirrored/scaled/rotated
transforms with determinant winding; origin translation in the exact branches;
native filename cleaning and duplicate collision names; binary STL bytes;
single ZIP browser download; notice and disabled rows for no-output selections.

Deferred: actual 3D CGAL mesh Boolean subtraction for valid negative volumes
(always use the upstream positive-only fallback + notice now; track as its own
TODO with the Mesh Boolean tool); DRC export; SLA STL branch; native file
dialogs/overwrite prompts and Windows invalid-name differences (browser uses
downloads/ZIP and mirrors the probe platform's written-file set); Save
Project/Generic 3MF/sliced export and thumbnails (later slices).

## Verification

Native oracle: `tools/chain-probe/export-stl.{cpp,nix,patch}` built from the
pinned source (`pkgs.orca-slicer.overrideAttrs`, libslic3r, SLIC3R_GUI=OFF),
loaded through the original `Model::read_from_archive` and the archive
branch's `ensure_on_bed(is_project_file)` / `sort_volumes` sequence (3MF input
is not rotated or centred), with the upstream selection dispatch,
`mesh_to_export_fff_no_boolean`, `get_save_file`, edit and clipboard blocks
cut verbatim from `Plater.cpp`, `GUI_ObjectList.cpp`, `GLCanvas3D.cpp` and
`Selection.cpp` by `export-stl-cut.py`; only GUI dialogs/notifications and the
manifest are stubbed. Both recipes take Expat 2.10.0, SLVS and Python from the
shared `common.nix`. Build both official and seeded variants
(`ORCA_EXPORT_STL_SEEDED=0/1`); tests compare every emitted file name and whole
binary STL byte stream, plus the manifest notice list and written-file set.
Fixtures cover: one part; several parts; a modifier + support blocker + negative
part; a disconnected splittable part; mirrored copy (instance and volume
negative determinant); scaled and rotated copies; unprintable copy; two objects
with the same name; names with dots and names containing characters a file
system refuses; nonzero-origin objects (`several-parts`,
`edit-nonzero-three`, `align-front-two-objects`); and edits on those objects:
cut both halves (z=5), split to objects, assemble, copy+paste and clone
(original `Cut`, `ModelObject::split`, GUI merge data flow, clipboard/paste). The committed
fixtures under `tests/parity/window-export/` are shared by the native probe and
browser E2E. The official probe matched all one-part, multi-part,
split, mirror, rotation/scale, unprintable, duplicate-name, dot-name, refused
name, nonordinary fallback and nonzero-origin cases byte-for-byte, including
the exact fallback notice and written-file set. Additional fixtures cover a
rotated+scaled+mirrored+skewed instance (`affine-combined`), a modifier moved
outside its part (`modifier-outside`), several instances
(`several-instances`), a negative volume (`negative-volume`) and an off-centre
STL (`off-centre.stl`) also exercised through project save/reload in
`window_frames`; the four 3MF fixtures run in the STL and Generic 3MF E2E
tables.

Browser E2E (`web/e2e/fileStlExport.spec.ts`, `web/e2e/fileStlEditExport.spec.ts`,
`web/e2e/fileStlEditReload.spec.ts`): File menu rows and object/multi menu
rows; disabled rows for no objects and Single/MultipleFullInstance; single
file downloads and multi ZIP entries compared byte-for-byte against the
official and seeded probe outputs; edit cases exercising all three
`origin_translation`-subtracting branches; one-file download names compared
against the probe's native selection rule for File all-one, object-one and
multi-one; fallback notice visible; the reload test clones an object, moves
the clone, splits it to objects, exports all objects as one STL, reloads the
STL with the same selected preset, slices both, and compares the extrusion
bounds and feature counts; artifacts kept under
`target/web-e2e/file-stl-export/` and `target/web-e2e/file-stl-edit-reload/`. CI oracle wiring adds the two probe variants
(`build-oracle.sh`, `oracle-image.sh`, `restore-oracles.sh` and their env
variables).
