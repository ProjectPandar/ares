# CLI `--repetitions` arrange copies

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `OrcaSlicer.cpp:5313-5322`: spiral-vase mode skips duplicate copies unless
  the selected plate prints by object.
- `OrcaSlicer.cpp:5628-6215`: duplicate-arrange retries select the largest
  number of copies that fit. Single-object mode keeps the copies that landed
  on the plate (`duplicate_single_object`); multi-object mode binary-searches
  the fitting `duplicate_count`. When no copy fits, the original model and
  plates are restored and the run proceeds to the volume check.
- `OrcaSlicer.cpp:5660-5673, 6128-6192`: the selected plate's wipe-tower
  anchor is read only when `wipe_tower_x`/`wipe_tower_y` has an entry for the
  plate, and restored after a failed arrange only when both saved coordinates
  are greater than zero. Otherwise the clamped default tower position stays
  in the config.
- `OrcaSlicer.cpp:5856-5866`: while duplicating, the wipe-tower start position
  is reset to the printer-structure default (`0,250` for i3, `165,250` for
  other structures) and clamped to the plate bounds.
- `OrcaSlicer.cpp:8130`: `sliced_count` is reported from the real copy count.
- `PartPlate.cpp:8381`: the plate's object order follows the arranged copies.
- `OrcaSlicer.cpp:2043-2046, 4938-4959`: a non-BBL 3MF resets plate selection
  to all plates; `--repetitions` above 1 then refuses "can not set repetitions
  when slice all", while values at or below 1 are skipped.
- `PrintApply.cpp:201`, `Print.cpp:895-1013`: print-by-object clearance sees
  only printable instances inside the print volume; copies outside the plate
  do not take part.
- `OrcaSlicer.cpp:4624-4690`: recentering shifts the configured or default
  `wipe_tower_x`/`wipe_tower_y` entries and extends a short list for the plate
  count (`set_at`) through `pad_wipe_tower_positions`.
- `OrcaSlicer.cpp:5313-5326, 6013, 6565-6572`: the unrotated-arrange empty
  volume reason is used only when the arrange loop actually ran; a skipped
  spiral duplicate keeps the general empty-plate reason.

## Result

Saved-plate `--repetitions` chooses the real fitting copy count, keeps
single-object copies that fit, reports `sliced_count` from the real count,
matches positions and object order, resets the wipe-tower start position while
duplicating, restores the saved anchor only under the upstream conditions,
shifts default tower anchors when the project lists are absent or short,
skips spiral-vase duplication unless the plate prints by object, refuses
non-BBL repetitions above 1, excludes off-plate copies from the by-object
clearance check, and reports the upstream empty-plate reason.

## Cases

| command | result |
|---|---|
| `saved.3mf --scale 3 --repetitions 9` | exit 0, 8 copies, `sliced_count` 8 |
| `rotated-two-cubes.3mf --scale 5 --repetitions 20` | exit 0, 6 copies |
| `rotated-two-cubes.3mf --scale 7 --repetitions 4` | exit 0, 3 copies |
| `saved.3mf --repetitions 2` | exit 0, two copies at native positions |
| `saved.3mf --repetitions 30/60` | exit 0, 30/60 copies at native positions/order |
| `rotated-two-cubes.3mf --repetitions 2` | exit 0, native order/positions |
| `rotated-two-cubes.3mf --repetitions 60` | exit 0, native object order |
| `per-object-tower.3mf --repetitions 2` | exit 0, native tower start/positions |
| `two-plates.3mf --slice 2 --repetitions 2` | exit 0, other plate untouched, plate-2 tower value |
| `saved.3mf --scale 6 --repetitions 2` with `wipe_tower_x = ["0"]` | exit 0, no copies fit; default clamped tower `(15,169.716)` stays |
| `print-bed-two-plates.3mf --slice 2 --scale 2 --repetitions 2` with one-element tower lists and 256×256 bed | exit 0, no copy fits; default clamped tower `(165,196.269)` stays |
| `k1-plain.3mf` + spiral flags + `--repetitions 2` (by layer) | exit 0, duplicate skipped (one copy) |
| `k1-plain.3mf` + spiral flags + `--repetitions 2 --print-sequence=by object` | exit 0, two copies |
| `k1-plain.3mf --print-sequence=by object --repetitions 3` | exit 0, three copies |
| `saved.3mf --repetitions 2 --skip-objects 22` | exit 0, skip interaction |
| `tiny.3mf` + presets + `--repetitions 3` | exit 0, one copy, `result.json` `sliced_count` 3 |
| `fa-n2sup.3mf` (foreign non-BBL, support + prime tower, `wipe_tower_y=400`) `--slice 0` | exit 0, cubes at `(121,110)/(99,110)` |
| `fa-n2sup.3mf --slice 1 --repetitions 2` | exit 254 (`-2`), "can not set repetitions when slice all"; `--repetitions 1` skips the check |
| `saved.3mf --repetitions 24 --arrange 1 --print-sequence=by object --skip-objects 1,2` | exit 0, 9 printable copies; off-plate copies excluded |
| `saved.3mf --scale 3 --repetitions 8 --arrange 1 --print-sequence=by object` | exit 0, 4 printable copies |
| `rotated-two-cubes.3mf --repetitions 17 --scale 4` with `wipe_tower_x` missing | exit 0, shifted default x entries `30,45` |
| `rotated-two-cubes.3mf --repetitions 6 --scale 4 --arrange 1` with `wipe_tower_y` missing | exit 0, extended default y entries `220,220` |
| `two-plates.3mf --repetitions 5` with both tower lists missing | exit 0, shifted default x entries `30,45` and extended y `220,220` |
| `per-object-tower.3mf --repetitions 1 --allow-rotations` with `wipe_tower_x` missing | exit 0, shifted default x `30` |
| `k1-plain.3mf --scale 14 --repetitions 2` (spiral by layer) | exit 206 (`-50`), general empty-plate reason |
| `k1-plain.3mf --scale 14 --repetitions 8` | exit 206 (`-50`), general empty-plate reason |
| `saved.3mf --scale 20 --repetitions 2` | exit 206 (`-50`, unrotated-arrange reason) |
| `rotated-two-cubes.3mf --scale 20 --repetitions 2` | exit 206 (`-50`, unrotated-arrange reason) |
| `saved.3mf --scale 20 --repetitions 2 --allow-rotations` | exit 206 (`-50`, generic empty-plate reason) |
| scaled fitting-copy rows (`scale` 3/5/7 with `--repetitions` 2/4/9/20) | exit 0, fitting copy count, matching positions/order/`sliced_count` |
| scaled non-fitting rows with `--allow-rotations` | native fitting count where it fits; non-fitting rows exit 0/206 |

## Rust destination

`crates/ares-core/src/plater/arrange_job/cli.rs` (`arrange_cli_project_plate`,
`restore_without_fit`), `crates/ares-core/src/plater/arrange_job/cli/saved_plate.rs`
(`arrange_saved_plate`), `crates/ares-core/src/project_slice/profile_entry/load_helpers.rs`
(`arrange_profile_loaded`), `crates/ares-core/src/project_slice/state/placement.rs`,
`crates/ares-core/src/project/domain/wipe_tower_positions.rs`
(`pad_wipe_tower_positions`), `crates/ares-core/src/project/domain/profile_input/recenter.rs`,
`crates/ares-core/src/print/validate/sequential_clearance.rs`,
`crates/ares-core/src/project_slice/gcode_emit/object.rs`, and
`crates/ares-cli/src/direct_project.rs`.
