# Reload saved plate membership by geometry for every sliced CLI project

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless listed.

## Upstream boundary

- `OrcaSlicer.cpp:4699-4701` loads the saved plate data and then runs the
  CLI plate preparation; `PartPlate.cpp:8690` (`load_from_3mf_structure`)
  always ends with `reload_all_objects()`.
- `PartPlate.cpp:7490-7534` (`reload_all_objects`) clears each plate's
  instance set (`clear(false,false,...)`) and re-adds every model instance to
  the first plate whose `intersect_instance` accepts its geometry.
- Therefore a saved `<model_instance>` record whose identity resolves to a
  loaded object is still ignored when the object's build-item transform puts
  it on another plate or on none; membership always follows geometry.

## Ares boundary

- `crates/ares-core/src/plater/initial_plate.rs`
  (`initialize_slice_plates` -> `reload_membership`)

## Included behaviour

- `initialize_slice_plates` reloads saved plate membership by geometry for
  every non-empty saved plate list, as `PartPlate.cpp:8690` does, instead of
  keeping saved membership whenever every identity can be resolved.
- This affects pre-slice plate consumers such as the CLI tower fit/validation
  when an object's build item was moved to another plate without editing
  `Metadata/model_settings.config`. In an overhang project with the two
  build items swapped between plate 1 and plate 2, the fit now sees the tall
  `neck.stl` on plate 1 and short `notched-90.stl` on plate 2, matching the
  original's tower clamp and successful slice.
- On the command line the selected-plate import scope
  (`prepare_import_scope(Some(plate))`, `bbs_3mf.cpp:2202-2221`) is applied
  before the membership reload, matching the original importer restricting the
  model before `PartPlate.cpp:8690`: `cli_plates.rs` and
  `cli_plates/archive.rs` scope when `--slice N` selected a plate, and
  `state/validation.rs` scopes CLI saved-project requests (`--slice N`, `N > 0`)
  marked by `cli_selected_import`, including the byte API with a selected plate
  (`slice_project_plate_validated*`). `--slice 0` keeps every loaded object and
  its plate records. The web app slices from its plater session, which keeps the
  whole model and its membership. An assembled project is not scoped again.

## Deferred

- An assembled CLI project (`--assemble`) keeps the plate list rebuilt by
  `assemble_loaded_archive`; `initialize_slice_plates` returns it unchanged so
  the later geometry reload does not move the assembled object off its owner
  plate before arrange/slice.
- No change to single-plate or unresolved-identity reloads; they already went
  through `reload_membership`.
- No change to the GUI's retained session membership.

## Failure modes

- Keeping saved membership when the identities resolve but the geometry
  moved leaves the tower fit bound to the old plate's tallest object and
  footprint, producing a different clamp (and, with an automatic brim and a
  stored tower near the bed edge, a false exit 192 collision refusal where
  the original slices successfully).
