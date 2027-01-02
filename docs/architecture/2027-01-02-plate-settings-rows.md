# Plate Settings rows: Bed type and Print sequence (TODO 859)

Sources at v2.5.5: `PlateSettingsDialog.cpp:402-497` (row order: Plate name, Bed type, Print
sequence, Spiral vase, First layer filament sequence, Other layer filament sequence),
`:412-436` (bed choices = "Same as Global Plate Type", then `curr_bed_type` labels minus
`not_support_bed_types`; enabled for BBL or `support_multi_bed_types`), `:443-452` (print
sequence = "Same as Global Print Sequence", "By Layer", "By Object"), `:578-588`
(`sync_bed_type`: stored unsupported type shows the first entry, and OK then erases it),
`Plater.cpp:23296-23334` (OK write order and change checks), `PartPlate.cpp:286-314`
(`set_bed_type`), `PartPlate.cpp:326-358` (`set_print_seq`), `bbs_3mf.cpp:8440-8482` (saved
plate metadata), `Plater.cpp:21618-21634` (By Object notice).

"Same as Global" erases the plate's key (`bed_type` / `print_sequence`); the real value is the
plate's own key when present, else the project/process global. Only a change of the real value
invalidates that plate's slice result (`PartPlate.cpp:294-307`, `:334-348`).

## Ares readers at the base (`5f87d11569`)

| Reader | File:line | Reads | Follows a session value at base | After S2 |
|---|---|---|---|---|
| `Project::plate_bed_type` | `crates/ares-core/src/project/domain/menu_commands.rs:36` | saved plate `bed_type` metadata | no | raw saved reader only; session consumers read `Plate.bed_type` / applied metadata |
| `Project::saved_plate_sequence` | `crates/ares-core/src/plater/arrange_job/prepare.rs:43` | saved plate `print_sequence` metadata | no | raw saved reader only; session consumers read `Plate.print_sequence` |
| `real_print_sequence` / `plate_sequence` (arrange, custom G-codes, fill bed, tower fit, CLI saved-plate/assembly arrange) | `prepare.rs:34-65`, callers `arrange_job.rs:209`, `arrange_job/wipe_tower.rs:210`, `arrange_job/cli.rs:284`, `arrange_job/cli/saved_plate.rs:34`, `arrange_job/cli/assembly_list.rs:38,109`, `custom_gcodes.rs:45`, `fill_bed.rs:80`, `slice_tower_fit.rs:183` | plate sequence, else process `print_sequence` | no | yes — reads `Plate.print_sequence` |
| tower place (`tower_is_printed`, `TowerContext`) | `crates/ares-core/src/plater/placement/tower.rs:43`, constructed in `placement.rs:172` | `PlateList` plate's own `print_sequence`, else settings `print_sequence` | no | yes — `TowerContext::print_sequence` comes from the validation `PlateList` |
| plate flags (`PlaterSession::plates`, `plate_has_settings`) | `crates/ares-core/src/plater/session/plates.rs:124,152-156` | saved `bed_type` and sequence | no | yes — `Plate.bed_type` / `Plate.print_sequence` |
| plate `plate_keys` copy (`plate_rule_values`) | `crates/ares-core/src/plater/config_rules.rs:200-215` | saved metadata overrides + session spiral mode | no | yes — session bed type and print sequence override the saved row |
| slicing placement (`prints_by_object`) | `crates/ares-core/src/project_slice/state/placement.rs:18-22` | project plate sequence, else process `print_sequence` | no | yes — slicing loads the session edits into the project before validation |
| saved / sliced export plate rows | `crates/ares-core/src/project/export/scene.rs:340-360`, `export/package.rs:121-147` | loaded plate metadata | no | yes — session values are written as the plate's own keys |
| WASM scene | `crates/ares-wasm/src/scene.rs:112` (project scene), `crates/ares-wasm/src/plater.rs:410` (session scene) | project saved bed type; session `PlaterPlate.bed_type` | no | session scene yes; project scene stays the saved document |

## Original GUI readers of the two keys

`grep -n "get_bed_type()\|get_print_seq()\|get_real_print_seq(" src/slic3r/GUI/*.cpp`
(v2.5.5 checkout):

| Original source | What it reads | Purpose | Ares counterpart | Follows a session value |
|---|---|---|---|---|
| `PartPlate.cpp:294` | `get_bed_type()` | `set_bed_type`: old real bed type for the validity check | `set_plate_print_settings` compares old effective value | yes |
| `PartPlate.cpp:334` | `get_print_seq()` | `set_print_seq`: old real print sequence for the validity check | `set_plate_print_settings` compares old effective value | yes |
| `PartPlate.cpp:360-378` | `get_print_seq()` / `get_real_print_seq()` | plate own value, else global | `Plate.print_sequence`, `prepare::real_print_sequence` | yes |
| `PartPlate.cpp:1208` | `get_real_print_seq()` | `imex_wipe_tower_hull` / `prime_tower_is_printed` | `placement/tower.rs:43` | yes |
| `PartPlate.cpp:1938` | `get_bed_type()` | bed texture / plate render | session `PlaterPlate.bed_type` in WASM scene | yes |
| `PartPlate.cpp:2734` | `get_bed_type()`, `get_print_seq()` | `has_plate_settings` | `PlaterSession::plate_has_settings` | yes |
| `GLCanvas3D.cpp:3664-3665` | `get_print_seq()` | wipe-tower estimate loop; ByObject with one object allowed | `arrange_job/wipe_tower.rs:208-210` via `plate_sequence` | yes |
| `GLCanvas3D.cpp:10283` | `get_real_print_seq()` | sequential print instance ordering in render | no separate renderer in core; ordering callers use `real_print_sequence` | yes |
| `GUI_Preview.cpp:596` | `get_real_print_seq()` | layers slider sequential draw mode | no preview slider equivalent in core | n/a (page Preview) |
| `Plater.cpp:12962` | `get_bed_type()` | global bed change: plates inheriting (`btDefault`) lose their result | page invalidation on global bed change | n/a (page) |
| `Plater.cpp:14379` | `get_real_print_seq()` | `generate_first_layer_bbox` `is_seq_print` | `slice_tower_fit.rs:183` / `real_print_sequence` | yes |
| `Plater.cpp:23267` | `get_bed_type()` | dialog open: `sync_bed_type` | S4 page reads session `bed_type` | yes |
| `Plater.cpp:23269` | `get_print_seq()` | dialog open: `sync_print_seq` | S4 page reads session `print_sequence` | yes |
| `Plater.cpp:23293` | `get_bed_type()` | OK: only write bed type when choice differs from stored | `set_plate_print_settings` compares real values; stored choice is always written | yes |

## Page icon

The plate settings icon gets class `changed` (accent colour) when the session plate's
`has_plate_settings` is true, covering all four rows (`PartPlate.cpp:2737-2749`).

## Session value and file shape (S2)

`Plate` holds `bed_type: Option<ProjectBedType>` and `print_sequence: Option<ProcessPrintSequence>`;
`None` is "Same as Global" (the plate's key is absent). `PlaterSession::set_plate_print_settings`
writes both choices and returns whether either real value changed (plate value, else project
`curr_bed_type` / process `print_sequence`). Save writes `bed_type` and `print_sequence` plate
metadata exactly as `bbs_3mf.cpp:8440-8482` (lowercase `by layer` / `by object`, and the registered bed names such as
`Supertack Plate` / `High Temp Plate`); reopening loads both
into the session plate fields. `EditedPlate` carries both for applies; `duplicate_plate` creates a
fresh plate with no values and `delete_plate` keeps each surviving plate's values attached to it.

The dialog's OK order is bed type, first/other layers sequences, print sequence, spiral mode, then
name; after OK an own By Object sequence shows the `Print By Object:\nWe suggest using
auto-arrange to avoid collisions when printing.` notice, own By Layer closes it, and Same as
Global does nothing. Ares' dialog renames on OK only; Cancel keeps Ares' existing behavior (the
original renames even on Cancel, `Plater.cpp:23338`).
