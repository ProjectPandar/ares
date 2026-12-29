# Saved module metadata and assembly plate parameters

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:8319-8326`: the model-settings
  writer emits an object's non-empty `module` name immediately after the object
  name and before its sorted config keys.
- `OrcaSlicer.cpp:5375-5606`, `PartPlate.cpp:5979-6007`: assembly-list plate
  parameters are applied to the selected plate's settings after the plate list
  is rebuilt; rebuilding a plate record must keep its stored assembly settings.
- `bbs_3mf.cpp:2202-2222`: selected-plate scoping filters objects using the
  saved plate records only while those records still identify the selected
  plate's instances.

## Rust Destination Boundary
- `project/export/saved/objects.rs::saved_model` inserts the object's `module`
  metadata at the front of its serialized object metadata.
- `project/domain/documents.rs::PlateMetadata::new_with_assembly_settings` and
  `project/domain/plater_edits.rs::apply_plater_edits` preserve each plate's
  `assembly_settings` while replacing plate instances.
- `project/domain/import_scope.rs::prepare_cli_plate_scope` validates the
  selection but skips filtering when the selected plate record has no
  instances after a shrunk-bed reload, so `--info` keeps reporting the loaded
  objects before a later slice action refuses the empty bed.

## Verification
The saved-transform parity matrix checks module metadata round-trips; the
assembly-list settings suites check plate and object wall overrides; the
`info_before_slice_refusal_prints_model_info` cases check the informational
stdout before the empty-bed refusal.
