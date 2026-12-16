# Selected-plate sliced export writes the stored members

Destination boundary:
`crates/ares-core/src/project/export/sliced/selection.rs::export_selection`
(the `--slice N` export of a saved multi-plate project). It reuses the
stored-member writers that the single-plate export already calls; no new
Ares-owned mechanism.

## Upstream behavior included

- `_BBS_3MF_Exporter::_save_model_to_file` (`bbs_3mf.cpp:6685-6720`) calls,
  after the model file and for every save:
  - `_add_layer_height_profile_file_to_archive` (`:6689`, body
    `:7946-7979`): one `object_id=<1-based ordinal>|...` record per object
    whose profile has at least four values and an even count;
  - `_add_layer_config_ranges_file_to_archive` (`:6711`);
  - `_add_brim_ear_points_file_to_archive` (`:6716`).
- The ordinals index `model.objects`, the objects of the import scope of the
  selected plate (`bbs_3mf.cpp:2202-2220`).

## Ares change

`export_selection` writes the three members from the import-scoped objects
(`scoped.objects()`, the objects the exported model and mesh resources use)
in upstream order and passes them to the package writer, as the single-plate
`export_inner` does. Previously it passed no stored members, so a selected
plate export dropped them.

## Verification

Witness: a live Native resave of the tracked two-plate
`object-layer-profiles/selected-plate.3mf` (stored layer heights), then
`--slice 1 --export-3mf` on both sides; all archive members must be equal.

## Deferred

- A selected-plate witness for `layer_config_ranges.xml`. On a two-plate
  input whose objects are identical clones, Native also reuses the ranged
  object's layers for the clone: `is_print_object_the_same`
  (`Print.cpp:3314-3355`) does not compare `layer_config_ranges`, so the clone
  takes the shared layers (`Print.cpp:3155-3174,3372`). Ares slices each
  object with its own ranges. The member itself is written here; its witness
  waits for that layer-sharing port.
- No tracked multi-plate input carries brim ear points; the writer is the
  same one the single-plate export uses and is witnessed there.
