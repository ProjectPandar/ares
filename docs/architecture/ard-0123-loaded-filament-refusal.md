# ARD 0123: refuse more than one extra loaded filament file

## Upstream boundary

`OrcaSlicer.cpp:3512-3561` builds `old_start_indice`,
`old_variant_counts`, and `new_variant_counts` with `filament_count`
entries from the embedded `filament_settings_id` (`:1893`). The
`--load-filaments` overlay indexes and writes these vectors at
`[filament_index - 1]` and derived offsets without growing them past
`filament_count` (`Config.hpp:451-459,542-579`, `OrcaSlicer.cpp:3815-3866`).

## Native evidence (2.5.0, Ender-3 project)

Native only uses the loaded count when `filament_count == 0`
(`OrcaSlicer.cpp:2528-2529`); it never raises `filament_count` for loaded
files and never rejects.

| Case | Native result |
|---|---|
| 2 embedded + 1, 3 embedded + 1 (`--export-settings`) | exit 0; per-variant values of the last loaded file overwrite the front slots (files 201/202/203 give `nozzle_temperature` 203,201,202), so filament 1 prints with filament 3's value |
| 1 + 1, 5 + 1, 8 + 1 | thousands of garbage entries, up to 30 GB memory |
| 4 + 1, 6 + 1, 7 + 1 | crash |
| 5 + 1 with `MALLOC_PERTURB_=165` | changes from garbage to a crash |
| `h2c-0.6-two-heads.3mf` with `machine.json`, `extruder_max_nozzle_count=["1"]`, `master_extruder_id=2`, Auto For Flush or Auto For Match | exit 139 (SIGSEGV); `ToolOrdering.cpp:1796-1797` fills `ret` with `master - 1 = 1`, skips `:1807`, and `GCode.cpp:5456` reads `v.values[extruder * stride]` past the one-extruder machine-limit arrays |

The out-of-range reads/writes are undefined behaviour whose output depends
on allocator state, so it is not ported.

Native 2.5.5 evidence for the boundary (same `--load-filaments` file repeated,
`--export-3mf` and `--slice 0`): one embedded filament with 2 files exits 0 and
writes `filament_settings_id`/`filament_ids` with two entries (the second slot
takes the loaded value; `filament_colour` stays length 1); one embedded with 3
files crashes with SIGSEGV; two embedded with 2 files exits 0 (lengths 2/2);
two embedded with 3 files sizes an array from a value read behind its filament
vector, grew to 70 GB and was killed by earlyoom, so it is not a reference;
four embedded with 2 or 3 files exits 0 (lengths 4); projects with `N` embedded
and `1..=N` loaded files keep parity. The extra slot is written by
`ConfigOptionVector::set_at` resizing (`Config.hpp:451-459`).

## Decision

Ares refuses deterministically when:

- loaded filament files exceed the embedded `filament_count + 1` (e.g. 3 files
  on a 1-filament project or 4 on a 2-filament project), or
- a gap list's last targeted slot is at or beyond the embedded count.

The refusal is the typed `SliceError::LoadedFilamentsExceedProject { loaded, embedded }`
with the message:

`loaded filament selection has <loaded> slots but the project embeds <embedded>; load at most <embedded+1> files or add the filament to the project first`

The CLI returns exit 1, writes the message to stderr with empty stdout, and
creates no output file. Projects with `N` embedded filaments and `1..=N+1`
loaded files keep Native parity (including the extra slot written by the
overlay); `N+2` or more keeps the typed refusal instead of Native's UB crash.
For the `N+1` case Native's per-variant arrays and `filament_self_index` read
past `old_start_indice`/`old_variant_counts` (e.g. 1 embedded + 2 files writes
21841-entry variant arrays; 2 embedded + 3 files instead grows to 70 GB before
earlyoom kills it and is not a reference), the slice G-code header keeps the
embedded `filament_self_index` and Native
logs `get_config_index, Line 5218` for the extra filament; Ares writes the
deterministic extra slot (`filament_settings_id`, `filament_ids`,
`filament_diameter`) without the UB arrays.

Ares also refuses `master_extruder_id out of range` when one nozzle is
configured (`extruder_max_nozzle_count` has no value above 1 and one
`nozzle_diameter` entry), the printer is not BBL, and the mode is Auto For
Flush or Auto For Match, with `master_extruder_id` outside
`1..=nozzle_diameter.len()`. This is the only branch where Native fills
`ret` with `master - 1` and passes it to `LayeredNozzleGroupResult::create`
without the FilamentGroup context; the Manual and Nozzle Manual modes return
earlier, and with several nozzles `ToolOrdering.cpp:1807` enters the context.
BBL reaches `ToolOrdering.cpp:3094` and reports its clean grouping error.
The same project with Manual mode and `extruder_max_nozzle_count=["1"]`, and
the original H2C project with `[1,6]` in Manual or Auto For Flush, succeeds
in Native and keeps parity; Auto For Match with `[1,6]` reports Native's
clean `Empty ams filament in For-Match mode.` refusal.

## Included / deferred

Included: the typed refusal and its CLI test. Deferred: Native's UB output for
`N+1` or gap lists reaching past `filament_count`.

## STL with `--downward-check` and a valid `--downward-settings` target

### Upstream boundary

`OrcaSlicer.cpp:4700-4716` populates `plate_obj_size_infos` only when
`plate_data_src.size() > 0` (a loaded 3MF with plate records). For STL inputs
`plate_data_src` is empty, so `plate_obj_size_infos` has length 0 while
`partplate_list.get_plate_count()` is 1. When `--downward-check` loads at least
one valid machine preset via `--downward-settings`, `OrcaSlicer.cpp:4836` reads
`plate_obj_size_infos[index].obj_bbox.size()` out of bounds.

| Case | Native result (2.5.0) |
|---|---|
| STL + `--load-settings`/`--load-filaments` + `--downward-check` + valid `--downward-settings` (`--slice 0`, `1`, `2`, with or without `--export-3mf`) | SIGSEGV (`rc -11`), no output files |
| Same with missing or malformed `--downward-settings` target | exit 253 (`-3`) or 251 (`-5`) at `:4739-4749`, before `:4836` |
| Same with `--downward-check` and no `--downward-settings` | exit 0 (default list empty, `downward_check_size == 0`) |

### Decision

Ares validates `--downward-settings` targets first so missing (`-3`, exit 253)
and malformed (`-5`, exit 251) targets match Native. When an STL input loads at
least one valid downward target, Ares refuses with the typed
`SliceError::DownwardCheckRequiresSavedPlates` instead of slicing silently or
reproducing the out-of-bounds read:

`--downward-check with --downward-settings requires a 3MF project with saved plates`

The CLI returns exit 1, writes the message to stderr with empty stdout, and
creates no output file (both for `--slice` alone and `--slice N --export-3mf`).
Omitted targets (`downward_check_size == 0`) continue to succeed like Native.
