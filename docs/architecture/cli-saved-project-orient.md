# Auto Orient on a selected saved 3MF plate

Accept `--orient 0` and `--orient 1` on `ares --slice N --outputdir DIR
PROJECT.3mf` when `N` is positive and the saved Orca/BBL project uses its
embedded presets. Omission and `0` retain the saved orientation. `1` runs
the existing CLI Auto Orient operation on the objects admitted for that
plate. It does not force arrangement.

## Native order

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Paths below are relative to `src/`.

1. `libslic3r/PrintConfig.cpp:12972–12976` declares the integer option with
   default `0`. `DynamicConfig::read_cli` records the first supplied position
   for each key and replaces its scalar value on repeats
   (`libslic3r/Config.cpp:1865–1872,1910–1917`). `OrcaSlicer.cpp:8203–8227`
   appends the supplied transform keys to `m_transforms` in argv order.
2. Loading a saved positive plate admits its objects before model actions
   (`OrcaSlicer.cpp:1757–1769`, `libslic3r/Format/bbs_3mf.cpp:2200–2222`).
   The saved load disables automatic arrangement and does not mark these
   objects for automatic orientation.
3. The loop at `OrcaSlicer.cpp:4909` **records** orientation eligibility
   without changing geometry when it reaches `orient` (`:4973–5003`):
   `0` disables, `1` enables, and other integers leave eligibility unchanged.
   In contrast, the scale and rotation branches immediately transform the
   volumes as the loop reaches them (`:5069–5083,5142–5153`). The orientation
   pass at `:5268–5288` calls `orientation::orient` on the marked objects
   after the full loop. Moving `--orient 1` earlier in argv does not make
   orientation run before scale or rotation. Scale and rotation still keep
   their relative argv order.
4. The object operation in `libslic3r/Orient.cpp:625–636` scores the current
   geometry, applies the resulting object rotation and ensures the object
   is on the bed. Plate ID validation follows (`OrcaSlicer.cpp:5291–5296`),
   then eligible packing (`:5619–5622,5814–5847,6011–6012`) and the final
   slice action (`:6441–6445,6468–6477,6522–6532`). Loading or orienting this
   saved fixture does not pack it.

## Rust destination

Admit explicit `0` and `1` on the saved route above without requiring an
export. Keep the existing eligibility checks for direct STL, exports, and
the separate `slice` subcommand. Check Orca/BBL provenance on the loaded
project before admitting the explicit request. Do not widen the saved path
for all plates, replacement or refreshed presets, other 3MF input types,
or other integer values. Exact diagnostics on those routes are deferred.

In `crates/ares-cli/src/direct_project.rs`, set
`CliProjectSliceRequest::orient` only for a saved-path explicit `1`. Use the
existing saved streaming request and `project_slice/state.rs` orientation
stage. It already runs after the [ordered scale and rotation sequence](cli-saved-project-transform-order.md)
and before optional arrangement. Do not add `orient` to the geometry mutator
sequence.

Reuse `crates/ares-core/src/plater/auto_orient/project.rs::apply_cli_orientation`,
the same operation used by the direct STL profile path. That helper prepares
the import scope and applies the Auto Orient result to each admitted object
with the existing recentering and bed behavior. Do not score or orient the
mesh in the CLI, fork the algorithm, or reopen or rewrite the archive.
Keep reporting and G-code publication unchanged. Combined-transform test
coverage is deferred; the existing phase order still applies.

## Public verification

Build a synthetic saved tetrahedron by replacing only the mesh in the
existing saved stock-control fixture, as in the Auto Orient parity tests.
Retain the embedded presets, saved transforms and plate member. Compare
Native and Ares with the same saved bytes and `--slice 1 --outputdir out`,
without other transform flags, in official and seeded lanes.

| Added option | Native layers | Max layer Z | Expected behavior |
| --- | --- | --- | --- |
| Omitted | 81 | 16.2 mm | Retains the saved orientation |
| `--orient 0` | 81 | 16.2 mm | Full normalized stream equals omission |
| `--orient 1` | 30 | 6 mm | Applies Auto Orient; first difference from omission is layer count at G-code line 3 |

Require process and report success, `plate_index: 1`, and full ordered
G-code equality within each pair with only the existing producer and
vendor timestamp normalization. Pre-change Ares omission passes; explicit
`0` and `1` exit `2` at argv requiring `--export-3mf <3MF>` and produce no
outputs. Register coverage in an existing parity child module and do not
commit Native outputs.
