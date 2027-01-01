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
