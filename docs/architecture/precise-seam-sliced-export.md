# Sliced saved precise-seam export: source rewrite boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) accepts
precise-seam helper volumes in saved projects. Their `PARAMETER_MODIFIER`
subtype plus `precise_seam_type` metadata survive save/load and drive seam
placement during slicing.

## Upstream behavior

- `Format/bbs_3mf.cpp:5424-5478` loader: reads the volume metadata, records
  `precise_seam_type` (`:5436-5437`), skips dormant `precise_seam_config:`
  keys until the final type is known (`:5438-5439`), leaves missing or
  unknown values an ordinary modifier (`:5462-5465`), and restores dormant
  settings only when the final volume is a precise seam volume
  (`:5467-5475`).
- `Format/bbs_3mf.cpp:8343-8347` writer: stores subtype
  `PARAMETER_MODIFIER` for precise-seam volumes and writes
  `precise_seam_type` with the real helper type before `name`;
  `:8395-8400` writes each volume option with typed serialization,
  prefixing the key with `precise_seam_config:` while dormant.
- Slicing: `GCode/SeamPlacer.cpp:2131-2147` collects strong and weak
  precise-seam volumes and slices each once via
  `PrintObject::slice_single_volume_regions`; `GCode/PreciseSeam.cpp:535-566`
  splits strong from weak (weak reversed for priority), `:929-966` collects
  weak modifier segments, and `PrintObjectSlice.cpp:169-174,1798-1810`
  keeps `PARAMETER_MODIFIER` out of layer-region volumes while providing
  per-volume slices in the sliced frame.
- Strong `Center/Left/Right`, weak `Enforced/Blocked/Neutral`, dormant
  settings, and invalid/on-normal fallback are already implemented in
  `crates/ares-core/src/project_slice/seam_placement/precise_seam/`
  (see `precise-seam-strong-slice.md`, `precise-seam-weak-slice.md`).

## Ares boundary

`crates/ares-core/src/project/export/geometry/saved_part.rs:24-31` still
returns a deferred unsupported-export error for any precise-seam volume
when `full_cli_slice` is true. That refusal and its stale comment
("SeamPlacer.cpp, not ported") are the only sliced-route exclusion. The
shared writer already emits the upstream representation: `saved_part.rs:32-48`
writes each typed config key, prefixed `precise_seam_config:` for
precise-seam volumes, and `:49-57` copies seam, color, and fuzzy facets;
`project/export/xml.rs:143-150` emits the `PARAMETER_MODIFIER` subtype and
preceding `precise_seam_type` metadata. `project/load/volume_metadata.rs`
restores those fields on load.

This slice deletes the `saved_part.rs:24-31` guard together with its stale
comment and leaves serialization and slicing unchanged. Sliced saved export
then accepts every volume admitted by the loader: all six helper types keep
their `precise_seam_type` and dormant settings, and invalid or on-normal
inputs stay ordinary modifiers through the loader fallback.

## Deferred

- No change to project-settings preset composition or report fields.
- No change to unsliced export or plain `--slice` admission.
- No change to warning checks or other seam-placement behavior.
- Plate JSON comparison follows `ard-sliced-wipe-tower-bbox.md`: the
  wipe-tower `area` and `layer_height` floats are excluded because upstream
  reads uninitialized fields; tower identity, coordinates, and `bbox_all`
  still compare.

## Verification

Slice the Native-resaved `saved-precise-seam-volumes/painted-blocked.3mf`
fixture with `--slice 1 --export-3mf` in official and seeded lanes. Compare
exit status and normalized report, then compare all archive members: the
`Metadata/plate_1.json` member uses the existing tower-bounds comparison
(tower entry count, `name`, `id`, `bbox`, `bbox_all`) and the remaining
members must be byte-equal after the comparator's banner and MD5
normalization. A separate follow-up covers the remaining Creality-configured
seam fixtures and the invalid/on-normal controls once unrelated system
preset serialization is aligned.
