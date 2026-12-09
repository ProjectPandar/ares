# Publish sliced STL projects and loose G-code in the output directory

## Upstream behavior

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `src/libslic3r/PrintConfig.cpp:12734–12739,12780–12785,13147–13151` declares `--export-3mf`, `--slice`, and `--outputdir`. `src/libslic3r/Config.cpp:1865–1869` records first occurrences and `src/OrcaSlicer.cpp:8222–8226` preserves their order in the action list. The export action records the destination (`OrcaSlicer.cpp:6423–6425`); the slice action selects plates and exports their G-code (`:6441–6446,7180–7194`). With an explicit output directory, the completed plate's G-code is `plate_1.gcode` in that directory. Without one, the path is temporary.

After the action loop, `PartPlateList::store_to_3mf_structure` collects the completed plate (`OrcaSlicer.cpp:7340–7345`). `CLI::run` prefixes the supplied archive name with the output directory (`:7369–7371`) and calls `CLI::export_project` (`:8081–8086`). The existing export boundary is `store_bbs_3mf` (`:8383–8414`); the exporter includes the plate's generated G-code and checksum (`src/libslic3r/Format/bbs_3mf.cpp:9005–9025,9723–9732`). This is why either argument order publishes the archive and the same G-code under `--outputdir`.

The common success path after archive publication passes `plate_to_slice` to `record_exit_reson` (`OrcaSlicer.cpp:8132,8135`). The slice action takes that value directly from `--slice` (`:6443`), and `record_exit_reson` writes it to `result.json::plate_index` (`:535–552`). The output directory does not change the selector. `--slice 0` therefore reports `plate_index: 0` with `sliced_plates[0].id: 1` even when only the archive is published.

## Scope and Rust destination

- Admit the combined actions with one positional STL, explicit loaded machine/process and filament presets, `--slice 0`, an existing `--outputdir`, and an archive basename. Preserve both export/slice argument orders. Recover the loose G-code from the same completed plate passed to `ares_core::export_sliced_3mf`, write it before publishing the archive, and write the Linux success report after both. Do not slice again, reopen the archive to obtain G-code, or introduce another writer for archive members.
- `crates/ares-cli/src/export_3mf.rs::run_direct` owns admission, the archive destination and filesystem publication. Its single-STL export path already calls `slice_stl_with_load_settings_for_export` and the core archive writer. Reuse that path and the existing path resolution. Supply the slice selector to the existing `result_json::Success` call for sliced STL exports, independently of the completed plate's ID. Apply that correction with or without `--outputdir`; leave saved-project reports unchanged.
- Defer combined publication for saved projects, multiple inputs, other selectors, implicit directory creation and archive variants such as statistics or minimum saves. Preserve existing failure mappings; other publication failure sequencing is outside this slice.

## Public CLI verification

Use the same synthetic closed STL, flattened presets, and argv for both engines. Run against the pinned official and seeded references. For `--export-3mf export.3mf --slice 0 --outputdir out` and `--slice 0 --export-3mf export.3mf --outputdir out`, compare exit status, output inventory, the full archive through the existing sliced-archive comparator, all loose G-code through the existing normalization, and the complete Linux report through the existing elapsed-time normalization. Assert that each archive embeds the same G-code as the corresponding loose file.

Also compare plain `--slice 0 --outputdir out` as the omission control and a matching explicit scale slice. Use `--slice 0 --export-3mf export.3mf` without `--outputdir` to compare the archive and full report (selector 0 and completed plate ID 1) and verify there is no loose G-code. Retain the existing `--slice 1` archive/report control.
