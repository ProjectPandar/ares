# CLI `--convert-unit` for OBJ, plain 3MF and multiple inputs

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):
`OrcaSlicer.cpp:4909-4972` runs every CLI transform in argv order over
`m_models`. For `convert_unit`, each model independently tests
`looks_like_saved_in_meters()` (`Model.cpp:1018-1028`: any object solid volume
below `0.008`) before `looks_like_imperial_units()`
(`Model.cpp:978-1001`: any non-cut object, or a cut part with no large cut
sibling, below `8.0`), then scales only qualifying objects by 1000 or 25.4
(`Model.cpp:1003-1041`). The solid volume is the indexed-mesh `its_volume`
(`TriangleMesh.cpp:1479-1495`) recorded when the mesh is created
(`:223-224`); it is independent of STL repair/import volume providers.

## Rust destination

- `crates/ares-core/src/project/domain/cli_transform/convert_unit.rs` exposes
  `convert_objects(&mut [ProjectObject])` using the indexed mesh (`its_volume`)
  and per-object instance determinant; `Project::convert_cli_saved_units` uses
  it for saved projects.
- `crates/ares-core/src/project/domain/multipart/cli_stl.rs` adds
  `CliModel::convert_cli_units` and `CliModel::ensure_on_bed`, applying the
  indexed-mesh conversion to `Obj`, `Plain`, `Amf`, `Drc` and `Saved` models
  without touching STL (`Stl` keeps the existing
  `ImportedStl::convert_to_millimeters` path). `direct_stl/inputs.rs` stages
  every positional model, grounds each non-BBL object at load
  (`OrcaSlicer.cpp:1969-1978`), then applies `convert_cli_units` before
  merging; single AMF/plain inputs also use the CLI arranger when requested.
- `crates/ares-cli/src/args/saved_transform.rs` admits single-3MF transforms
  only on the slice routes that apply them (`saved_project_slice` and a
  single 3MF with `--slice`, plus `--info` with the complete ordered list);
  export-3MF and export-STL routes keep their admission refusal rather than
  ignoring a transform. Transform lists preserve argv order, including
  `--convert-unit` with `--rotate`/`--rotate-x` on the slice route.
  `crates/ares-cli/src/cli_info.rs` applies the ordered list to the loaded
  project, and `crates/ares-core/src/project/domain/print_info.rs` uses the
  cached raw-mesh volume times the transform determinant
  (`Model.cpp:1690-1701`, `TriangleMesh.cpp:353-363`).
- `crates/ares-core/src/project_slice/profile_entry.rs` separates the load
  grounding decision (`OrcaSlicer.cpp:1969-1978`, grounded before transforms)
  from the arrangement decision (`OrcaSlicer.cpp:1768,5051-5066`: default off
  for BBL archives, forced by `--arrange 1`, disabled by `--arrange 0`), and
  applies `ReplacementCliBytes` transforms after grounding and before
  orientation/arrangement. `state.rs` applies declared transforms only for
  `SavedCliBytes`; no route applies `ReplacementCliBytes` transforms twice.
  `streaming.rs` keeps transforms on refreshed (`--uptodate`) saved inputs
  and `cli_plates.rs` passes them through the `Catalog` route as well.
  Imported STL/OBJ profiles orient before placement and pass
  `--allow-rotations`/axis alignment (`OrcaSlicer.cpp:5275-5288,5343-5357`),
  so an OBJ is grounded/arranged after orientation. Saved-plate duplicate
  arrangement refuses with `AssemblyArrangeFailed` (`-21`) when the copies
  do not all fit; Native's fitting-copy search (`OrcaSlicer.cpp:5628-6215`)
  remains TODO 366. BBL-family plain geometry with `--slice 1 --arrange 1`
  takes the selected-plate arrange route, so an oversized object fails with
  `-21` like Native instead of creating a virtual plate and reaching `-50`.
  `--slice 0` passes the ordered transform list through `cli_loaded_input`.

## Verification

Native-backed public tests in
`crates/ares-cli/tests/orca_parity/cli_convert_unit_inputs.rs` compare exit
code, stdout, stderr, inventory, `result.json` and complete generator-normalized
G-code for OBJ, plain 3MF `tiny.3mf`, AMF (`tiny.amf`, `shifted.amf`,
`multi.amf`), DRC `tiny.drc`, their no-convert controls over slice 0/1 and
arrange on/off, `--info` transform orders, `--uptodate --scale`, OBJ
orientation/convert-unit order, plain-3MF scaled arrange failure,
transform+rotate order, and OBJ+plain-3MF/OBJ+AMF inputs. STL-only conversion
and saved-project convert-unit tests remain untouched.

## Open items (not claimed by this slice)

- `--convert-unit` without filament files or without preset files on plain
  3MF keeps a different refusal than Native (`cu settings-only` and
  `cu nopre` rows).
- `--export-3mf --convert-unit` (and transform admission on export routes
  whose geometry export does not apply it) keeps the existing refusal;
  `--info --convert-unit` for OBJ and AMF still refuses (`--info` only
  accepts STL/3MF).
