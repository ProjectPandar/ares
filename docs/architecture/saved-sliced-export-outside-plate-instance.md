# Saved sliced 3MF export with an instance outside every plate

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `PartPlateList::load_from_3mf_structure` (`PartPlate.cpp:7490-7544,8690`) rebuilds plate
  membership geometrically. An instance whose bounding box intersects no plate stays unassigned
  (outside every plate).
- `Print::apply` (`PrintApply.cpp:193-225`) slices only the printable instances assigned to the
  plate, and `PartPlateList::store_to_3mf_structure` (`PartPlate.cpp:8450-8454`) writes only those
  assigned instances into `<plate>` while keeping every model object in `3D/3dmodel.model` and
  `Metadata/model_settings.config`.
- `--slice 1 --export-3mf` and `--slice 0 --export-3mf` both exit 0 and export the sliced 3MF.

## Port

| Upstream | Ares |
| --- | --- |
| Geometric plate membership capture | `project::export::saved_presets::plates::sliced_plate_instances` |
| Captured plate instance validation | `project::export::sliced::records::check_instances` |

## Scope

- Included: admitting single-plate saved sliced `--export-3mf` when one or more instances lie
  completely outside the plate, omitting them from `<plate>` and from the sliced printable count
  while keeping all model objects in the exported 3MF.
- Deferred: instances intersecting the plate boundary (`!is_inside_print_volume()` while assigned to
  the plate) keep the existing refusal.
