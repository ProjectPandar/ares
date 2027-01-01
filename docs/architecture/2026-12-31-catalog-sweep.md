# Catalog sweep: every shipped printer through the catalog route

Date: 2026-12-31, on release 0.1.121.

## Harness A: command line against command line

All 1248 instantiated printer presets of all 72 vendors, each with a fixed-seed
process and 2-4 compatible filaments, a 10 mm cube placed on the bed centre and
a plate type allowed by the first filament. Both programs receive the same
`--datadir`, `--load-settings`, `--load-filaments`, `--arrange 0`, `--slice 0`,
`--outputdir`, `--curr-bed-type` and cube. The reference is the seeded v2.5.5
binary (`ORCA_REPLAY_SEED=0`), CPU slots 0-3, no display/library environment.
Comparison is exit code, stdout, stderr, output files and `00000.log`; G-code
ignores only the generator line and the vendor date.

### Round 1 (seed 20280108)

| result | rows |
| --- | ---: |
| identical | 1138 |
| refused by both with identical text and exit code | 93 |
| different | 17 |
| timeout | 0 |

The 17 remaining differences are two causes:

| cause | rows | smallest case | native vs Ares | source |
| --- | ---: | --- | --- | --- |
| inherited parent variant vector truncated in the window and command-line chains | 16 | Namma ANA 600X 1.0 nozzle - MIRROR MODE, 0.40mm Standard, Bambu PLA Impact @System | `; hotend_cooling_rate = 2,2` vs `2`, `; hotend_heating_rate = 2,2` vs `2` | `PresetBundle.cpp:8108-8290` (`resolve_vendor_preset`: `extend_default_config_length` :8183, `Preset::normalize` :8200), `Preset.cpp:535-552`, `PrintConfig.cpp:10279-10309` |
| `nozzle_volume: ["nil","0"]` reaches `get_min_flush_volumes` cast | 1 | Goofoo Velo+ Tool 0.4, 0.20mm Standard @Goofoo Velo+, Valment PLA-CF @System, Valment PLA @System, DREMC PET-CF @System | matrix native `0,-6.44245e+08,...` vs Ares `0,119,119,50,...` | `Plater.cpp:1261`, `PresetBundle.cpp:8108-8290`, `PrintConfig.cpp` `nozzle_volume` |

Goofoo is the original's processor-dependent cast of NaN: replacing only the
first `"nil"` in the vendor copy's `nozzle_volume` with `"0"` makes the original
produce Ares' exact matrix (`0,119,119,50,0,18,50,18,0,0,395,395,166,0,60,166,60,0`).
Ares already takes 0 (`options/flush_matrix/calculation.rs:191`) and is not
changed.

### Earlier corrections (groups 1-4, 8-11 of the window-vs-CLI run)

Those were harness artifacts or are fixed in 0.1.121: `from: "System"` in
vendor bundles is system-scoped (`PresetBundle.cpp:614-688`, `8200`,
`Preset.cpp:772-782`), the command line only rejects that spelling for a
path-given file (`OrcaSlicer.cpp:2262-2268`), and a preset outside the data
folder is refused even when its `from` is `User` (`OrcaSlicer.cpp:2146-2158`,
`PresetBundle.cpp:790-815`).

### Repairs and tests

- Vendor presets on the command line: `admit_document` (`catalog/store.rs`) admits a preset of the
  data folder's vendor bundle whatever its `from` says; the same `User` file outside the data folder
  is refused (`OrcaSlicer.cpp:2156-2200`). Such a preset has no parent name in its config
  (`PresetBundle.cpp:8769`, `load_inherits_to_config = false`). A printer marked `User` therefore
  gets an empty system name (`OrcaSlicer.cpp:2339`), and an empty name fits every process
  (`Preset.cpp:948`).
- One vendor chain (`catalog/vendor_chain.rs`) for resolved fields, the command line, the system
  collection load, window composition and refresh: each installed level is extended and normalized
  before its children see it.
- Tests: `load_settings_cli/vendor_bundle_from.rs` (own process, a process of another vendor, a file
  outside the data folder), `load_settings_cli/vendor_variant_chain.rs`, and for the window
  composition `crates/ares-core/tests/vendor_variant_chain.rs`.

### Measurement (complete catalog: 74 vendor manifests, 22138381 bytes)

Three runs each, same machine, `taskset -c 0-3`, nice 10. Complete catalog load
and first window selection (`Bambu Lab X1 Carbon 0.4 nozzle`, `0.20mm Standard
@BBL X1C`, `Bambu PLA Basic @BBL X1C`, cube10):

| state | load ms (3 runs) | first selection ms (3 runs) |
| --- | --- | --- |
| before the per-level chain | 5088.46, 5092.88, 5095.15 | 8.82, 8.96, 8.88 |
| after the per-level chain | 5122.20, 5631.90, 5932.91 | 9.02, 10.46, 9.67 |

## Harness A rerun (seed 20280109)

Selection list `round1/selection_subset_20280109.log`: the 16 Namma rows, the
four `User`-from printers (Creality Sermoon V1, Eryone Thinker X400, Kingroon
KP3S 3.0, Phrozen Arco), one SeeMeCNC RostockMAX v4 and Goofoo Velo+ Tool, plus
100 other rows chosen by seed 20280109. Result: 122 rows, 115 identical, 6
refused by both, 1 different (Goofoo, the original's UB matrix above), 0
timeouts. All 20 Namma rows in the selection are identical; the four User-from
printers are identical; SeeMeCNC is refused 251/251; Goofoo remains the
documented original-UB row.

## Harness B: window composition settings against the original window probe

The reference is the original's window code through the `preset-select` probe
(`ARES_ORCA_PRESET_SELECT_BIN`, request shape from `web/e2e/presetSelectOracle.ts`,
answer `full_fff_config`), one probe process per printer with seed 20280108.
The Ares side is the uncommitted trial program `window_compare.rs`: it builds
the 10 mm cube project with `PlaterSession`, installs the same printer, takes
the process and filaments in page order through `PresetCatalogHandle` and
`GuiProfileSliceRequest`/`apply_config_change`/`save_project_with_profiles`, and
reads `Metadata/project_settings.config`. Each of the 1248 instantiated printer
presets is run twice: case (i) chooses the printer only (auto-picked process and
every filament slot), case (ii) chooses the printer plus a process and 2-4
round-1 filaments. Keys are compared as JSON values, ignoring only values
containing a date or program name (`change_filament_gcode`, `filament_notes`,
`machine_start_gcode`, `machine_end_gcode`) and `wipe_tower_x`/`wipe_tower_y`,
with the page normalizations for `extruder_ams_count`, `nozzle_volume_type`,
`curr_bed_type` and empty `plugins`. The sweep ran on CPUs 0-3, nice 10;
`filament_dev_*` is ignored until W1's branch, and the counts below are case
(i) over all 1248.

| case (i), 1248 rows | equal | different | apply errors |
| --- | ---: | ---: | ---: |
| before, ignoring `filament_dev_*` | 1100 | 143 | 5 |
| after, ignoring `filament_dev_*` | 1243 | 5 | 0 |
| before, all keys | 947 | 296 | 5 |
| after, all keys | 1036 | 212 | 0 |

The original 2496-case run (both cases) had 947 equal, 1543 different and 6
apply errors; case (ii) was not rerun after these repairs.

| cause | case (i) before | after | source |
| --- | ---: | ---: | --- |
| `filament_dev_value_count` absent from the saved config | 208 | ignored (W1) | `PresetBundle.cpp:6076`, `PresetBundle.cpp:132-147` |
| default process collection order | 97 | 0 (2 rows only against the trimmed reference) | `PresetBundle.cpp:8384-8390`, `Preset.hpp:1036-1044`, `PresetBundle.cpp:9136-9200` |
| generic-first filament tie | 15 | 0 | `Preset.hpp:1021-1033`, `PresetBundle.cpp:9136-9200` |
| Pragostroj second slot | 3 | 0 (3 rows only against the trimmed reference) | `PresetBundle.cpp:8660-8673` |
| no compatible installed filament: `Default Filament` fallback | 5 apply errors | 0 | `PresetBundle.cpp:393`, `Preset.cpp:3985-4010`, `PresetBundle.cpp:8769`, `Preset.cpp:929-935`, `PresetBundle.cpp:4174-4181` |
| nozzle statistics volume type (`High Flow#1`) | 14 | 0 | `MultiNozzleSync.cpp:286-304`, `Tab.cpp:6512-6520` |
| comma-string `nozzle_diameter` on Creality Sermoon D3 Pro | 1 | 0 | `PresetBundle.cpp:5701-5713`, `PresetBundle.cpp:5718-5723`, `Preset.cpp:535-552`, `Config.cpp:1030-1060` |
| missing saved printer selection in the harness | 16 | 0 | `Preset.cpp:4686-4699`, `PresetBundle.cpp:4174-4181` |

The five remaining different rows (Prusa CORE One L 0.8 and CORE One L HF 0.8,
Pragostroj KINARB 2HB 0.5/0.8/1.6) differ only against the earlier probe's
trimmed data directory; the full vendor probe confirms printer, process and
filament names equal for all five. Repairs: sorted selectable collections and
expression defaults (`1d4bc4dc98`), system-printer visibility and library PLA
fallback (`498aaa5c3f`), comma-separated float vectors (`d73f7a0762`), nozzle
stats seed (`5cf3f25438`); tests in `catalog_default_selection.rs` and
`plater_nozzle_count_bounds.rs`.

## Harness C: projects composed by Ares' window, sliced by both

The same 1248 selections of seed 20280108. For each selection the Ares window
route loads the 10 mm cube at the bed centre, composes with
`GuiProfileSliceRequest` (`machine`, `process`, `filaments`, `curr_bed_type`
override) and saves a project 3MF with `save_project_with_profiles`; the saved
project is then sliced by both the seeded v2.5.5 original and the Ares CLI with
`--slice 0 --outputdir out project.3mf`. All 1248 projects saved; comparison is
exit code, stdout, stderr, output files and `00000.log` with the usual
normalization.

| result | rows |
| --- | ---: |
| identical | 1211 |
| refused by both with same exit code and message | 37 |
| different | 0 |
| timeout / save error | 0 |

Of the 37 refusals, 33 are identical in every output including the log; 4 are
Prusa MK3S rows (`0.8`, `0.6`, `0.4`, `0.25` nozzle) where the original writes
`normative_check: postprocess not supported, array size 1`
(`OrcaSlicer.cpp:1849-1851`) to `00000.log` before exiting 237, while Ares
exits 237 with the same stdout, stderr and `result.json` and leaves that one
line out of the log. No G-code or result difference remains.

Window observations: the Goofoo Velo+ Tool row is identical through the window
route (the saved project carries Ares' computed flush matrix, no NaN cast);
SeeMeCNC RostockMAX v4 (uppercase `System` in the bundle) slices identically;
all four `User`-from printers and all Namma rows are identical.

Trial program: `~/ares-evidence/w43/todo800-catalog/window_compare.rs`.
