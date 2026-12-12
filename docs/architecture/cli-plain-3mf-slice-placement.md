# Plain 3MF slice placement: arrange and load grounding

## Upstream boundary

OrcaSlicer 2.5.0 (`40ecc66f7`), `src/OrcaSlicer.cpp`: `need_arrange`
starts true (`:1545`), a Bambu-family first 3MF sets it false (`:1768`),
every other input sets it true (`:1926`). The `arrange` option keeps the
load decision unless it is `0` (disable) or `1` (force) (`:5051-5066`).
In the same non-Bambu load branch each loaded object is grounded with
`ensure_on_bed()` (`:1978`), defined in `src/libslic3r/Model.cpp:1896-1921`:
objects without `auto_drop` are left alone; the rest move by the first
instance's minimum Z.

The arrange branch (`OrcaSlicer.cpp:5619`) packs the selected items
with `align_center` read from `best_object_pos` (`:4360`, default
`0.5x0.5` in `src/libslic3r/PrintConfig.cpp:4525-4530`), calls
`arrangement::arrange` (`:6011-6013`) and applies the resulting
translations (`:6056-6062`). Plain load semantics that already match:
non-Bambu multi-instance splitting
(`src/libslic3r/Format/bbs_3mf.cpp:2140-2195`) and single-volume offset
transfer (`:2337-2358`).

## Scope

- On the direct slice route with loaded settings, a non-Bambu 3MF input
  is grounded at load with the existing
  `ModelObject::ensure_on_bed` port (auto-drop objects only, first
  instance minimum Z), regardless of the arrange option.
- The same input is arranged before slicing unless `--arrange 0`:
  omitted and other values use the load decision, `--arrange 1` forces
  it. Arrangement reuses the existing direct-STL arrangement machinery
  (the same packer the STL route uses), with rotations only under
  `--allow-rotations` and the pile centre from the loaded config's
  `best_object_pos` through the same config read the STL route uses.
- `--arrange 0` keeps the loaded pose (after grounding). Bambu-family
  saved projects are unchanged: no load grounding of this step and no
  arrangement unless forced.
- Included selectors: `--slice 0` (all plates of the plain input) and
  `--slice 1` for the single implicit plate, both with loaded settings.
- Deferred: bed-exclusion collision refusal for unarranged poses inside
  an exclusion area (applies to STL inputs too), scale/rotate/orient
  transforms on this route, unsliced exports, non-CLI profile
  slicing of plain inputs, and header label allocation for plain
  inputs whose one object carries several build items (the load split
  clone accounting of `bbs_3mf.cpp:2140-2185`).

## Verification

Generate plain 3MF inputs in-test (one cube, one bar, two objects,
cubes that overflow one bed, cubes offset in Z, cubes offset in XY via
vertices and via build transform) and slice them with loaded presets
through the direct CLI route in both executables. Compare exit status,
output inventory, `result.json` (volatile timings normalized) and the
full G-code except the generator banner. The arrange-0 offset cases and
a saved Bambu project are controls whose pose must not change.
