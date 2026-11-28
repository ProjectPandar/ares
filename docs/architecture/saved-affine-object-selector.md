# Object filament selection on saved affine instances

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Format/bbs_3mf.cpp`:

- `_BBS_3MF_Importer::_load_model_from_file`, `2272–2280`, deserializes
  the object's config independently of its build transform. `extruder` is
  a one-based logical filament selector, not a physical nozzle index.
- The same importer, `2376–2389`, bounds the selector by the number of
  saved `filament_settings_id` entries (`int` maximum if absent). A
  missing option starts at zero. A zero or above-range selector becomes
  `1`; a positive in-range selector is retained. The importer erases the
  volume's selector when the object has just one volume, leaving the
  object option in place. Multi-volume handling is separate (`2390–2394`).
- `_BBS_3MF_Importer::_apply_transform`, `4464–4472`, sets the finite,
  invertible affine transform without consulting the selector. The
  exporter collects and writes the build item matrix independently
  (`7419–7427`, `7844–7876`).
- `_BBS_3MF_Exporter::_add_model_config_file_to_archive`, `8323–8326`,
  writes the live object config, including its imported selector.

## Admission boundary

The full saved Bambu selected-plate CLI `--slice 1 --export-3mf` route
already projects the live selector through `project/export/saved.rs` and
writes single-filament slice metadata from live tool order and processor
usage (see `saved-slot2-archive-projection.md`). But its non-translation
build path, `from_saved_project_with_extras` → `supports_build_transform`,
accepts only an absent option or an explicit default `extruder="1"`.
A valid nondefault selector therefore rejects an otherwise-supported
instance before either slicing or archive writing, although Native
preserves both the selector and the affine transform.

Extend only the object-option clause of `supports_build_transform` for
this saved Bambu route. Keep the current output of the live selector and
instance matrix; leave single-filament archive projection and G-code
emission unchanged.

### Addendum: admit on the normalized selector

Use the loaded object's positive selector when the sole retained object
option is `extruder`. The import boundary in `project/load.rs`,
`project/load/settings.rs`, and `project/load/assemble.rs` already applies
the saved slot bound and zero/above-range defaulting before later
configuration overlays; the sole-volume erase is already in
`project/load/assemble/volumes.rs`. A selector defaulted to `1` is eligible
just like an explicit `1`. Do not parse the option again, add a second
selector resolver, or infer selector validity from the nozzle count.
Keep downstream selector validation unchanged.

All other affine gates remain: one printable auto-drop build instance per
object, a single admitted ordinary volume with identity prepared and
source transforms, safe names and supported provenance, no extra retained
object or part options, no module or parametric part, and the existing
finite and invertible affine check. Retain existing default-selector
acceptance. Do not extend admission to negative selectors or new
combinations of duplicate selector entries. Defer non-Bambu and other
export modes, multi-volume/part selector behavior, and any expansion of
transform, provenance, or multi-filament archive metadata support.

## Verification

At the public CLI saved sliced-export seam, use a synthetic ordinary
prism, a nonidentity affine build transform already admitted at slot 1,
and two identical filament presets on one nozzle. Generate separate
inputs by changing only the saved object selector. Do not import any
external project bytes into the fixtures.

- Default control (`1`): both engines write an archive, preserving the
  build transform and object selector, and the strict comparator passes.
- In-range case (`2`): Native writes an archive with the affine transform,
  object selector `2`, no part selector, and the slot-2 slice projection.
  The test-only commit must fail because Ares refuses with status `243`
  and no archive. After admission, require the same transform and selector
  from Ares and use the unchanged strict whole-archive comparator.
- Above-range control (`3`): both engines must write an archive with the
  affine transform and selector `1` after import defaulting; compare the
  complete archive strictly. The test-only commit is expected to expose
  the same Ares admission gap as for `2`, not to assert a refusal.
  Existing translated-route normalization tests remain unchanged.

Run the test-only and final focused cases in Official and Seeded modes.
Stop on a focused difference other than the expected admission failures
on the test-only commit. At the final tip require all three cases to pass,
static gates, and exact-ID paired saved load/export/transform and sliced
archive coverage with no new failures or selected skips. Do not relax the
strict comparator, including G-code checksum validation.
