# CLI `--orient` on a plain or non-Bambu 3MF with `--slice`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- **Which objects are oriented** (`OrcaSlicer.cpp:4987-4996`): `--orient 1`
  marks every object of every loaded model in `orients_requirement`, and
  `--orient 0` marks every object false. The input type plays no part: a
  plain 3MF, a non-Bambu 3MF, a saved Bambu/Orca 3MF and an STL are treated
  alike.
- **Orientation** (`OrcaSlicer.cpp:5270-5285`): each marked object goes
  through `orientation::orient(o)` before arrangement (`:5343-5346`).
  `orient(ModelObject*)` (`Orient.cpp:625-636`) rotates the object and calls
  `ensure_on_bed()`. That drop is gated by `ModelObject::auto_drop`
  (`Model.cpp:1896-1899`), which defaults to true (`Model.hpp:405`) and stays
  true for a build item without the attribute (`bbs_3mf.cpp:2263-2270`).
- **Importer plate scope** (`Format/bbs_3mf.cpp:2202-2221`): when a plate is
  requested (`plate_id > 0`), the importer loads only that plate's objects,
  and only if the archive's plate data `m_plater_data` holds the plate.
  `m_plater_data` is filled from the `<plate>` elements of
  `Metadata/model_settings.config` (`_handle_end_config_plater`, `:4969`). A
  plain 3MF has no such file, so no plate scope exists and every object is
  loaded. Model actions, orientation included, then change the loaded
  `ModelObject`s in place. Nothing rebuilds them from the archive afterwards.

## Ares today

Four refusals and one defect stop `--orient` on a plain or non-Bambu 3MF
`--slice`:

1. **Argv gate:** `args/saved_transform.rs:147-157` with
   `direct_stl/orient.rs::supports_slice_orientation`. With loaded presets,
   `--orient` is admitted on a slice only when every input is an STL, so a
   3MF input fails in clap (exit 2).
2. **Plate route:** `slice_plates.rs:51-55` refuses a 3MF that is not
   Bambu/Orca: "--orient requires a saved Orca/BBL 3MF".
3. **Direct project route:** `CliArgs::saved_orientation`
   (`args/saved_transform.rs:119-129`) refuses with the same message.
4. **Replacement presets:** `direct_project/replacement.rs` sends
   `orient: false` to the core, so with `--load-settings` the slice is not
   oriented.
5. **Plain-load rematerialisation:**
   - The plain-load project has no plates when the model actions run. Plates
     are created later by `initialize_slice_plates`. So
     `prepare_import_scope(Some(1))` (`project/domain/import_scope.rs`)
     returns early and the scope stays `ImportScope::All`.
   - Plate selection (`plate_selection.rs::plate_view`) then calls
     `selected_import_objects`. That rebuilds the objects from their import
     copies: `materialize_meshes` and `normalize_volume_offsets`, with
     instances reset to `import_instances`.
   - This rebuild stands in for the importer's plate scope, which a plain
     3MF does not have. It discards the volume rotation and keeps the
     post-orient z offset. The prism witness slices 74 layers where Native
     slices 47.

## Destination

- **`direct_stl/orient.rs::supports_slice_orientation`:** admit `--orient 0|1`
  with a single 3MF input as well as with STL inputs. `--orient 2` stays
  STL-only.
- **`slice_plates.rs` and `CliArgs::saved_orientation`:** drop the "--orient
  requires a saved Orca/BBL 3MF" refusals. Orientation applies to every
  object (`:4987-4996`). `saved_orientation` no longer needs the project.
- **`direct_project/replacement.rs::Options`:** carry the orient decision
  into the `LoadSettingsSliceRequest`.
- **`project/domain/import_scope.rs`:** add `ImportScope::Unplated`.
  - `Project::new` sets it when the loaded archive has no plate data, that is
    when the `plates` it receives (the `model_settings.config` `<plate>` list)
    is empty.
  - With `Unplated` there is no importer plate scope (`bbs_3mf.cpp:2202-2221`
    does not apply). `prepare_import_scope` does nothing.
    `selected_import_objects` keeps the selected plate's objects as they are,
    with no rebuild from the import copies. `plate_view` keeps `Unplated`.
  - Orientation is not re-applied after any rebuild; the rebuild does not
    happen.

## Included

- `--orient 1` and `--orient 0` on a plain 3MF with `--load-settings` and
  `--slice`.
- `--orient 1` and `--orient 0` on a non-Bambu 3MF that carries its own
  settings and plates, without presets, with `--slice`.
- Saved Bambu/Orca 3MFs with `--load-settings` and `--orient`, which the argv
  gate also used to refuse. Their G-code matches Native.

## Deferred

- The default arrangement of a non-Bambu 3MF on the plate route without
  presets (`OrcaSlicer.cpp:1926`, `need_arrange = true`). Ares does not
  arrange there today, with or without `--orient`. The witnesses on that
  route pass `--arrange 0`.
- A plain 3MF with `--slice 0 --export-3mf`, which Ares refuses whatever
  `--orient` is set to.
- `--orient 2` (automatic) on a 3MF.
- The `upward_compatible_machine` list in `result.json` for a saved
  Bambu/Orca 3MF sliced with `--load-settings`. Native writes it, and Ares
  omits it with or without `--orient`. This is why there is no saved-3MF
  witness.

## Witnesses

The inputs are made at test time:

- **Plain prism:** a plain 3MF holding a right triangular prism with legs
  30×10, 20 tall, standing on a triangular end. Its best face is unique (the
  hypotenuse face, 9.49 mm tall once oriented).
- **Non-Bambu prism:** that prism saved by Native with `--export-3mf`, with
  its generator tags replaced so the importer reads it as a non-Bambu 3MF.

The tests stage the X1C presets.

1. Plain prism, presets, `--orient 1 --slice 1` (Native: 47 layers).
2. Plain prism, presets, `--orient 0 --slice 1` (Native: 100 layers).
3. Non-Bambu prism, no presets, `--orient 1 --arrange 0 --slice 1`.
4. Non-Bambu prism, no presets, `--orient 0 --arrange 0 --slice 1`.

Each witness compares `plate_1.gcode` (banner-normalised) and `result.json`
with Native.
