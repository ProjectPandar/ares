# Force all-plate arrangement after refreshing a saved CLI project

This spec follows OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Scope

Compose [retained bed translation](cli-uptodate-larger-bed-multiplate.md)
with global arrangement for top-level `--uptodate --slice 0 --arrange 1`
on a saved Orca/BBL 3MF. The witness keeps the retained printer identity,
grows a zero-origin rectangular bed in XY, and packs the two saved plates'
unlocked, printable cubes together. With `--arrange 0`, the cubes move
onto the larger grid and stay on their respective saved plates.

## Upstream ordering and outputs

1. `OrcaSlicer.cpp:4633–4713` translates loaded instances and the saved
   tower slots onto the refreshed grid before the explicit arrange
   option updates `need_arrange` (`:5051–5066`).
2. With `duplicate_count == 0 && plate_to_slice == 0`, the global arm
   gathers printable instances from all unlocked plates for one pack
   (`OrcaSlicer.cpp:5688–5727`). The CLI calls `arrangement::arrange`
   (`:6011–6013`; `src/libslic3r/Arrange.cpp:1300–1337`). It clears the
   former plate relations and applies the selected objects' packed
   bed indices and transforms (`OrcaSlicer.cpp:6036–6064` and
   `src/slic3r/GUI/PartPlate.cpp:7825,7923`).
3. The global branch calls `rebuild_plates_after_arrangement()`
   (`OrcaSlicer.cpp:6089–6093`). `PartPlate.hpp:1117` defaults recycling
   to true. `PartPlate.cpp:8374–8405` reloads membership and removes trailing
   empty or non-printable plates and retains plate zero. In the witness,
   both cubes fit on plate zero and recycling removes the empty second plate. The slice loop visits the rebuilt list (`OrcaSlicer.cpp:6522–6532`).
   With `--outputdir`, the filename uses that list's one-based index
   (`:7184–7193`), so the only G-code is `plate_1.gcode`. It contains
   both objects. The saved anchor vectors still contain both slots.

## Rust destination

The top-level retained-refresh route passes
`CliPlatesSettings::RetainedRefresh` (`crates/ares-cli/src/slice_plates.rs:137–155`).
Its `crates/ares-core/src/project_slice/cli_plates.rs:271–283` source
sets `force_arrange: false`. After loading, the batch runner uses the
translated saved membership to build the plate views (`:187–218`),
and the adapter publishes both IDs as `plate_{plate}.gcode`
(`crates/ares-cli/src/slice_plates.rs:219`). The base emits those same
two plates with either explicit arrange value.

Port the global branch through this retained CLI entry, reusing the
CLI global packing seam in `crates/ares-core/src/plater/arrange_job`
(`ArrangeScope::All` with `ArrangeOrigin::Cli`, used by
`arrange_job/cli.rs::arrange_cli_stl`). Load, admit, and translate the
saved project before packing. Apply the global arrangement to the
saved project and rebuild its printable membership before collecting
plate IDs or making plate views. Name files from the rebuilt IDs
using the existing CLI writer. Keep both refreshed inactive-tower slots
in the emitted settings, including the slot for the recycled plate.

Keep the [positive-selector force test](cli-uptodate-larger-bed-force-arrange.md)
unchanged. It uses the selected-plate packer (`project_slice/state.rs:142–151`).
On the same larger bed, `--slice 2 --arrange 1` emits only `plate_2.gcode`
with one cube at `(125,120)`, local anchor `(80,90)`, and both full
refreshed vectors.

## Observable checks

Use `tests/parity/custom-gcode-overview/two-plates.3mf` with the second
build item's world XY changed from `(374,110)` to `(334,75)` at Z=5 mm
and inactive-tower slots X `[15,65]`, Y `[220,80]`. Keep both cubes,
their source membership, and the rest of the saved settings. Both
refresh cases use the same flat retained machine, process and filament
presets. The machine keeps the saved printer identity, height, and
exclusion, with only `printable_area` enlarged. Invoke with
`--slice 0 --outputdir out` and the arrange values below. The larger
cases add `--uptodate` with
`--uptodate-settings 'machine.json;process.json' --uptodate-filaments filament.json`.

| Case | Expected G-code files and first inner-wall centers (plate-local mm) | Full X / Y anchor vectors |
| --- | --- | --- |
| Saved 220 × 220 bed, `--arrange 0` | `plate_1.gcode`: `(110,110)`; `plate_2.gcode`: `(70,75)` | `[15,65]` / `[220,80]` |
| Larger 250 × 240 refresh, `--arrange 0` | `plate_1.gcode`: `(125,120)`; `plate_2.gcode`: `(85,85)` | `[30,80]` / `[230,90]` |
| Larger 250 × 240 refresh, `--arrange 1` | Only `plate_1.gcode`, two objects: `(125,114)` and `(125,126)` | `[30,80]` / `[230,90]` |

Require process/report `0/0` (report `plate_index=0`), the exact G-code
file set, matching `printable_area` and `bed_shape` for the expected bed,
height 250 mm, and a disabled tower. Compare the first inner-wall centers
per object and the local and full anchors at emitted precision. In the
packed case, the remaining local anchor is `(30,230)`.

Run in the official and seeded Native lanes. Before the change, Ares
emits two files in the global forced case, which is the sole expected
failure. After the change, require the packed output above and passing
controls, including the existing positive-selector forced case.

## Deferred

Embedded-preset or equal-bed global force, automatic arrange decisions,
locked and unprintable objects, overflow or new plate creation, active
towers, exclusion-bin changes, preset replacement, other transforms,
archive export, and GUI/browser paths are outside this slice.
