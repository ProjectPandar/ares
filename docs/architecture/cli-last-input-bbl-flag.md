# One BBL flag for a CLI run, taken from the last input

`CLI::run` resets `is_bbl_3mf` before it reads each positional file (`OrcaSlicer.cpp:1740`,
v2.5.0). Only the first file may be a BBL-family 3MF (`:1762-1766`), so with a second file of any
kind the flag is false once the load loop ends. What the loop did for the first file stays:
created settings keys, filament count, plate data (`:1759-1925`).

`ProjectDocuments` therefore holds two values:

- `bbl_family_3mf`: what the first file is.
- `cli_bbl_3mf`: the flag after the last file. `Project::clear_cli_bbl_3mf` clears it when another
  file follows, and restores the wrapping detection that the load had turned off.

| `OrcaSlicer.cpp` | With another file after a BBL project |
| --- | --- |
| `:2042` | `--slice N` starts from plate 0 |
| `:2348`, `:3206` | a loaded process file supplies the process column of `different_settings_to_system` |
| `:2531` | several filaments mapped to one do not switch the prime tower off |
| `:2539` | `--uptodate` does not read the refresh files |
| `:2770` | the system machine and process of the project are not read; the archive's own upward list stays |
| `:2793` | the system filaments are not read |
| `:3009` | the process name is not renamed |
| `:4288` | a project older than 2.2.0 keeps its wrapping detection |
| `:4414` | a changed bed size does not reposition the objects, and the plates keep the size of the file |
| `:4461` | no effect: `keep_old_params` is never set |
| `:5329` | not reached: the plate is 0 |

Not tied to the flag: machine and process keys the project lacks still come from the system presets
(`:3197-3200`), also with `--load-filaments`.

## Tower positions in exported settings

`--export-settings` runs after the arrange step. That step stores one tower position for every plate
that prints a tower, moved into the bed when needed (`:5615-5812`). The export therefore merges the
later models and arranges, unless `--arrange 0` is given or the BBL project is the last input.

## Refused instead of copied

`:2350` reads element 0 of the process file's `different_settings_to_system` without checking the
list. Native crashes on an empty list; Ares reports invalid input.

## Per-file options

`--clone-objects` and `--load-filament-ids` apply to every file format except a leading 3MF, which
Native refuses before reading it (`:1742-1749`, `:1925-1980`). Clones follow all objects of their
file, and the filament slot replaces the object's own one.

## Before any action

- A 3MF without objects is refused first (`Model.cpp:500-501`), even when its version is too new.
- `--info` and the inspection options check the loaded preset files before they print
  (`:2418-3003`). A saved first project is merged with those files as for `--export-stl`.
- `--info` lists the objects in the order in which arranging leaves them (`PartPlate.cpp:8381`).
- `.oltp` loads as STL. glTF, GLB, FBX and SVG keep their typed refusal, and STEP still slices,
  which Native's CLI refuses.
- Mixed filament slots of the first 3MF are checked after every positional input, preset file
  (`--load-settings`, `--load-filaments`), `--uptodate` refresh (when `cli_bbl_3mf` is still
  true, `:2539`), and machine/process compatibility (`:2922-3005`) have been admitted
  (`:4228-4242`). A missing, unreadable, invalid, or incompatible preset file is therefore
  reported first without `upward_compatible_machine`, while `-69` (`CLI_MIXED_FILAMENT_INVALID`)
  runs after `:3005` and reports `upward_compatible_machine`. The `inherits_group` warning is
  printed while the first file loads (`:1850-1856`) and stays in front of every later error.
- When a loaded machine differs from the saved BBL printer and a loaded process is incompatible,
  `:2972-2992` checks `upward_compatible_machine`: a matching printer is accepted, and a non-empty
  list that excludes the new system printer returns `-16` (`CLI_3MF_NEW_MACHINE_NOT_SUPPORTED`)
  instead of `-17` (`CLI_PROCESS_NOT_COMPATIBLE`).
- Every 3MF load replaces `plate_data_src` (`bbs_3mf.cpp:2417`). When the last 3MF has `<plate>`
  records, `load_from_3mf_structure` populates plate membership before arrange (`:4699-4701`), so
  `estimate_wipe_tower_footprint` (`PartPlate.cpp:3980-3983`) counts the plate's actual extruders
  with `used_filament_set.size()` as a floor (`:5731-5811`).
