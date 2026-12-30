# OrcaSlicer 2.5.5 bed shape dialog (TODO 720)

Upstream pin: `3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a` (OrcaSlicer v2.5.5),
paths relative to `OrcaSlicer/src/slic3r/` unless noted.

## Scope and source boundary

This slice ports the printer settings **Bed Shape** dialog:

- `GUI/Tab.cpp:8755-8796` `TabPrinter::create_bed_shape_widget`: the `Set ...`
  button in the `printable_area` row of Basic information / Printable space;
  on OK it reads `shape`, `custom_texture`, `custom_model` and writes
  `printable_area`, `bed_custom_texture`, `bed_custom_model` only when the
  shape is non-empty. An empty shape writes nothing and still notifies the
  preset change.
- `GUI/BedShapeDialog.cpp` + `BedShapeDialog.hpp`: `BedShape` classification,
  page mapping, default field values, `set_shape`/`update_shape`, STL shape
  load, texture/model load/remove and the exact messages.
- `GUI/2DBed.cpp` + `2DBed.hpp`: the 2D preview canvas: fit, grid steps,
  axes and labels.
- `libslic3r/BuildVolume.cpp:25-92`: bed classification (rectangle, circle,
  convex, custom, invalid) shared with the print-volume gate.
- `libslic3r/TriangleMesh.cpp:430-433` `horizontal_projection` and
  `libslic3r/TriangleMeshSlicer.cpp:2437-2460` `project_mesh`: STL contour at
  the two planes -1e10/1e10, `union_(top.front(), bottom.back())`, `union_ex`.

Core sources: `crates/ares-core/src/bed_shape.rs` (dialog state and field
rules), `bed_shape/classify.rs` (shared `BuildVolume` classification moved out
of `project_slice/state/print_volume.rs`), `bed_shape/stl.rs` (STL contour and
suffix/size helpers), `bed_shape/fields.rs` (`PointCtrl`/`TextCtrl` rules).
The WASM binding is `crates/ares-wasm/src/bed_shape.rs`; JS wrappers are
`web/packages/ares-wasm-js/src/bedShape.ts` plus `AresSlicer.bedShape*`.

## Decisions

1. **Printer write target.** The dialog itself writes nothing: it is a pure
   presentation over the core dialog state and hands over one object
   (`printableArea`, `bedCustomTexture`, `bedCustomModel`) in `onAccept`.
   Slice C connects the `Set ...` button and `onAccept` to W1's printer preset
   draft (TODO 719 step B), the counterpart of `state/filamentDraft.ts`.
   Until that seam exists the dialog is opened directly in browser tests via
   its public component entry; no test-only switches are added.
2. **Browser asset values.** `bed_custom_texture` and `bed_custom_model` store
   `<first 16 hex digits of SHA-256 of the bytes>/<File.name>`, unique per
   content like the original's per-folder paths. The bytes are kept in a
   separate IndexedDB database in `web/app/src/state/bedFiles.ts`
   (`saveBedFile(file): Promise<string>`, `loadBedFile(value):
   Promise<Uint8Array | undefined>`); W44 reuses these functions for Create
   Printer and preset bundles. The label shows only the last path part, the
   tooltip the whole value; a value whose bytes are missing shows the label in
   `#E14747` and the tooltip `Not found: <value>`. Values loaded from a project
   or preset that are not edited stay byte-identical even when their bytes are
   unknown. There is no automatic deletion.
3. **`ConfigWizard::PageBedShape` is not part of the port.** In 2.5.5 the
   class is never created: `GUI/GUI_App.cpp:10056-10057` is commented out and
   `run_wizard` opens `GuideFrame`.
4. **Core reuse.** STL bytes go through the existing `stl::load` reader, then
   the same `raw_mesh()` vertex centring as every other STL in the core
   (`Model.cpp:2793-2808,1703-1711`: float centring subtraction and the volume
   translation in double, cast back to float); the contour comes from
   `mesh_slicer::slice_mesh_slabs` at planes -1e10/1e10, then
   `union_polygons_paths` + `union_ex`, with no new projection code.
   File errors are a typed enum with the exact original texts; suffix and size
   checks live in core and are shared with W44 TODO 732 slice 8. The bed
   classification was moved out of `project_slice/state/print_volume.rs`, not
   copied; slicing output stays byte-identical.
5. **3D bed rendering is out of 720.** `PartPlateList::update_logo_texture_filename`
   (`PartPlate.cpp:8213-8226`) and `Bed3D::set_shape` (`3DBed.cpp:270-305`)
   render texture/model on the 3D bed; that is TODO 736 (table first).
6. **Dead/native UI details.** `Bed_2D::set_pos` has no caller in 2.5.5 and
   the position crosshair stays dead; wx sizing/DPI scaling/theme constants are
   replaced by app theme colours and CSS; native modal error dialogs become
   inline dialog messages/toasts with the same texts.

## Dialog behavior table

| Rule | Source | Core / web |
|---|---|---|
| Title `Bed Shape`; OK/Cancel; Escape cancels; combo pages Rectangular/Circular/Custom | `BedShapeDialog.cpp:101-188,214-330` | web shell + core page names |
| Page mapping: Rectangle/Invalid→Rectangle, Circle→Circle, Convex/Custom→Custom | `BedShapeDialog.cpp:115-127`, `BuildVolume.cpp:25-92` | `BedShapePage`, shared `classify` |
| Rectangle fields: Size default (200,200), min 0, max 214700; Origin default (0,0), min -107350, max 107350; mm | `BedShapeDialog.cpp:63-98` | `fields.rs` |
| Circle field: Diameter default 200, mm | `BedShapeDialog.cpp:88-98` | `fields.rs` |
| Initial rectangle fields = bbox size and `-bbox.min`; circle diameter = 2×RANSAC radius; custom keeps points and leaves Rectangle fields at defaults | `BedShapeDialog.cpp:147-162,494-505` | `BedShapeDialog::new` |
| `PointCtrl` shows whole numbers without decimals, others with 2 decimals; accepts `.` and `,`; invalid restores previous pair + `Invalid numeric.`; out of range clamps + `Value is out of range.` | `Field.cpp:2870-2935` | `fields.rs` |
| `TextCtrl` coFloat diameter formats with `double_to_string` (4 decimals, trailing zeroes stripped), accepts `.`/`,`, `%` refuses, invalid/out-of-range rules as `Field.cpp:475-563` | `Field.cpp:100-137,475-563` | `fields.rs` |
| `update_shape` reads shown text: rectangle 3-decimal values round to 2 decimals on open/OK; size x/y == 0 returns; circle 72 points i=1..72; custom = last loaded custom shape | `BedShapeDialog.cpp:547-604` | `BedShapeDialog::update_shape` |
| `load_stl`: `.stl` suffix first, invalid model error, empty projection error, >1 disjoint error, single contour CCW in mm; error keeps loaded shape | `BedShapeDialog.cpp:610-648` | `bed_shape/stl.rs` |
| `load_stl`/`load_model`/`load_texture` sets choice to `NONE` before suffix check, so a rejected file clears the previous choice | `BedShapeDialog.cpp:650-686` | `load_texture`/`load_model` |
| Texture accepts `.png`/`.svg`; model accepts `.stl` (ASCII case-insensitive); path value stored unchanged | `BedShapeDialog.cpp:650-686` | suffix helpers |
| Texture/Model panel: filename label last path part or `None`; tooltip whole value; missing bytes red `#E14747` + `Not found: <value>`; Remove disabled at None; Remove only clears | `BedShapeDialog.cpp:330-481` | `bedFiles.ts` + dialog |
| 2D preview: fit both shape and (0,0), 10 px border, grid step 100/50/20/10 mm for short edge ≥6000/1200/600/else, bold every 5th line, red/green origin axes to 5 em, blue origin dot, `(0,0)`, `1x1 Grid: %d mm` | `2DBed.cpp` | web canvas with app theme colours |
| OK writes `printable_area` points, `bed_custom_texture`, `bed_custom_model` only when shape non-empty | `Tab.cpp:8770-8782` | `BedShapeDialog::accept` + `onAccept` |
| Browser asset path `<sha256[0..16]>/<File.name>`; own IndexedDB database; W44 reuses `saveBedFile`/`loadBedFile` | Lead decision | `web/app/src/state/bedFiles.ts` |
| W44 shared validation: suffix checks and `STL_SVG_MAX_FILE_SIZE_MB` = 3 MB (`FileHelp.hpp:5`, `FileHelp.cpp:12-25`) | `CreatePresetsDialog.cpp:2091-2142,2178-2237` | `bed_shape/stl.rs` helpers |
| 3D bed texture/model rendering deferred to TODO 736 | Lead decision | out |
| `ConfigWizard::PageBedShape` not built (class never created in 2.5.5) | `GUI_App.cpp:10056-10057` | out |

## Verification

- Core tests `crates/ares-core/tests/bed_shape.rs` cover classification, page
  mapping, initial values and rounding, both number fields and messages,
  texture/model clearing before suffix checks, STL contour and all four STL
  errors.
- Probe `tools/chain-probe/bed-shape.nix` compiles pinned `BuildVolume.cpp`,
  `Model`/`TriangleMesh::horizontal_projection`/`project_mesh` and
  `BedShapeDialog.cpp` functions extracted verbatim by `bed-shape-cut.py`.
  `ARES_ORCA_BED_SHAPE_BIN` selects it for the parity test.
- Browser spec covers the three pages, dialog messages, STL load errors,
  texture/model upload/missing/remove, 2D preview grid/axes/labels, OK/Cancel
  `onAccept` values and byte-identical stored values; no Set-button wiring
  until slice C.
