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

232 of 247 rows matched; the per-file list is in the evidence folder (`~/ares-evidence/w43/todo821/manifest.json`, `results.jsonl`, `corpus/`).

## Step 2: round trips (seed 20270102)

Corpus: 266 3MF files. 250 were chosen with seed 20270102 from the 2,504 `.3mf` files under `tests/parity/**`; added all 15 generated `3mf_*` variants and the generated `face-property.3mf` fixture. Files, hashes and per-row diffs: `~/ares-evidence/w43/todo821/roundtrip/` (`manifest2.json`, `corpus2/`, `results.jsonl`, `diffs/`).

Checks per file, using the same fixed presets as step 1 and the seeded 2.5.5 binary for original export/slice, one CPU per slice (`taskset -c 0-3`, four workers, nice 10): **a** Ares `--load-settings machine;process --load-filaments filament --arrange 0 --orient 0 --export-3mf a.3mf input.3mf`, then original slices `a.3mf` and `input.3mf`; **b** original same export to `o.3mf`, then Ares slices `o.3mf` and `input.3mf`; **c** Ares runs the same export command again with `a.3mf` as input and `a2.3mf` as output. G-code comparison strips the generated-by line and compares the rest; refusal compares exit code and stderr. **c** compares archive member order and bytes after normalizing zip dates, `CreationDate`/`ModificationDate`, `p:UUID` and `identify_id` values; `.md5` ignored.

### Result

**266 rows; 0 equal in all three checks.** a: 9 equal, 253 G-code differences, 4 export refusals; b: 9 equal, 253 G-code differences, 4 export refusals (same rows as a); c: 0 equal, 262 archive differences, 4 `no a.3mf` (same 4 export refusals). Every row differs in at least one check.

| cause | rows | exact difference | original source |
| --- | ---: | --- | --- |
| a/b machine-limit cap | 253 | input slice caps `machine_max_acceleration_x/y/travel` at 6000 (`; ... = 6000,6000`), exported 3mf slice uses uncapped 20000/20000/9000; `M201 X6000 Y6000` vs `M201 X20000 Y20000`; time estimate and `M73` progress lines follow. 252 rows show the header pair, `organic-first-layer-roof-tips/witness.3mf` only the `M201` pair; 246 rows differ only in these comments/`M201`/`M73`/time, 7 also in the next row. | `OrcaSlicer.cpp:3296-3331` applies `cli_config.json` `cli_safe*` caps only when `new_printer_name != current_printer_name`; export writes `printer_settings_id` equal to the CLI machine name (`:2342`), so re-slicing the export skips the cap. Ares `project/domain/profile_input/cli_machine_limits.rs` (`three_mf.rs:255`, `stl_settings.rs:104`). Original and Ares export outputs are equal (step 1), so a and b are identical. |
| a/b extra G-code after export preset/transform change | 7 (subset of 253) | 6 rows first differing command is `G1` coordinate/flow by 0.001 (list below); `saved-seam-painted/seamgap.3mf` `M624 AgAAAAAAAAA=` vs `M624 AQAAAAAAAAA=`. Input projects carry non-CLI first filament/transforms (`Creality Generic PLA`, `Bambu PLA Basic @BBL X1C`, `AliZ PLA @P1-X1`); export replaces first filament with `Bambu PLA Basic @BBL A1M`, changes `enable_prime_tower`, and re-centers/changes object matrices (e.g. `10 10 5` → `5 5 1`). | `OrcaSlicer.cpp:2319-2342`, `:3567-3600` (CLI filament/self-index), `bbs_3mf.cpp:8371-8380` (part matrix); original export same. |
| a/b export refused | 4 | `first-3mf-open-errors/garbage.3mf` rc 250, `validation/load-settings-3mf/input.3mf` rc 237, `generated/3mf_missing_build.3mf` rc 250, `generated/3mf_object_type_support.3mf` rc 250; both exporters refuse identically and write no a/o 3mf. | `OrcaSlicer.cpp` CLI export errors; step 1 row refusals. |
| c machine-limit cap skipped on re-save | 262 | `/machine_max_acceleration_x/y`: `[6000,6000]` → `[20000,20000]`; `/machine_max_acceleration_travel`: `[6000,6000]` → `[9000,9000]`. Present in all 262 rows that produced `a.3mf`. | Same cap `OrcaSlicer.cpp:3296-3331`; first export capped the input project, but `a.3mf` already has `printer_settings_id` equal to the CLI machine, so the second export skips the cap. |
| c part matrix changed | 57 | 54 rows only this matrix change; examples `1 0 0 10 0 1 0 10 0 0 1 5 ...` → `1 0 0 20 0 1 0 20 0 0 1 10 ...` (`bed-type-selection/omitted.3mf`), scale `0.40000000000000002` → `0.16000000000000003` (`brim-cross-entry/owner-near-clear.3mf`), mirror/rotation (`window-export/mirrored-turned.3mf` identity → `0 -1 0 0 -1 0 0 0 0 0 1 ...`); `mesh-center-precision/step5.4-beam0.3mf` also z `15` → `22.5`; `saved-nonordinary-volumes/mixed.3mf` also `15 5 7` → `30 10 14` and member `_3`→`_2`; `shared-mesh-components.3mf` also duplicate OrcaSlicer. | `bbs_3mf.cpp:8371-8380` writes `matrix = volume->get_matrix() * volume->source.transform.get_matrix()`; Ares `project/export/geometry/saved_part.rs:91`. Re-loading its own `matrix` into `source_transform` and re-exporting composes it again. Original re-export spot checks match (`omitted.3mf` 10→20, `step5.4-beam0` 15→22.5). |
| c duplicate OrcaSlicer metadata | 24 | second `<metadata name="OrcaSlicer">2.5.5</metadata>` line after `Application`; line 14 `Origin` vs `OrcaSlicer`. | `bbs_3mf.cpp:7310-7323` writes a fresh OrcaSlicer tag while the loaded metadata map still has the old one; Ares `project/export/xml/metadata.rs:70-86`; original same. |
| c plate `model_instance` added | 22 | `<plate>` gains `<model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="8"/></model_instance>`; line 24 `</plate>` vs `<model_instance>`. | `bbs_3mf.cpp:8589-8622` writes instances when `instance_size > 0`; Ares `project/export/scene/plates.rs:67-80`. First export plate has no instances; re-loaded `a.3mf` has one. Original same. |
| c `enable_prime_tower` / `different_settings_to_system` | 19 | `/different_settings_to_system`: `["","",""]` → `["enable_prime_tower","",""]`; `/enable_prime_tower`: `"1"` → `"0"`. | `PrintConfig.cpp:10435-10445` (`normalize_fdm` clears prime tower for one used filament); Ares `project/export/project_settings.rs:37`; original same (`c250` spot check). |
| c `thumbnails` comma space | 23 (all 19 above plus 4) | `/thumbnails`: `\"…,300x300/PNG\"` → `\"…, 300x300/PNG\"`. | `Preset.cpp:1070-1100` `Preset::load_external_config` refreshes unlisted values from the system preset; original same. |
| c `filament_self_index` / filament vectors | 4 | 3 rows `["1","2","1"]` → `["1","2","2"]`; `damaged-self-index/one-x1c.3mf` shrinks 63 filament-vector keys 2→1 (`activate_air_filtration ["0","0"]` → `["0"]`, `filament_self_index ["1","1"]` → `["1"]`). | `OrcaSlicer.cpp:3573-3601` regenerates invalid `filament_self_index`; Ares `options/project_variants.rs:278-317`. |
| c member name/order `_3`→`_2` | 9 | zip member order and `3D/_rels/3dmodel.model.rels` target `…_3.model` → `…_2.model`; one row also component path in `3D/3dmodel.model`, one also part matrix. | `bbs_3mf.cpp:7363-7371` uses `backup_id`; Ares `project/export/mesh_resources.rs:304`, `saved_assets/unsliced.rs:75-78`. |
| c mesh/transform float shift | 2 | `mesh-center-precision/step5.4-beam0.3mf`: vertex z `-2.69999981` → `-2.70000005`, component transform z `2.70000005` → `2.70000029`; `raft-layer-change-lift/mk4-tree-slim.3mf`: vertex z `-0.599999905` → `-0.600000024`, item transform z `0.600000024` → `0.600000143`. | Re-export centering/matrix composition, `bbs_3mf.cpp:8371-8380`; Ares `saved_part.rs:91`. |
| c no `a.3mf` | 4 | Same four export refusals as a/b. | Same as a/b export refused. |

### Differences by file

| file | group | a/b | c |
| --- | --- | --- | --- |
| `generated/3mf_3dbuilder_style.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_build_transform_mirror_scale.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_components_nested.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_cura_style.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_empty_name.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_missing_build.3mf` | generated | both export refused rc=250 | no `a.3mf` (export refused) |
| `generated/3mf_object_type_other.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_object_type_support.3mf` | generated | both export refused rc=250 | no `a.3mf` (export refused) |
| `generated/3mf_prusaslicer_style.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_requiredextensions.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_second_model_resources.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_unicode_name.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_units_inch.3mf` | generated | equal | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_units_meter.3mf` | generated | equal | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/3mf_unknown_namespace.3mf` | generated | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `generated/face-property.3mf` | generated | equal | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/3mf-import-object-shape-validation/control.3mf` | 3mf-import-object-shape-validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/3mf-import-production-components/component-unauthorized-unreferenced.3mf` | 3mf-import-production-components | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/adaptive-cubic-bodies/mk4-adaptive.3mf` | adaptive-cubic-bodies | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/adaptive-cubic-bodies/x1c-adaptive.3mf` | adaptive-cubic-bodies | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-alternate-extra-wall/density-half-on.3mf` | arachne-alternate-extra-wall | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-alternate-extra-wall/spiral-off.3mf` | arachne-alternate-extra-wall | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-fuzzy-f1/billow-displacement.3mf` | arachne-fuzzy-f1 | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-fuzzy-f1/billow-extrusion.3mf` | arachne-fuzzy-f1 | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-fuzzy-f1/perlin-combined.3mf` | arachne-fuzzy-f1 | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-fuzzy-f1/ridgedmulti-displacement.3mf` | arachne-fuzzy-f1 | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-fuzzy-f1/zero-thickness.3mf` | arachne-fuzzy-f1 | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-top-wall-inset-depth/stepped-rib-all-walls.3mf` | arachne-top-wall-inset-depth | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne-top-wall-split/mk4-stock.3mf` | arachne-top-wall-split | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/arachne/default-prisms.3mf` | arachne | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/auto-brim-exact-group-assignment/single-auto.3mf` | auto-brim-exact-group-assignment | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/auto-brim-object-small-speed/perimeter-object-base.3mf` | auto-brim-object-small-speed | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/auto-brim-object-small-speed/perimeter-percent.3mf` | auto-brim-object-small-speed | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/auto-brim-object-small-speed/two-objects.3mf` | auto-brim-object-small-speed | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/auto-brim-object-speed/auto_brim-global-only.3mf` | auto-brim-object-speed | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/avoid-crossing-external-frame/x1c-detour0.3mf` | avoid-crossing-external-frame | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/backup-id-edges/border-mid2.3mf` | backup-id-edges | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/bbl-absolute-e-end-label-reset/a1-byobject-absolute-e.3mf` | bbl-absolute-e-end-label-reset | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/bbl-jerk-tail-signed-zero/negative-zero-z.3mf` | bbl-jerk-tail-signed-zero | machine-limit cap | machine_max 6000→20000/9000; filament_self_index |
| `source/tests/parity/bbl-layer-object-labels/empty-template.3mf` | bbl-layer-object-labels | machine-limit cap | machine_max 6000→20000/9000; filament_self_index |
| `source/tests/parity/bed-type-selection/omitted.3mf` | bed-type-selection | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-brim-fallback/auto-brim-on-both-plates.3mf` | belt-brim-fallback | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/belt-placement/independent-heads-standard.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/belt-placement/ir3-v2-modifier-stock-walls.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot1.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-multipart-two-slots-slot2.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-precise-center-copies-slot2.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-support-off-enforcer.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-support-off-plain.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/belt-placement/ir3-v2-two-part-copies-by-layer-slot2.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-two-part-copies-by-object-one-slot.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-two-slots-all-features.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/ir3-v2-wall-modifier-then-cutter.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/belt-placement/staggered.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/belt-placement/two-part-wide-nozzle.3mf` | belt-placement | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/brim-consumes-efc-region-polygons/inner-efc0-outline1.3mf` | brim-consumes-efc-region-polygons | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/brim-consumes-efc-region-polygons/inner-efc0p3-outline0.3mf` | brim-consumes-efc-region-polygons | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/brim-cross-entry/copy-far-wide.3mf` | brim-cross-entry | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/brim-cross-entry/owner-near-clear.3mf` | brim-cross-entry | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/brim-ears-consumes-efc-outline/ears-efc0-outline0.3mf` | brim-ears-consumes-efc-outline | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/brim-ears-consumes-efc-outline/ears-efc0p3-outline1.3mf` | brim-ears-consumes-efc-outline | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/byobject-perobject-multi-copy-brim/combined-brim.3mf` | byobject-perobject-multi-copy-brim | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/classic-unsupported-wall-last/disabled-control.3mf` | classic-unsupported-wall-last | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/clipper-wrapper-geometry/round-offset-short-edge-at-threshold.3mf` | clipper-wrapper-geometry | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/combine-infill-region-view/one-layer-distinct.3mf` | combine-infill-region-view | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/combined-brim-bed-exclusion/combined-window.3mf` | combined-brim-bed-exclusion | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/consistent-grid-object-bounds/crosszag-compensation0.3mf` | consistent-grid-object-bounds | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/convert-unit-inputs/tiny.3mf` | convert-unit-inputs | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/counterbore-partiallybridge/rotated-slot-15.3mf` | counterbore-partiallybridge | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/counterbore-partiallybridge/rotated-slot-1p003.3mf` | counterbore-partiallybridge | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/damaged-self-index/one-x1c.3mf` | damaged-self-index | machine-limit cap | machine_max 6000→20000/9000; 63 filament keys 2→1 |
| `source/tests/parity/disabled-neighbor-brim-mask/absent.3mf` | disabled-neighbor-brim-mask | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/export-3mf-multi-native/orient-multi-plain.3mf` | export-3mf-multi-native | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/export-3mf-option-matrix/two-offcentre.3mf` | export-3mf-option-matrix | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/export-stl-plain-raw/plain.3mf` | export-stl-plain-raw | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/fan-mover-axis-role/s-comment-custom.3mf` | fan-mover-axis-role | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fan-mover-custom-fan-state/lead-legacy.3mf` | fan-mover-custom-fan-state | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fan-mover-lead-time-endpoint/g0-end-window.3mf` | fan-mover-lead-time-endpoint | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fan-mover-reader/lowercase-axis.3mf` | fan-mover-reader | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fan-mover-split-flush-remainder/split-high-precision.3mf` | fan-mover-split-flush-remainder | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fan-reader-xyz/control.3mf` | fan-reader-xyz | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/filament-group-flush-mechanisms/x2d_pla_five_filaments_last_filament_flush_bias.3mf` | filament-group-flush-mechanisms | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fill-group-flow-ratio-key/ratio-equal.3mf` | fill-group-flow-ratio-key | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/first-3mf-open-errors/garbage.3mf` | first-3mf-open-errors | both export refused rc=250 | no `a.3mf` (export refused) |
| `source/tests/parity/first-layer-travel-jerk/zero-default.3mf` | first-layer-travel-jerk | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fix-model/damaged-painted.3mf` | fix-model | equal | machine_max 6000→20000/9000 |
| `source/tests/parity/fixed-surface-layer-direction/mk4-fixed-top.3mf` | fixed-surface-layer-direction | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/flush-volumes-matrix-cli/core-one-single-pla.3mf` | flush-volumes-matrix-cli | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/fuzzy-allwalls-rng-order/allwalls.3mf` | fuzzy-allwalls-rng-order | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-auto-flush-hybrid/alternate-maxima.3mf` | h2c-auto-flush-hybrid | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-auto-flush-hybrid/right-0-3.3mf` | h2c-auto-flush-hybrid | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-auto-flush-hybrid/right-3-3.3mf` | h2c-auto-flush-hybrid | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-stock-nozzles/02-left.3mf` | h2c-stock-nozzles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-stock-nozzles/04-06-dual-direct.3mf` | h2c-stock-nozzles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/h2c-stock-nozzles/04-06-right.3mf` | h2c-stock-nozzles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/hotend-rate-variant/mixed.3mf` | hotend-rate-variant | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/hotend-rate-variant/witness.3mf` | hotend-rate-variant | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/imex-plate-routing/idex-copy-head-map.3mf` | imex-plate-routing | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/imex-plate-routing/plate-copy.3mf` | imex-plate-routing | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/inner-only-brim/concave.3mf` | inner-only-brim | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/inner-only-brim/two-holes.3mf` | inner-only-brim | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/instance-name-sanitize/leading-special-target.3mf` | instance-name-sanitize | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/interlocking-base/same-extruder-beam1.3mf` | interlocking-base | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/ironing-overrides-and-clamp/object-ironing-spacing-min.3mf` | ironing-overrides-and-clamp | machine-limit cap + `G1 X120.189 Y64.206 E.02176` → `G1 X120.189 Y64.207 E.02176` | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/jerk-dedup-tolerance/within-native-tolerance.3mf` | jerk-dedup-tolerance | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/klipper-separate-jerk-xy-clamp/lower-x-control.3mf` | klipper-separate-jerk-xy-clamp | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/lateral-multiline/ll-m2-9pzw01.3mf` | lateral-multiline | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/lateral-multiline/ll-m3-PdvvMh.3mf` | lateral-multiline | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/legacy-brim-ears/outer-only-legacy-disabled.3mf` | legacy-brim-ears | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/legacy-placeholder-vector-suffix/control.3mf` | legacy-placeholder-vector-suffix | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/line-anchoring-zaa/top6-enabled-flag0.3mf` | line-anchoring-zaa | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/m1020-filament-change/towerless-change.3mf` | m1020-filament-change | machine-limit cap | machine_max 6000→20000/9000; filament_self_index |
| `source/tests/parity/m140-initial-bed/unused-hotter-filament.3mf` | m140-initial-bed | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/mesh-center-precision/step5.4-beam0.3mf` | mesh-center-precision | equal | machine_max 6000→20000/9000; part matrix changed; mesh z float shift |
| `source/tests/parity/mixed-filament-runtime/comma-whole.3mf` | mixed-filament-runtime | machine-limit cap + `G1 X34.438 Y150.456 E-.16189` → `G1 X34.438 Y150.457 E-.16189` | machine_max 6000→20000/9000 |
| `source/tests/parity/mixed-filament-runtime/parts-gradient.3mf` | mixed-filament-runtime | machine-limit cap + `G1 X56.73 Y154.205` → `G1 X56.73 Y154.206` | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/mixed-filament-runtime/parts-type2-tower.3mf` | mixed-filament-runtime | machine-limit cap + `G1 X64.472 Y105.705 F42000` → `G1 X64.471 Y105.705 F42000` | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/mixed-filament-runtime/sequential-fixed-whole.3mf` | mixed-filament-runtime | machine-limit cap + `G1 X34.438 Y150.456 E-.16189` → `G1 X34.438 Y150.457 E-.16189` | machine_max 6000→20000/9000 |
| `source/tests/parity/mixed-overhang-reference-flow/fixed-off.3mf` | mixed-overhang-reference-flow | machine-limit cap + `G1 X58.98 Y152.955` → `G1 X58.98 Y152.956` | machine_max 6000→20000/9000 |
| `source/tests/parity/mk4-layer-change/mk4base-no-tower.3mf` | mk4-layer-change | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/modifier-bottom-shell/classic-horizontal-four.3mf` | modifier-bottom-shell | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/modifier-top-shell/arachne-equal.3mf` | modifier-top-shell | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/modifier-top-shell/classic-one.3mf` | modifier-top-shell | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/multi-instance-brim/target.3mf` | multi-instance-brim | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/multiline-preoffset-crop/tri_hexagon_multiline_h2.3mf` | multiline-preoffset-crop | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/no-move-z-lift/kobra3-file-start-writeback.3mf` | no-move-z-lift | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/no-tower-timelapse-gate/x2d-no-tower-farthest-enabled.3mf` | no-tower-timelapse-gate | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/non-tower-flush-precision/interface.3mf` | non-tower-flush-precision | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-hilbert-ironing/hilbert-disabled-control.3mf` | object-hilbert-ironing | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-layer-profiles/duplicate.3mf` | object-layer-profiles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-layer-profiles/empty.3mf` | object-layer-profiles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-layer-profiles/layer-ranges.3mf` | object-layer-profiles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-layer-profiles/malformed-number.3mf` | object-layer-profiles | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/object-layer-ranges/modifier-range.3mf` | object-layer-ranges | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/object-table/outer_wall180_part_255.3mf` | object-table | equal | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/organic-first-layer-roof-tips/witness.3mf` | organic-first-layer-roof-tips | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/outer-only-brim/concave.3mf` | outer-only-brim | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/outer-only-brim/zero-width.3mf` | outer-only-brim | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/pa-signed-zero/negative-zero.3mf` | pa-signed-zero | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/pa-variant/distinct.3mf` | pa-variant | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/painted-brim-small-positive-width/painted-width-four.3mf` | painted-brim-small-positive-width | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/painted-fuzzy/stock-fuzzy-painted-face-noise-billow.3mf` | painted-fuzzy | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/painted-fuzzy/stock-fuzzy-painted-prism-prime-tower-mmu.3mf` | painted-fuzzy | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/painted-fuzzy/stock-fuzzy-painted-xy-contour-compensation.3mf` | painted-fuzzy | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/painted-side-cut/split-d0p5.3mf` | painted-side-cut | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-head-retraction-column/x2d_pla_auto_map_toolchange_boundary.3mf` | per-head-retraction-column | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/per-head-retraction-column/x2d_pla_bowden_inner_wall_nil_override.3mf` | per-head-retraction-column | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/per-head-retraction-column/x2d_pla_concentric_ironing_auto_map.3mf` | per-head-retraction-column | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/per-object-draft-compositions/far-brim-all.3mf` | per-object-draft-compositions | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-draft-compositions/near-control-all.3mf` | per-object-draft-compositions | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-draft-shield/copies-all.3mf` | per-object-draft-shield | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-draft-shield/copies-single.3mf` | per-object-draft-shield | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-draft-shield/transitive-all.3mf` | per-object-draft-shield | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-draft-triple/near-single-no-brim-2.3mf` | per-object-draft-triple | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-skirt-brim-types/auto-formula.3mf` | per-object-skirt-brim-types | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/per-object-skirt-brim/far-control.3mf` | per-object-skirt-brim | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/per-object-skirt-min-brim/far-20.3mf` | per-object-skirt-min-brim | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/placeholder-minmax-results/control.3mf` | placeholder-minmax-results | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/planar-cut/drop-two-floating.3mf` | planar-cut | equal | machine_max 6000→20000/9000 |
| `source/tests/parity/planar-cut/printable-auto-drop-two-instance.3mf` | planar-cut | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/plane-path-object-bounds/hilbert-compensation01.3mf` | plane-path-object-bounds | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/plate-custom-gcode-emission/bounds.3mf` | plate-custom-gcode-emission | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/plate-custom-gcode-emission/template-z-move.3mf` | plate-custom-gcode-emission | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/plate-custom-gcode-emission/template-z-writeback.3mf` | plate-custom-gcode-emission | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/plate-loaded-label-first-entry/x1c-same-pose.3mf` | plate-loaded-label-first-entry | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/pre-cooling-variant/distinct.3mf` | pre-cooling-variant | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/pressure-equalizer-fractional-feedrate/mk4-plate-13.3mf` | pressure-equalizer-fractional-feedrate | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/pressure-equalizer-fractional-feedrate/mk4-plate-280.3mf` | pressure-equalizer-fractional-feedrate | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/pressure-equalizer-fractional-feedrate/mk4-span-280.3mf` | pressure-equalizer-fractional-feedrate | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/print-global-brim-flow/target.3mf` | print-global-brim-flow | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/print-order-as-obj-list/seventeen-instance-as-obj-list.3mf` | print-order-as-obj-list | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/raft-layer-change-lift/mk4-tree-slim.3mf` | raft-layer-change-lift | machine-limit cap | machine_max 6000→20000/9000; mesh z float shift |
| `source/tests/parity/random-seam-precision/random-control.3mf` | random-seam-precision | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/retraction-option-values/wipe-after-default.3mf` | retraction-option-values | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/saved-extra-members/crc.3mf` | saved-extra-members | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/saved-many-plates/smaller-saved-bed.3mf` | saved-many-plates | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/saved-many-plates/touching-objects.3mf` | saved-many-plates | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/saved-nonordinary-volumes/mixed.3mf` | saved-nonordinary-volumes | machine-limit cap | machine_max 6000→20000/9000; part matrix changed; component path _3→_2; members/order _3→_2 + rels |
| `source/tests/parity/saved-part-options/part-keys.3mf` | saved-part-options | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/saved-seam-painted/seamgap.3mf` | saved-seam-painted | machine-limit cap + `M624 AgAAAAAAAAA=` → `M624 AQAAAAAAAAA=` | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/saved-settings-retained-filaments/repeated-filament.3mf` | saved-settings-retained-filaments | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/scarf-empty-flat-role/zero-gap-control.3mf` | scarf-empty-flat-role | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-gap-fill-group-key/seam20.3mf` | seam-gap-fill-group-key | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/seam-paint-aligned-back/k1-front.3mf` | seam-paint-aligned-back | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-aligned-back/k1-plain.3mf` | seam-paint-aligned-back | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-k1-split-front-state-15.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-mk4-all-state-32.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-mk4-enforcer-with-rear-state-32.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-mk4-front-state-32.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-mk4-rear-state-4.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-x1c-rear-state-4.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/aligned_back-x1c-split-front-state-15.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/nearest-k1-rear-state-4.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/nearest-x1c-front-state-17.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/nearest-x1c-front-state-3.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/random-k1-enforcer-with-rear-state-32.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/random-k1-front-state-3.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/random-k1-split-front-state-15.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-extended-palette/random-x1c-enforcer-with-rear-state-32.3mf` | seam-paint-extended-palette | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/back-k1-front.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/back-k1-plain.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/nearest-k1-rear.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/nearest-k1-side.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/nearest-mk4-front.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/nearest-mk4-side.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-nearest-rear/nearest-x1c-rear.3mf` | seam-paint-nearest-rear | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-random/k1-both.3mf` | seam-paint-random | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-random/k1-rear.3mf` | seam-paint-random | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/seam-paint-volumes/k1-hole-painted.3mf` | seam-paint-volumes | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/seam-paint-volumes/mk4-hole-plain.3mf` | seam-paint-volumes | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/seam-paint-volumes/mk4-residual-plain.3mf` | seam-paint-volumes | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/seam-paint-volumes/mk4-stack-painted.3mf` | seam-paint-volumes | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/semm-ramming/R1.3mf` | semm-ramming | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/sequential-clearance-skewed/witness.3mf` | sequential-clearance-skewed | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/shared-mesh-centering/same-path-repeat.3mf` | shared-mesh-centering | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/shared-mesh-components.3mf` | parity-top | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); part matrix changed; duplicate OrcaSlicer metadata |
| `source/tests/parity/simple-rotation-list/space-list.3mf` | simple-rotation-list | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/simple-rotation-list/tab-list.3mf` | simple-rotation-list | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/skirt-support-speed-state/target.3mf` | skirt-support-speed-state | machine-limit cap | machine_max 6000→20000/9000; members/order _3→_2 + rels |
| `source/tests/parity/spiral-vase-witness/stacked-regions.3mf` | spiral-vase-witness | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/split-painting/meta-part-parts-native.3mf` | split-painting | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/start-template-filament/file-legacy.3mf` | start-template-filament | equal | machine_max 6000→20000/9000 |
| `source/tests/parity/support-interface-top-layers-base-connect/control.3mf` | support-interface-top-layers-base-connect | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/support-interface-top-layers-base-connect/top4.3mf` | support-interface-top-layers-base-connect | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/support-ironing-raft-offset/raft-two-layers.3mf` | support-ironing-raft-offset | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/template-rng/flashforge-04.3mf` | template-rng | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/template-rng/flashforge-06.3mf` | template-rng | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/template-ternary/dead-branch.3mf` | template-ternary | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/three-mf-geometry-import/bambu-boundary-empty.3mf` | three-mf-geometry-import | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/three-mf-geometry-import/bambu-malformed-project-config.3mf` | three-mf-geometry-import | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/three-mf-geometry-import/old-untagged-orca-absent.3mf` | three-mf-geometry-import | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/three-mf-geometry-import/other-absent.3mf` | three-mf-geometry-import | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/three-mf-geometry-import/prusa-legacy-print-config.3mf` | three-mf-geometry-import | machine-limit cap | machine_max 6000→20000/9000; thumbnails comma space; enable_prime_tower 1→0 (+different_settings); plate model_instance added; duplicate OrcaSlicer metadata |
| `source/tests/parity/tree-raft-without-support/mk4-3.3mf` | tree-raft-without-support | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/turning-bridge-boundary-sampling/mk4-octagram.3mf` | turning-bridge-boundary-sampling | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-cross-head-precool-cap/h2c-precool-200.3mf` | type1-cross-head-precool-cap | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-generated-footprint/explicit-west-low.3mf` | type1-generated-footprint | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-incoming-category-purge-gap/h2d-300.3mf` | type1-incoming-category-purge-gap | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-nozzle-change-markers/tower-off.3mf` | type1-nozzle-change-markers | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-parked-retraction/h2c-cross-literal.3mf` | type1-parked-retraction | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/type1-same-head-skip-points/h2c-cross-head-skip-off.3mf` | type1-same-head-skip-points | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/unclear-travel-lift-cancellation/unclear-after-lift.3mf` | unclear-travel-lift-cancellation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/allow-mix-temp/invalid-range.3mf` | validation | equal | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/arachne-open-wall-order/C0-neck0.25-r0.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/bbl-object-boundary.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/bbl-old-wrapping/old.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000; duplicate OrcaSlicer metadata |
| `source/tests/parity/validation/brim_support_and_painted_ears/painted-efc-control.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/cli-exit/custom-gcode/mk4-pause-vars.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/exclude-outline-jitter.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/load-settings-3mf/input.3mf` | validation | both export refused rc=237 | no `a.3mf` (export refused) |
| `source/tests/parity/validation/multi-filament-bridge-anchor-narrowed.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/validation/skirt_wipe_tower_flush/skirt-flush-objects.3mf` | validation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/vg1-export-arc-cache-no-virtual-control/target.3mf` | vg1-export-arc-cache-no-virtual-control | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/window-export/mirrored-turned.3mf` | window-export | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/window-export/name-refused.3mf` | window-export | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/window-export/rotated.3mf` | window-export | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/wipe-inward/disabled-control.3mf` | wipe-inward | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/wipe-retraction-epsilon/before-50.3mf` | wipe-retraction-epsilon | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/xl-curl-segmentation/mini-control.3mf` | xl-curl-segmentation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/z-offset-extrusion-end/mk4-saved.3mf` | z-offset-extrusion-end | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/zaa-honeycomb-direction/flag-false.3mf` | zaa-honeycomb-direction | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/zaa-locked-zag-direction/flag-false.3mf` | zaa-locked-zag-direction | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/zaa-locked-zag-direction/flag-true.3mf` | zaa-locked-zag-direction | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/zaa-modifier-ironing-admission/no-replacement.3mf` | zaa-modifier-ironing-admission | machine-limit cap | machine_max 6000→20000/9000; part matrix changed |
| `source/tests/parity/zero-area-orientation/fuzzy-none-control.3mf` | zero-area-orientation | machine-limit cap | machine_max 6000→20000/9000 |
| `source/tests/parity/zero-extrusion-comment/control.3mf` | zero-extrusion-comment | machine-limit cap | machine_max 6000→20000/9000 |

Equal files: **0** (all 266 rows differ in at least one check; the nine rows with equal a/b are listed above).

Evidence: `~/ares-evidence/w43/todo821/` (`manifest.json`, `corpus/`, `results.jsonl`, `diffs/`; `roundtrip/manifest2.json`, `roundtrip/corpus2/`, `roundtrip/results.jsonl`, `roundtrip/diffs/`). Harness: `tools/import-sweep/run_sweep.py`, `tools/import-sweep/roundtrip.py`; generator: `tools/import-sweep/gen_corpus.py` (seeds 20270101, 20270102).
