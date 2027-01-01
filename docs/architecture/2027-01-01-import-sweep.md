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

## Round trip

Date: 2027-01-01. Corpus: 250 3MF files of `tests/parity` (2,504 files, random order seed 20270102, first 250); `web/e2e/fixtures` has no 3MF files on this branch (directory absent). Original binary: 2.5.5 oracle CLI; Ares: `target/release/ares`. Each pair ran in its own empty folder under `C:\\...\\fs\\tmp` and was deleted after comparison. Script and per-row output: `~/ares-evidence/w43/todo821/roundtrip_export.py`, `~/ares-evidence/w43/todo821/roundtrip_export/{manifest.json,results.jsonl}`.

Commands per file: original `--export-3mf out.3mf <input>` and Ares `--export-3mf out.3mf <input>`; then Ares `--export-3mf out2.3mf out.3mf` on Ares first output (fixed point). Both exports are compared member by member: all `3D/*.model`, `Metadata/model_settings.config`, `Metadata/project_settings.config`, `layer_heights_profile.txt`, `custom_gcode_per_layer.xml`, `cut_information.xml`, `filament_sequence.json`, `brim_ear_points.txt`, `layer_config_ranges.xml`, `slice_info.config`, `plate_N.json`, `.rels`, `.md5`, and other auxiliaries.

Normalization: ignored only dates (`CreationDate`/`ModificationDate`, ISO date strings), UUIDs (`p:UUID`), thumbnails (archive image members matching plate/top/pick/thumbnail names, `Thumbnail_Middle`/`Thumbnail_Small` metadata, `project_settings.config` `thumbnails` key) and the `Application` metadata version. Also ignored: zip container timestamps/member order, XML formatting/attribute order, JSON formatting/key order, and `model_settings.config` `<object>` block order (the original writes pointer-keyed map order, which flips with heap layout/cwd path length; observed `stock-flat-on.3mf` as 4,2 and 2,4 in two runs). `<assemble_item>` order is **not** ignored and is reported below.

### Result

**250 files: 161 equal, 85 different, 4 refused by the original** (invalid input; skipped). First export Ares vs original: 240 equal, 6 different, 4 refused. Fixed point (Ares first vs Ares second): 166 equal, 80 different. Of the 85 differing files, 5 differ only in the first export, 79 only in the fixed point, and 1 in both.

| cause | check | files | smallest file (bytes) | exact difference | upstream line | core place | what the user would lose |
| --- | --- | ---: | --- | --- | --- | --- | --- |
| plate `filament_maps` omitted | first export | 2 | `tests/parity/infill-corner-tolerance/witness.3mf` (30020) | original `<plate>` has `<metadata key="filament_maps" value="1"/>`; Ares omits it (`</plate>` directly) | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8526-8534` writes the plate `filament_map` option even when the plate metadata lacks the key | `crates/ares-core/src/project/export/xml/plates.rs:171-179` (`plate_maps` only if metadata has the key; plain path passes `plate_maps: None` at `:92`), `saved_presets/plates.rs:8-25` | plate filament map list is missing on reload; consumers fall back to the default map instead of the saved `[1]` map |
| `assemble_item` order | first export | 4 | `tests/parity/filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_left_object.3mf` (55559) | same `assemble_item` items/transforms but order differs (e.g. first `object_id="4"` vs `"2"`); original pointer-keyed map order varies with heap layout | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:6227` (`std::map<ModelObject const*, ObjectData>`) and `:8637-8645` iterate the pointer-keyed map | `crates/ares-core/src/project/export/xml.rs:202-215` writes object-id order | nothing: order only; the original itself changes order between runs, already closed as no rule |
| part matrix composed twice | fixed point | 60 | `tests/parity/seam-paint-volumes/k1-residual-modifier.3mf` (9697) | first matrix `... z 3 ...` -> second `... z 6 ...`; translations double (`10 10 5` -> `20 20 10`), scales square (`0.4` -> `0.16`), mirror/rotation changes (`I` -> `0 -1 0 0 -1 0 ...`) | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8371-8380` writes `matrix = volume->get_matrix() * volume->source.transform.get_matrix()`; `:5370,:5581` load the saved matrix into `source.transform` | `crates/ares-core/src/project/export/geometry/saved_part.rs:91` (`native_transform(volume.transform()).then(volume.source_transform())`), `project/export/xml.rs:150-153` | parts move, scale, or rotate on a second save; geometry position and scale are corrupted |
| member name `_3` -> `_2` | fixed point | 13 | `tests/parity/no-move-z-lift/kobra3-by-object-zero-hop.3mf` (10203) | zip member `3D/Objects/cube10-b.stl_3.model` -> `_2.model` (one `cut-prism.stl_4.model` -> `_2.model`), `3D/_rels/3dmodel.model.rels` target follows; content equal | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7363-7371` names split-model files from `get_object_backup_id` (`backup_id`) | `crates/ares-core/src/project/export/mesh_resources.rs:304` (`3D/Objects/{}_{backup_id}.model`), `project/export/saved_assets/unsliced.rs:75-78` | object mesh filenames and relationships change on re-save; archives/external references are unstable even though geometry is unchanged |
| duplicate `OrcaSlicer` metadata | fixed point | 2 | `tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf` (967) | second `<metadata name="OrcaSlicer">2.5.5</metadata>` line after `Application`; line 14 `Origin` -> `OrcaSlicer` | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7310-7323` writes a fresh `OrcaSlicer` tag after `Application` while the loaded metadata map still has the old tag | `crates/ares-core/src/project/export/xml/metadata.rs:70-86` inserts the fresh tag without removing the loaded `OrcaSlicer` entry | duplicate version metadata on re-save; readers see two OrcaSlicer tags and version metadata is ambiguous |
| plate `model_instance` added | fixed point | 3 | `tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf` (967) | `<plate>` gains `<model_instance><metadata key="object_id" value="2"/><metadata key="instance_id" value="0"/><metadata key="identify_id" value="8"/></model_instance>`; line 24 `</plate>` vs `<model_instance>` | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8589-8622` writes plate instances only when `instance_size > 0` | `crates/ares-core/src/project/export/xml/plates.rs:90-115` passes `instances: &[]` for an input without saved plates; `saved_presets/plates.rs::assign_geometric` fills them on reload | first save has no plate membership or identify ids; consumers see an empty plate until the file is saved again |
| filament variant columns shrink | fixed point | 2 | `tests/parity/type1-zero-area-flat-ironing/stock-flat-on.3mf` (16036) | `filament_self_index`/`filament_extruder_variant` 5 -> 4 (and 32 -> 24 in `mixed-short-matrix.3mf`), 28/39 per-variant keys shrink (`activate_air_filtration` 5 -> 4 values) | `OrcaSlicer/src/libslic3r/PresetBundle.cpp:6549-6590` validates/remaps variant columns; `OrcaSlicer.cpp:3534-3560,3836-3847` refresh/regenerate groups and size `filament_self_index` to the variant list | `crates/ares-core/src/profiles/project_refresh/filament.rs:35-119`, `profiles/project_selection/self_index.rs` (ARD-0146) | trailing filament variant columns and their per-variant overrides are dropped on re-save |
| `filament_ids` `[]` -> `[""]` | fixed point | 1 | `tests/parity/validation/print-volume-circle-sparse-no-brim-input-read-failure.3mf` (3078) | `/filament_ids`: empty list becomes `[""]` | `OrcaSlicer/src/OrcaSlicer.cpp:3616-3622` creates `[""]` when the option is absent (`Config.hpp:687-717`) | `crates/ares-core/src/profiles/project_refresh/filament.rs:119-139` | first filament slot gains an empty id entry instead of remaining absent; this one differs from the original re-save in the spot check |
| defaults/variant option completion | fixed point | 1 | `tests/parity/saved-extra-members/second_options.3mf` (11246) | 26 `project_settings.config` changes: 17 absent defaults added (`bbl_use_printhost`, `default_bed_type`, `default_nozzle_volume_type`, `deretract_speed_extruder_change`, `extruder_variant_list`, `flashforge_serial_number`, `group_algo_with_time`, `host_type`, `ironing_expansion`, `pellet_modded_printer`, `plugins`, `printer_agent`, `printer_plugin_config_overrides`, `printhost_authorization_type`, `printhost_ssl_ignore_revoke`, `thumbnails_format`, `upward_compatible_machine`), `filament_is_mixed` etc. 1 -> 2 values, `different_settings_to_system`/`inherits_group` 2 -> 4 | `OrcaSlicer/src/OrcaSlicer.cpp:4250-4259` completes FullPrintConfig defaults and re-lays variant options; `PrintConfig.cpp:11431-11457` `normalize_filament_values_to_variants` | `crates/ares-core/src/project/raw_settings/filament_variants.rs:61-88` (`complete_filament_variant_defaults`), `project/domain/profile_input.rs:30-70` (`resize_mixed_filament_metadata`) | sparse project settings are rewritten with extra default keys and expanded mixed-filament vectors on re-save |
| mesh centering float drift | fixed point | 1 | `tests/parity/normal-raft-interface-arcs/x1c-disabled.3mf` (12742) | item transform z `0.600000024` -> `0.600000143`; all mesh vertices z shift by ~1e-7 (`-0.599999905` -> `-0.600000024`) | `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8371-8380` matrix/center roundtrip | `crates/ares-core/src/project/export/geometry/saved_part.rs:91`, `project/export/xml.rs:150-153` | object drifts by about 1e-7 mm in z on re-save; exact coordinates are not stable |

Overlaps: `second_options.3mf` has matrix + duplicate OrcaSlicer + defaults completion; `bambu-boundary-absent.3mf` has duplicate OrcaSlicer + model_instance; `mixed-short-matrix.3mf` has assemble_item order + variant shrink. All other cause rows are disjoint. Fixed-point spot checks with original re-save matched the matrix, duplicate, variant-shrink and defaults-completion results, except `filament_ids` noted above.

### Different files (85)

| file | bytes | causes |
| --- | ---: | --- |
| `tests/parity/adaptive-octree-spacing/density.3mf` | 16596 | part matrix composed twice |
| `tests/parity/aligned-back-visibility-order/scarf-aligned-back.3mf` | 11288 | part matrix composed twice |
| `tests/parity/arachne-fuzzy-f2/none-external.3mf` | 10426 | part matrix composed twice |
| `tests/parity/arachne-fuzzy-f2/open-width-crossing.3mf` | 10814 | part matrix composed twice |
| `tests/parity/belt-placement/independent-parts-first.3mf` | 11802 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-multipart-64-slots-slot64.3mf` | 13254 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot2.3mf` | 11190 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-multipart-four-slots-slot4.3mf` | 11190 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-negative-volume.3mf` | 10759 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-three-part-copies-along-belt-two-slots-slot2.3mf` | 11169 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-two-negative-volumes.3mf` | 11383 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-one-slot.3mf` | 10758 | part matrix composed twice |
| `tests/parity/belt-placement/ir3-v2-two-part-copies-lateral-two-slots-slot2.3mf` | 11128 | part matrix composed twice |
| `tests/parity/belt-placement/two-part-petg.3mf` | 11793 | part matrix composed twice |
| `tests/parity/brim-flow-ratio-state/target.3mf` | 35887 | member name _3->_2 |
| `tests/parity/brim-physical-layer/outer-inner-outer.3mf` | 10661 | part matrix composed twice |
| `tests/parity/brim-plate-islands/none-near-wide.3mf` | 10374 | part matrix composed twice |
| `tests/parity/by-object-filament-header/ordinary-by-object-no-tower.3mf` | 10610 | part matrix composed twice |
| `tests/parity/byobject-transition-comments/comments-off.3mf` | 10318 | part matrix composed twice |
| `tests/parity/byobject-transition-lift-gate/gate-open.3mf` | 10319 | part matrix composed twice |
| `tests/parity/combined-contact-components/far-combined.3mf` | 35837 | member name _3->_2 |
| `tests/parity/crosshatch-ordering/control.3mf` | 10224 | member name _3->_2 |
| `tests/parity/crosshatch-ordering/target-byobject.3mf` | 10227 | member name _3->_2 |
| `tests/parity/crosshatch-ordering/target-rotinst.3mf` | 10232 | member name _3->_2 |
| `tests/parity/crosshatch-ordering/target.3mf` | 10227 | member name _3->_2 |
| `tests/parity/export-3mf-option-matrix/two-offcentre-saved.3mf` | 10218 | member name _3->_2 |
| `tests/parity/fan-speedup-sign/target.3mf` | 16080 | part matrix composed twice |
| `tests/parity/filament-group-flush-geometry/x2d_pla_auto_map_first_head_area_excludes_left_object.3mf` | 55559 | assemble_item order |
| `tests/parity/filament-group-flush-mechanisms/x2d_pla_short_objects_descending_prior_state.3mf` | 55604 | assemble_item order |
| `tests/parity/fill-group-flow-ratio-key/global-ratio11.3mf` | 10777 | part matrix composed twice |
| `tests/parity/imex-plate-routing/replay-head-colour.3mf` | 10670 | member name _3->_2 |
| `tests/parity/infill-corner-tolerance/witness.3mf` | 30020 | plate filament_maps omitted |
| `tests/parity/interlocking-base/two-extruder-beam1.3mf` | 41312 | part matrix composed twice |
| `tests/parity/interlocking-thin-gap/thin-auto-gap-beam1.3mf` | 12848 | part matrix composed twice |
| `tests/parity/inward-displacement/orthogonal-grid-beam1.3mf` | 12036 | part matrix composed twice |
| `tests/parity/max-travel-detour/detour-3parts.3mf` | 10892 | part matrix composed twice |
| `tests/parity/mixed-filament-runtime/parts-seq-control.3mf` | 16354 | part matrix composed twice |
| `tests/parity/modifier-feature-filament/inner_wall.3mf` | 16636 | part matrix composed twice |
| `tests/parity/modifier-feature-filament/internal_solid.3mf` | 16637 | part matrix composed twice |
| `tests/parity/modifier-top-shell/arachne-one.3mf` | 15876 | part matrix composed twice |
| `tests/parity/modifier-top-shell/classic-equal.3mf` | 15876 | part matrix composed twice |
| `tests/parity/modifier-top-shell/classic-horizontal-four.3mf` | 15874 | part matrix composed twice |
| `tests/parity/modifier-top-shell/classic-horizontal-none.3mf` | 15858 | part matrix composed twice |
| `tests/parity/modifier-top-shell/classic-none.3mf` | 15861 | part matrix composed twice |
| `tests/parity/no-move-z-lift/kobra3-by-object-zero-hop.3mf` | 10203 | member name _3->_2 |
| `tests/parity/normal-raft-interface-arcs/x1c-disabled.3mf` | 12742 | mesh centering float drift |
| `tests/parity/nozzle-reader-clearance/mixed-short-matrix.3mf` | 55649 | assemble_item order; filament variant columns shrink |
| `tests/parity/nozzle-reader-clearance/two.3mf` | 55584 | assemble_item order |
| `tests/parity/ordered-brim-owner/middle-uncombined.3mf` | 35836 | member name _3->_2 |
| `tests/parity/pa-variant/static-enable.3mf` | 10826 | part matrix composed twice |
| `tests/parity/painted-beam/painted-split-beam-on.3mf` | 10694 | part matrix composed twice |
| `tests/parity/per-object-draft-compositions/far-minimum-single.3mf` | 10323 | part matrix composed twice |
| `tests/parity/per-object-draft-compositions/near-brim-all.3mf` | 10326 | part matrix composed twice |
| `tests/parity/per-object-draft-compositions/near-minimum-all.3mf` | 10323 | part matrix composed twice |
| `tests/parity/per-object-draft-shield/transitive-disabled.3mf` | 10356 | part matrix composed twice |
| `tests/parity/per-object-draft-triple/far-all-no-brim-3.3mf` | 10350 | part matrix composed twice |
| `tests/parity/per-object-draft-triple/far-single-no-brim-3.3mf` | 10350 | part matrix composed twice |
| `tests/parity/per-object-skirt-brim/near-control.3mf` | 10320 | part matrix composed twice |
| `tests/parity/per-object-skirt-min-brim/far-0.3mf` | 10323 | part matrix composed twice |
| `tests/parity/per-object-skirt/overlap.3mf` | 10196 | part matrix composed twice |
| `tests/parity/perobject-multi-copy-skirt/control.3mf` | 10336 | part matrix composed twice |
| `tests/parity/placeholder-max-print-z/compound.3mf` | 11038 | part matrix composed twice |
| `tests/parity/planar-cut/assemble-deleted-id.3mf` | 15984 | member name _3->_2 |
| `tests/parity/remaining-filament-variants/mixed.3mf` | 10827 | part matrix composed twice |
| `tests/parity/saved-extra-members/second_options.3mf` | 11246 | part matrix composed twice; defaults/variant completion; duplicate OrcaSlicer metadata |
| `tests/parity/saved-multipart-affine-instances/rotated-duplicate.3mf` | 10681 | part matrix composed twice |
| `tests/parity/saved-multipart-affine-instances/scaled.3mf` | 10639 | part matrix composed twice |
| `tests/parity/saved-part-options/nil.3mf` | 10269 | member name _3->_2 |
| `tests/parity/saved-precise-seam-volumes/center.3mf` | 11246 | part matrix composed twice |
| `tests/parity/saved-precise-seam-volumes/neutral-nearest.3mf` | 11533 | part matrix composed twice |
| `tests/parity/seam-paint-volumes/k1-residual-modifier.3mf` | 9697 | part matrix composed twice |
| `tests/parity/seam-paint-volumes/mk4-residual-modifier.3mf` | 10970 | part matrix composed twice |
| `tests/parity/sliced-part-source-offsets/four-independent-parts.3mf` | 9901 | part matrix composed twice |
| `tests/parity/sliced-part-source-offsets/two-independent-parts.3mf` | 9727 | part matrix composed twice |
| `tests/parity/sliced-shared-mesh/owner-reuse.3mf` | 9729 | part matrix composed twice |
| `tests/parity/split-painting/one-part-shells-parts-native.3mf` | 11292 | part matrix composed twice |
| `tests/parity/three-mf-geometry-import/bambu-boundary-absent.3mf` | 967 | plate model_instance added; duplicate OrcaSlicer metadata |
| `tests/parity/three-mf-geometry-import/tagged-orca-empty.3mf` | 1126 | plate model_instance added |
| `tests/parity/three-mf-geometry-import/tagged-orca-precedence-empty.3mf` | 1130 | plate model_instance added |
| `tests/parity/tree-hybrid-bed-expansion/witness.3mf` | 41037 | plate filament_maps omitted |
| `tests/parity/type1-zero-area-flat-ironing/stock-flat-on.3mf` | 16036 | filament variant columns shrink |
| `tests/parity/validation/kobra3-centered/0.4-outer-only-two-objects.3mf` | 10414 | member name _3->_2 |
| `tests/parity/validation/print-volume-circle-sparse-no-brim-input-read-failure.3mf` | 3078 | filament_ids [] -> [""] |
| `tests/parity/window-export/fuzzy-painted.3mf` | 13995 | part matrix composed twice |
| `tests/parity/window-export/mirrored-turned.3mf` | 13443 | part matrix composed twice |

Equal files: **161** (not listed; per-file rows are in `~/ares-evidence/w43/todo821/roundtrip_export/results.jsonl`).

### Refused by original (4, skipped)

| file | exit | reason |
| --- | ---: | --- |
| `tests/parity/clearance-admission/all-zero.3mf` | 238 | Param values in 3mf/config error: extruder_clearance_height_to_lid: invalid value 0.000000 extruder_clearance_height_to_rod: invalid value 0.000000 extruder_cle |
| `tests/parity/clearance-admission/nozzle_height-zero.3mf` | 238 | Param values in 3mf/config error: nozzle_height: invalid value 0.000000 |
| `tests/parity/hidden-gcode-flavors/c-makerware.3mf` | 238 | Param values in 3mf/config error: gcode_flavor: invalid value makerware |
| `tests/parity/validation/cli-exit/process-not-compatible.3mf` | 239 |  |

Evidence: `~/ares-evidence/w43/todo821/roundtrip_export.py`, `~/ares-evidence/w43/todo821/roundtrip_export/{manifest.json,results.jsonl}`. Temp pair folders were deleted after each comparison. Harness from step 1 remains `tools/import-sweep/{gen_corpus.py,run_sweep.py}`.
