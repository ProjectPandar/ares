# Force arrangement on a selected saved 3MF plate

Native reference: OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

For a single saved Orca/BBL 3MF sliced with its saved presets, support
`--arrange 1 --slice N --outputdir DIR` with `N > 0`. Arrange the requested
plate before producing its G-code. Omission and `--arrange 0` retain the
existing saved placement path. This change does not widen the flag grammar.

## Native behavior

`libslic3r/PrintConfig.cpp:12933–12938` declares `--arrange` as a `coInt`.
`OrcaSlicer.cpp:1757–1769` loads the project and starts with `need_arrange`
false. The explicit `1` sets it true (`:5051–5066`). Force runs the existing
arranger, not a translation to the bed center.

The direct `need_arrange` branch (`OrcaSlicer.cpp:5619–6072`) gets the current
plate and print sequence (`:5678–5686`). It selects printable instances on or
intersecting that plate and classifies other, locked and unprintable instances
separately (`:5814–5847`). Use the loaded bed and process configuration and the
CLI defaults: rotation off, no extrusion-calibration keep-out, and Y alignment
for i3 (`:1546,5963–5995`). Do not apply the GUI arrange popup's normalization.

`OrcaSlicer.cpp:6011–6012` calls `Slic3r::arrangement::arrange` from
`libslic3r/Arrange.hpp:230–234`. The `Points` entry in
`libslic3r/Arrange.cpp:1300–1309` dispatches on the bed shape. The typed entry
at `:1311–1337` converts movable and fixed polygons, calls `_arrange`, and
writes translation, rotation, bed index and item order back. The CLI checks
that the result belongs to the requested plate (`OrcaSlicer.cpp:6020–6034`)
and applies the placements to the loaded instances (`:6058–6064`). The output
still slices the requested plate, not a different or newly chosen plate.

## Rust destination

`crates/ares-cli/src/direct_stl.rs` routes a single saved 3MF to
`direct_project.rs` before STL placement. In `direct_project.rs`, forward only
the explicit force decision with the positive plate selection in the
saved-preset slice call. Pass it through the existing CLI saved-project seam
(`crates/ares-core/src/project_slice/streaming.rs::slice_cli_project_to_sink`).
Do not make it a profile setting or enable it on other routes.

In `crates/ares-core/src/project_slice/state.rs`, apply the force decision to
the loaded model after configuration admission and before the final plate
view and print preparation. Keep the selected import's instance identities and
plate mapping (`project/domain/import_scope.rs`). Do not reload or serialize
the 3MF, patch the emitted G-code, or use the direct-STL `Placement::Arrange`
path. The normal saved-project slice consumes the arranged instances and the
same requested plate number.

The core destination for the CLI arrangement step is
`crates/ares-core/src/plater/arrange_job/cli.rs`. Reuse the existing
`arrangement::arrange` port in `arrangement/arrange.rs` and the plater's
instance polygon and plate mapping helpers. Supply the Native CLI selection,
defaults and placement rules at that seam. Do not run the GUI arrange action
or change its defaults to fit the CLI. Do not silently slice an unchanged or
alternate plate if forced placement fails. Exact failure diagnostic and
exit-code parity are deferred.

Deferred: scale, rotate, arrange modifiers (including rotation and Y-axis
overrides), ground-face, global `--slice 0` arrangement, replacement presets,
3MF export and the separate `slice` subcommand. No profile API, GUI or WASM
behavior changes.

## Public verification

Build a synthetic 2 mm prism with the XY outline `(52,60)`, `(80,60)`,
`(80,72)`, `(72,72)`, `(72,66)`, `(52,66)`. Export it with stock Snapmaker U1
machine, process and filament presets, then restore the input build pose
while retaining valid saved plate membership. Generate the fixture at test
time and use the same saved bytes and argv on both engines. Do not commit
Native artifacts.

Run `--slice 1 --outputdir out` in the official and seeded Native lanes:

| Selector | Native | Ares before implementation |
| --- | --- | --- |
| Omitted | Keeps center `(66,66)` | Same full stream |
| `--arrange 0` | Keeps center `(66,66)` | Same full stream |
| `--arrange 1` | Moves center to `(135.5,136)` | Keeps `(66,66)` despite success |

For each case require process and report success, `plate_index: 1`, and full
ordered `plate_1.gcode` equality with only the existing producer and vendor
timestamp normalization. Confirm the force witness changes the Native center
relative to both controls. The first observed Native-vs-Ares force mismatch
is `EXCLUDE_OBJECT_DEFINE` at line 18. The two controls must keep passing.
