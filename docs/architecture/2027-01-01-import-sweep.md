# Import sweep (TODO 821)

Date: 2027-01-01. Branch: `w43/todo821-import-sweep-0101`.

## Scope and method

Corpus: 247 files. Source files: all importable extensions (.stl, .obj, .amf, .3mf, .step, .stp, .drc, .zip) under `OrcaSlicer/tests/data` (36), non-profile `OrcaSlicer/resources` (35), top-level `tests/parity` (12), `tests/parity/3mf-import-*` (34), `tests/parity/three-mf-geometry-import` (38), plus `tests/parity/drc`, `tests/parity/export-stl-direct`, `tests/parity/stl-closed-import-repair` (18). Generated variants: 59 files from `tools/import-sweep/gen_corpus.py` with seed 20270101 (STL 16, OBJ 10, AMF 6, 3MF 15, STEP 6, ZIP 6).

Commands for every file on both programs: `--info`; `--export-3mf out.3mf --arrange 0 --orient 0`; `--export-stl --outputdir out`; `--slice 0 --arrange 1 --orient 0 --outputdir out`. Fixed presets: `tests/parity/cli-explicit-machine-limits/machine.json` + `process.json` (`Bambu Lab A1 mini 0.4 nozzle`, `0.20mm Standard @BBL A1M`) and `filament.json` (`Bambu PLA Basic @BBL A1M`). The official 2.5.5 binary was used for `--info` and exports; the seeded 2.5.5 binary (`ORCA_REPLAY_SEED=0`) was used for the slice. Four workers on CPUs 0-3, nice 10.

Comparison: exit code, stdout, stderr, result.json (normalized cwd paths and wall-clock keys), output file inventory; `--info` fields (size/bounds, facets, parts, volume, manifold); `--export-3mf` archive members and parsed objects/names/types/components/build transforms/vertices/triangles; `--export-stl` output STL geometry; slice G-code and result warnings. Normalization follows the existing parity harness: generated-by line, wall-clock JSON fields (`*_time`, `sliced_time_with_cache`, `version`, `generator`), and `Metadata/model_settings.config` `<object>` block order sorted by id; remaining bytes/XML/JSON are compared exactly.

## Result

**232 equal, 15 different.** All STL, OBJ, AMF, 3MF, DRC and ZIP variants except the two 3MF export causes below matched; the 15 differences are three causes:

| cause | rows | exact difference | original source | verdict |
| --- | ---: | --- | --- | --- |
| STEP/STP slice route | 13 | `--info`, `--export-3mf`, `--export-stl` refuse identically (exit 250, unknown file format); `--slice 0` refuses in native with `Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.` while Ares slices (exit 0 for 10 files, 156 for 2, 206 for 1) | `OrcaSlicer/src/libslic3r/Model.cpp:479-487` (`Model::read_from_file` has no `.step`/`.stp` branch; `read_from_step` at `:240` is only used by GUI `Plater.cpp:9804-9811`) | **Recorded extension, no change.** ARD-0115 (`docs/architecture/ard-0115-step-import.md`, table row `StepMeshDialog/Plater.cpp`) gives the GUI's STEP route to `crates/ares-cli`; the CLI slice acceptance is intentional. |
| `face_property` dropped in exported model XML | 1 (`OrcaBadge.3mf`) | native object models carry `face_property="3"` on triangles; Ares omits the attribute (same vertices/triangles) | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7827-7833` writes `its.properties[i]`; Ares `project/export/xml/mesh_model.rs:71-94` omitted it (importer `bbs_3mf.cpp:4052` and Ares mesh store `project/domain/mesh.rs:131` already keep it) | **Repaired** (`19d28ea80e` red, `554cc47cd8` fix). `project/export/xml/mesh_model.rs` now mirrors `FaceProperty::from_string`/`to_string` (`deps_src/admesh/stl.h:171-217`): writes types 1..=3 (`1` small overhang, `2` small hole, `3` exterior appearance), appends a non-zero area as `%f` with six decimals, and omits `0`/`normal`/invalid/out-of-range values; attribute follows the `paint_*` attributes. The window Save route (`PlaterSession::save_project` in `plater/save.rs` → `project/export.rs` → same `write_mesh_object`) is covered by `window_save_writes_face_property_values`; a plain STL export stays byte-identical (no `face_property` emitted). |
| `<assemble_item>` order in `Metadata/model_settings.config` | 1 (`auto_pa_line_dual.3mf`) | native order `[8,9,10,5,6,7,3,4]` in the step-1 run, Ares `[3,4,5,6,7,8,9,10]`; objects/matrices equal | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6227` (`std::map<ModelObject const*, ObjectData>`) and `:8637-8645` iterate the pointer-keyed map; Ares `project/export/xml.rs:202-215` writes object-id order | **No rule, order without meaning; nothing to repair.** Five original runs without `setarch -R` and five with it both changed between runs: without `[5,6,7,3,4,8,9,10]` (runs 1, 4, 5) and `[4,5,6,3,10,7,8,9]` (runs 2, 3); with `[6,7,3,4,5,8,9,10]` (run 1), `[3,4,9,10,5,6,7,8]` (run 2), `[4,5,6,3,10,7,8,9]` (runs 3–5). The order follows object allocation addresses in the pointer-keyed map, not object ids; evidence `~/ares-evidence/w43/todo821/assemble-order/`. |

Verdicts: STEP CLI acceptance stays as recorded in ARD-0115; `face_property` is written again; `<assemble_item>` order has no rule to match.

## Differences by cause

### STEP/STP slice route (13)

| file | group | seed | exact difference |
| --- | --- | --- | --- |
| `generated/step_assembly_placements.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `generated/step_colours.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `generated/step_inch.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares exit 206: run found error, return -50, exit... |
| `generated/step_one_solid.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `generated/step_several_solids.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `generated/step_unicode_names.step` | step | 20270101 | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `source/OrcaSlicer/tests/data/cone_band_seam_overshoot.step` | source-tests-data | - | slice exit native=250 (unknown file format) vs Ares exit 156: cone_band_seam_overshoot.step: One object has an empty first layer and can't be printed. Please Cut the bottom or enable supports. |
| `source/OrcaSlicer/tests/data/cone_tilted_seam_pcurve.step` | source-tests-data | - | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `source/OrcaSlicer/tests/data/security_classification.step` | source-tests-data | - | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `source/OrcaSlicer/tests/data/surface_model_geometric_set.step` | source-tests-data | - | slice exit native=250 (unknown file format) vs Ares exit 156: No layers were detected. You might want to repair the model or check its size or thickness and retry. |
| `source/OrcaSlicer/tests/data/utf8_part_names.step` | source-tests-data | - | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `source/tests/parity/export-stl-direct/cube.step` | source-parity-import | - | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |
| `source/tests/parity/export-stl-direct/cube.stp` | source-parity-import | - | slice exit native=250 (unknown file format) vs Ares slices: exit 0, writes out/plate_1.gcode and out/result.json |

### `face_property` in exported model XML (1)

| file | group | seed | exact difference |
| --- | --- | --- | --- |
| `source/OrcaSlicer/resources/handy_models/OrcaBadge.3mf` | source-resources | - | export-3mf: 3 `3D/Objects/*.model` files omit native `face_property="3"` triangle attributes (OrcaSlicer Badge Horizontal_45/Vertical_46/Logo_47); vertices, triangles and matrices equal |

### `<assemble_item>` order (1)

| file | group | seed | exact difference |
| --- | --- | --- | --- |
| `source/OrcaSlicer/resources/calib/pressure_advance/auto_pa_line_dual.3mf` | source-resources | - | export-3mf `Metadata/model_settings.config` differs only in `<assemble_item>` order: native `[8,9,10,5,6,7,3,4]` vs Ares `[3,4,5,6,7,8,9,10]`; object blocks, transforms and all other members equal |

## Equal files (232)

| file | group | seed | result |
| --- | --- | --- | --- |
| `generated/3mf_3dbuilder_style.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_build_transform_mirror_scale.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_components_nested.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_cura_style.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_empty_name.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_missing_build.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_object_type_other.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_object_type_support.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_prusaslicer_style.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_requiredextensions.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_second_model_resources.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_unicode_name.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_units_inch.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_units_meter.3mf` | 3mf | 20270101 | equal |
| `generated/3mf_unknown_namespace.3mf` | 3mf | 20270101 | equal |
| `generated/amf_constellation.amf` | amf | 20270101 | equal |
| `generated/amf_inch.amf` | amf | 20270101 | equal |
| `generated/amf_metre.amf` | amf | 20270101 | equal |
| `generated/amf_plain.amf` | amf | 20270101 | equal |
| `generated/amf_several_objects.amf` | amf | 20270101 | equal |
| `generated/amf_zipped.amf` | amf | 20270101 | equal |
| `generated/obj_all_vertex_forms.obj` | obj | 20270101 | equal |
| `generated/obj_crlf.obj` | obj | 20270101 | equal |
| `generated/obj_degenerate_faces.obj` | obj | 20270101 | equal |
| `generated/obj_groups_objects.obj` | obj | 20270101 | equal |
| `generated/obj_line_continuation.obj` | obj | 20270101 | equal |
| `generated/obj_missing_mtl.obj` | obj | 20270101 | equal |
| `generated/obj_negative_indices.obj` | obj | 20270101 | equal |
| `generated/obj_polygons.obj` | obj | 20270101 | equal |
| `generated/obj_quads.obj` | obj | 20270101 | equal |
| `generated/obj_vertex_colors.obj` | obj | 20270101 | equal |
| `source/tests/parity/cube08.stl` | source-parity | - | equal |
| `source/tests/parity/cube10.stl` | source-parity | - | equal |
| `source/tests/parity/h2c-startup-hotend.3mf` | source-parity | - | equal |
| `source/tests/parity/irregular-tetrahedron.stl` | source-parity | - | equal |
| `source/tests/parity/non-symmetric-wedge.stl` | source-parity | - | equal |
| `source/tests/parity/orca_cli_ender3.3mf` | source-parity | - | equal |
| `source/tests/parity/overhang.stl` | source-parity | - | equal |
| `source/tests/parity/shared-mesh-components.3mf` | source-parity | - | equal |
| `source/tests/parity/tree-ledge.stl` | source-parity | - | equal |
| `source/tests/parity/tree-printed-shelf.stl` | source-parity | - | equal |
| `source/tests/parity/tree-roof-base.stl` | source-parity | - | equal |
| `source/tests/parity/unequal-end-prism.stl` | source-parity | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/colorgroup-no-color-attr.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/colorgroup-no-id.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/colorgroup-pid-extruder2.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/metadata-after-named-missing.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/metadata-name-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/metadata-no-name.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/object-id-missing.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/object-type-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-attribute-defaults/triangle-pid-material-attrs.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-object-shape-validation/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-object-shape-validation/object-mesh-and-components.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-object-shape-validation/object-neither.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-object-shape-validation/unreferenced-bad-triangle-index.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/build-item-p-path-control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/component-missing-referenced.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/component-unauthorized-referenced.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/component-unauthorized-unreferenced.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/nested-production-submodel-control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/submodel-p-path-component-authorized-different.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/submodel-p-path-component-unauthorized.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-production-components/unreferenced-missing-component.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/duplicate-rel-id.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/orphan-model-rels.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/package-rels-extra-submodel.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/rels-alternate-model-type.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-relationship-admission/submodel-rels-ignored.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-required-extensions/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-required-extensions/positive-only.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-required-extensions/positive.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-unknown-elements/control.3mf` | source-parity-import | - | equal |
| `source/tests/parity/3mf-import-unknown-elements/positive.3mf` | source-parity-import | - | equal |
| `source/tests/parity/drc/cube_edgebreaker.drc` | source-parity-import | - | equal |
| `source/tests/parity/drc/cube_sequential.drc` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/cube.amf` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/cube.obj` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/dummy.drc` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/multi.amf` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/named.amf` | source-parity-import | - | equal |
| `source/tests/parity/export-stl-direct/shifted.amf` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/contradiction-rollback.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/disconnected-inward.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/disconnected-opposite.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/disconnected-scaled.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/disconnected-zero.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/epsilon-above.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/epsilon-adjacent-below.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/epsilon-below.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/epsilon-exact.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/excluded-degenerate.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/excluded-high-valence.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/excluded-open.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/float-volume.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/inward-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/inward-binary.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/outward-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/outward-binary.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/signed-zero-permuted.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/slice-inward-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/slice-outward-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/slice-wrong-authored-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/wrong-authored-ascii.stl` | source-parity-import | - | equal |
| `source/tests/parity/stl-closed-import-repair/wrong-authored-binary.stl` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-boundary-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-boundary-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-future-format.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-malformed-project-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-model-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-modern-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-modern-empty-build.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-modern-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-modern-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-modern-unknown-project-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/bambu-versioned-components.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/malformed-model.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/malformed-project-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/old-untagged-orca-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/old-untagged-orca-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/old-untagged-orca-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/other-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/other-components-instances.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/other-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/other-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/other-unknown-project-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-components-instances.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-empty-build.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-future-format.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-legacy-print-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-model-config.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/prusa-versioned-components.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-precedence-absent.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-precedence-empty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-precedence-nonempty.3mf` | source-parity-import | - | equal |
| `source/tests/parity/three-mf-geometry-import/tagged-orca-unknown-project-config.3mf` | source-parity-import | - | equal |
| `source/OrcaSlicer/resources/calib/cornering/SCV-V2.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/filament_flow/Orca-LinearFlow.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/filament_flow/Orca-LinearFlow_fine.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/filament_flow/flowrate-test-pass1.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/filament_flow/flowrate-test-pass2.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/filament_flow/pass1.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/input_shaping/fast_tower_test.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/input_shaping/ringing_tower.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/pressure_advance/auto_pa_line_single.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/pressure_advance/pa_pattern.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/pressure_advance/pressure_advance_test.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/pressure_advance/tower_with_seam.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/retraction/retraction_tower.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_provino_unit.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_230_190.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_240_210.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_250_230.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_270_230.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_280_240.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/belt_temp_tower_320_280.stl` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/temperature_tower/temperature_tower.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/vfa/vfa.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/calib/volumetric_speed/SpeedTestStructure.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/3DBenchy.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/OrcaCube_v2.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/OrcaPlug_v2.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/OrcaSliced.3mf` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/OrcaToleranceTest.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/Orca_stringhell.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/Stanford_Bunny.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/Voron_Design_Cube_v7.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/calicat.drc` | source-resources | - | equal |
| `source/OrcaSlicer/resources/handy_models/ksr_fdmtest_v4.drc` | source-resources | - | equal |
| `source/OrcaSlicer/tests/data/20mm_cube.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/2x20x10.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/A.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/A_upsidedown.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/V.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/V_standing.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/bridge.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/cube_with_concave_hole.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/cube_with_concave_hole_enlarged.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/cube_with_concave_hole_enlarged_standing.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/cube_with_hole.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/extruder_idler.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/extruder_idler_quads.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/frog_legs.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/ipadstand.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/overhang.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/pyramid.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/simplification.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/sloping_hole.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/small_dorito.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_3mf/Geräte/Büchse.3mf` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_3mf/Prusa.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_3mf/shared_mesh_components.3mf` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_stl/ASCII/20mmbox-CR.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_stl/ASCII/20mmbox-CRLF.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_stl/ASCII/20mmbox-LF.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_stl/ASCII/20mmbox-nonstandard.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/test_stl/Geräte/20mmbox-čřšřěá.stl` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/texture_import/two_color_sphere/test_two_color_sphere.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/texture_import/two_color_sphere/test_two_color_sphere_textured.obj` | source-tests-data | - | equal |
| `source/OrcaSlicer/tests/data/two_hollow_squares.obj` | source-tests-data | - | equal |
| `generated/stl_ascii.stl` | stl | 20270101 | equal |
| `generated/stl_ascii_crlf.stl` | stl | 20270101 | equal |
| `generated/stl_ascii_missing_endsolid.stl` | stl | 20270101 | equal |
| `generated/stl_ascii_two_solids.stl` | stl | 20270101 | equal |
| `generated/stl_ascii_upper_tabs.stl` | stl | 20270101 | equal |
| `generated/stl_binary.stl` | stl | 20270101 | equal |
| `generated/stl_binary_count_too_large.stl` | stl | 20270101 | equal |
| `generated/stl_binary_count_too_small.stl` | stl | 20270101 | equal |
| `generated/stl_binary_solid_header.stl` | stl | 20270101 | equal |
| `generated/stl_binary_truncated.stl` | stl | 20270101 | equal |
| `generated/stl_binary_zero_triangles.stl` | stl | 20270101 | equal |
| `generated/stl_degenerate_duplicate.stl` | stl | 20270101 | equal |
| `generated/stl_huge_1000mm.stl` | stl | 20270101 | equal |
| `generated/stl_magics_colors.stl` | stl | 20270101 | equal |
| `generated/stl_nan_vertex.stl` | stl | 20270101 | equal |
| `generated/stl_tiny_0.1mm.stl` | stl | 20270101 | equal |
| `generated/zip_chinese_gbk.zip` | zip | 20270101 | equal |
| `generated/zip_chinese_utf8.zip` | zip | 20270101 | equal |
| `generated/zip_folders.zip` | zip | 20270101 | equal |
| `generated/zip_several.zip` | zip | 20270101 | equal |
| `generated/zip_umlaut_cp437.zip` | zip | 20270101 | equal |
| `generated/zip_umlaut_utf8.zip` | zip | 20270101 | equal |

Evidence: `~/ares-evidence/w43/todo821/` (`manifest.json`, `corpus/`, `results.jsonl`, `diffs/`). Harness: `tools/import-sweep/run_sweep.py`; generator: `tools/import-sweep/gen_corpus.py` (seed 20270101).
