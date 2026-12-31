# Catalog sweep: every shipped printer through the catalog route

Date: 2026-12-31; branch `w43/todo800-catalog-sweep-1231`, merged
`origin/coord/catalog-fixes-1231` (`692e4b4d45`).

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

Those were harness artifacts or fixed by the merged branch: `from: "System"` in
vendor bundles is system-scoped (`PresetBundle.cpp:614-688`, `8200`,
`Preset.cpp:772-782`), the command line only rejects that spelling for a
path-given file (`OrcaSlicer.cpp:2262-2268`), and a preset outside the data
folder is refused even when its `from` is `User` (`OrcaSlicer.cpp:2146-2158`,
`PresetBundle.cpp:790-815`).

### Repairs and tests

- `6aec9aa273` test(core,cli): vendor bundle scope and per-level variant chain
  tests (`load_settings_cli/vendor_bundle_from.rs`,
  `load_settings_cli/vendor_variant_chain.rs`,
  `crates/ares-core/tests/vendor_bundle_from_marker.rs`).
- `4e040a1499` fix(profiles): exact `from` spellings on the command line,
  vendor bundle files classified by their record scope, CLI refusal of a
  `User` file outside the data folder.
- `716bb04738` fix(profiles): one vendor chain resolver
  (`catalog/vendor_chain.rs`) used by resolved fields, CLI binding, the
  system collection load, window composition and refresh; each installed
  level extends and normalizes before its children see it.

### Measurement (complete catalog: 74 vendor manifests, 22138381 bytes)

Three runs each, same machine, `taskset -c 0-3`, nice 10. Complete catalog load
and first window selection (`Bambu Lab X1 Carbon 0.4 nozzle`, `0.20mm Standard
@BBL X1C`, `Bambu PLA Basic @BBL X1C`, cube10):

| commit | load ms (3 runs) | first selection ms (3 runs) |
| --- | --- | --- |
| `4e040a1499` before per-level chain | 5088.46, 5092.88, 5095.15 | 8.82, 8.96, 8.88 |
| `716bb04738` after per-level chain | 5122.20, 5631.90, 5932.91 | 9.02, 10.46, 9.67 |

## Harness A rerun (seed 20280109)

Selection list `round1/selection_subset_20280109.log`: the 16 Namma rows, the
four `User`-from printers (Creality Sermoon V1, Eryone Thinker X400, Kingroon
KP3S 3.0, Phrozen Arco), one SeeMeCNC RostockMAX v4 and Goofoo Velo+ Tool, plus
100 other rows chosen by seed 20280109. Result: 122 rows, 115 identical, 6
refused by both, 1 different (Goofoo, the original's UB matrix above), 0
timeouts. All 20 Namma rows in the selection are identical; the four User-from
printers are identical; SeeMeCNC is refused 251/251; Goofoo remains the
documented original-UB row.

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
