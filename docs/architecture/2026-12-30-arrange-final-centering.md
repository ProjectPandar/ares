# Arrange final centering: the odd translation came from a spurious wipe tower

## Upstream boundary

`OrcaSlicer.cpp:1638-1640` reads the CLI `enable_timelapse` flag.
`OrcaSlicer.cpp:4355-4358` only makes `is_smooth_timelapse` true when that
flag is set and the process `timelapse_type` is `Smooth`. The CLI global
arrange at `OrcaSlicer.cpp:5799-5870` therefore adds no wipe-tower fixed item
when `enable_timelapse` is false and the project has one filament, even if
`timelapse_type` is `Smooth`. `Arrange.cpp:1294` preloads only the actual
`excludes`, so the first object follows `nfpplacer.hpp:742-775`: it takes
`setInitialPosition` and is not slid. `finalAlign` (`nfpplacer.hpp:1047-1205`)
then centres its box using the original split division `_Box::center()`
(`geometry_traits.hpp:511-527`).

## Ares destination

`crates/ares-core/src/plater/arrange_job/wipe_tower.rs::cli_project_wipe_towers`
and `arrange_job/cli/saved_plate.rs::saved_plate_tower` tested
`timelapse_type == Smooth` without the CLI `enable_timelapse` flag. For
`a1-smooth-timelapse-tower.3mf` (`timelapse_type=1`, one filament), Ares
created 36 fixed `WipeTower` items; placer 0 preloaded the bed-0 tower, making
`first_object` false and sending the object through `slide` to an odd
translation. The original had no fixed item and placed it through
`setInitialPosition`.

The fix stores the CLI flag on `Project` (`cli_enable_timelapse`, set from
`SelectedProfile::enable_timelapse` and `CliInspectOptions::enable_timelapse`)
and gates both CLI smooth-timelapse tower checks on it. `NBox::center` keeps
the original split division (`min / 2 + max / 2`) in
`arrangement/nest/geometry.rs`.

Included: CLI smooth-timelapse tower provisioning for saved/plain saved-plate
and global arrange paths; `CliInspectOptions::enable_timelapse` propagation.

Deferred: GUI arrange smooth-timelapse tower behavior is unchanged.

## Witness

`tests/parity/spiral-vase-tower-entry/a1-smooth-timelapse-tower.3mf` with
`--arrange 1 --slice 0` (or `--inspect-mesh`), coordinates in internal
`1e-6 mm` units.

| Step | Original 2.5.5 | Ares before fix | Ares after fix |
| --- | --- | --- | --- |
| Packing item inflated bbox | `(94437500,118505222)-(116437500,140505222)` | same | same |
| Bed bbox | `(1000000,1000000)-(255000000,255000000)` | same | same |
| Fixed placer item | none | bed-0 `WipeTower` bbox `(10572103,215572104)-(27264258,232264264)` | none |
| Item translation on entry | `(105437500,129505222)` | same | same |
| `first_object` | `true` | `false` | `true` |
| After `setInitialPosition` | `(243999990,243999990)` | not called | `(243999990,243999990)` |
| After tried rotations `[0.0]` | `(243999990,243999990)` | slide only | `(243999990,243999990)` |
| After slide / optimizer | none (score `0.2`) | `(38264258,223918185)` (with split center) | none (score `0.2`) |
| Directly before `finalAlign` | `(243999990,243999990)` | `(38264258,223918185)` | `(243999990,243999990)` |
| After `finalAlign` translation | `(128000000,128000000)` | `(128000000,128000001)` | `(128000000,128000000)` |

The old Ares final alignment box `(27264258,212918185)-(49264258,234918185)`
had split centre `(38264258,223918184)` and produced `128.000001 mm` in Y;
the bottom-surface move then printed `Y134.873` instead of `Y134.872`. With
the tower gate both programs print the reference line byte-for-byte after
generator normalization.

## Saved non-Bambu project (`fa-n2sup.3mf`)

`cli-arrange-copies/fa-n2sup.3mf --inspect-mesh` is a saved non-Bambu
project with two cubes at `(110,116,5)` and `(110,104,5)`. The single-input
`CliModel::Saved` merge early return left `merged_saved_first` false, so
`build_inspect_project` discarded the embedded 220 mm bed, recentered to the
default 200 mm bed and skipped arrangement: Ares emitted `(100,106,5)` and
`(100.000001,94,5)`. Native keeps the saved bed and runs the plain-arrangement
branch (`OrcaSlicer.cpp:2005-2017`): `(121,110,5)` and `(99,110.000001,5)`.
The fix marks the merged first project saved even with no trailing inputs,
and only skips the single-file auto-arrange for Bambu-family saved projects.
The exact split `_Box::center` (`min/2 + max/2`) then preserves Native's
`110.000001` on the second item; summing halves first would erase that digit.
