# Loaded 3MF volume type fallback

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads a missing string attribute as empty (`src/libslic3r/Format/bbs_3mf.cpp:538–542`). It initializes the volume type from the part's `subtype` at `:4527–4529`, then applies legacy `part_type` and `volume_type` metadata in document order at `:5434–5435`. All three sources use `ModelVolume::type_from_string`. Its defined fallback for empty or unrecognized strings is `MODEL_PART` (`src/libslic3r/Model.cpp:2910–2938`). An unrecognized legacy record therefore resets the current type to an ordinary model part, rather than leaving the current type unchanged.

For loaded model settings, default a missing `@subtype` to an empty string and apply the ordinary-part fallback at each of the three decode sites. Known volume types keep their existing interpretation. Recognized Orca-only types such as precise seam types remain outside the admitted set. The change does not add volume types or widen the archive shapes admitted by the CLI. Saving an ordinary part still writes `subtype="normal_part"` (`bbs_3mf.cpp:8343–8344`).

## Verification

For each row, run a separate public CLI parity test in both pinned Native lanes. Only the synthetic fixture's `Metadata/model_settings.config` varies. Run `--slice 1 --export-3mf` and compare the canonical saved subtype and ordered G-code motion. The read-only probe also verifies world geometry and resource identity.

| Initial subtype | Legacy metadata | Saved subtype |
|---|---|---|
| Absent | None | `normal_part` |
| Empty | None | `normal_part` |
| Unrecognized | None | `normal_part` |
| `modifier_part` | Unrecognized `part_type` | `normal_part` |
| `modifier_part` | Unrecognized `volume_type` | `normal_part` |
| Unrecognized | `volume_type=normal_part` | `normal_part` |
| `normal_part` | None | `normal_part` |
| `modifier_part` | `part_type=normal_part` | `normal_part` |
| `modifier_part` | `volume_type=normal_part` | `normal_part` |
