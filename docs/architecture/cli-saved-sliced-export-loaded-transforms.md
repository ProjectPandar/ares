# Saved sliced 3MF export keeps CLI transforms with loaded presets

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `OrcaSlicer.cpp:5067-5283` applies the ordered CLI transforms
  (`--scale`, `--rotate`, `--rotate-x`, `--rotate-y`) to the loaded saved
  project before any action runs.
- `:6297-6441` applies the same transformed model to `--slice 0
  --export-3mf`; loading `--load-settings`/`--load-filaments` does not
  discard the transformed geometry or its wall time.
- `:5171-5283` scales the volumes and their Z height; the layer grid and
  `Metadata/plate_1.json` `bbox_all` therefore reflect the transformed
  bounds.

## Ares boundary

- `crates/ares-core/src/project_slice/validated/replacement.rs`
  (`slice`, the `SavedSlicedReplacement` branch of
  `slice_loaded_project_plate_with_archive`)

## Included behaviour

- When a saved project is sliced and exported with `--export-3mf` while
  replacement presets are loaded, the replacement slice source carries the
  `SlicerContext`'s ordered CLI saved transforms into the profile load.
- `--scale` and `--rotate` reach the same transform stage as the
  no-replacement saved slice/export route, so layer counts, `bbox_all`,
  `3D/3dmodel.model` item transforms, wipe-tower coordinates and G-code all
  match the original.
- The no-preset route and direct saved project slice keep their existing
  transform handling.

## Deferred

- No change to transform parsing, option precedence between multiple
  transforms, or the preset merge itself.

## Failure modes

- Dropping the transform list in the replacement slice source leaves the
  project geometry, layer count and `bbox_all` unscaled/unrotated while
  presets are applied, producing a shorter layer count, wrong plate bounds
  and inconsistent exported item transforms.
