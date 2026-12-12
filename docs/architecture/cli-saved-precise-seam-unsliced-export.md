# Precise-seam volumes on the unsliced saved-export route

## Boundary

OrcaSlicer v2.5.0. A precise-seam volume is a non-printing helper
volume (`src/libslic3r/Model.cpp:2715-2719`) whose seam type is one
of `precise_seam_center`, `precise_seam_left`, `precise_seam_right`,
`precise_seam_enforced`, `precise_seam_blocked`, `precise_seam_neutral`
(`Model.cpp:2924-2935` type strings, `:2950-2955` reverse mapping).
The 3MF writer never stores those strings as the part subtype: it
writes `subtype="modifier_part"` plus a first
`<metadata key="precise_seam_type">` entry carrying the real type
(`src/libslic3r/Format/bbs_3mf.cpp:428-430` keys, `:8343-8347`
writer), so older readers see an ordinary modifier. Every config
key of a precise-seam volume is stored dormant with the
`precise_seam_config:` prefix (`bbs_3mf.cpp:8395-8400`, prefix at
`:8399`).

The loader records `precise_seam_type` wherever it appears and
skips prefixed keys during the main metadata pass
(`bbs_3mf.cpp:5436-5439`); only after all metadata is applied does
the seam type replace the volume type, and only when the base type
is a modifier and the seam value is a valid precise-seam type
(`:5464-5465`). Dormant keys are restored (prefix stripped) only
for a volume that ended up precise (`:5467-5478`). An invalid seam
value, or seam metadata on a non-modifier, is inert: the volume
stays its base type and the seam metadata does not survive a
round-trip.

Ares has no storage for this today: the structural-metadata list
(`crates/ares-core/src/project/model_settings.rs`
`is_part_structural_metadata`) has neither key, so classification
sends both to the region-option decoder and load fails with
`unknown model config option precise_seam_type`; the six inline
type strings are rejected outright in
`project/load/volume_metadata.rs` `parse_volume_type`. Measured on
the base: Native round-trips every form below with exit 0 in both
lanes while Ares exits 243 on the valid forms.

## Included

- Load classification and restore, in upstream order: the seam
  entry is recorded wherever it appears; prefixed dormant entries
  are held aside during the main pass and restored into the typed
  region overrides (prefix stripped) only when the final seam type
  is valid and the base type is a modifier. Invalid seam values
  and seam metadata on non-modifiers keep today's behaviour
  (inert; nothing seam-related is re-emitted).
- Domain storage: a six-variant seam type on `ProjectVolume`,
  defaulting to absent, set at load assembly from the selected
  part metadata. The volume's own type stays `ParameterModifier`,
  matching the stored subtype Native writes.
- Unsliced writer: `precise_seam_type` metadata emitted before
  `name` (`bbs_3mf.cpp:8345-8347` order), and every config key of
  a precise volume re-emitted with the `precise_seam_config:`
  prefix, keys otherwise in the existing sorted typed order.
  Mesh sharing is unchanged: precise volumes are modifiers and
  take the saved route's per-volume fresh-slot rule.
- Loud refusals where the semantics are absent, each at the
  route's existing unsupported-feature exit and naming
  precise-seam volumes: the sliced saved-export route in the
  saved-part builder, and the direct slice route at the validated
  slice entry. No silent admission as a plain modifier on either
  route, and no other input's behaviour on those routes changes.

## Test inputs

Each witness starts from a tracked Native-written project fixture,
makes the targeted part-metadata edits in the test, round-trips
the result through live Native at test time (the Native-written
form is the input), then runs the identical `--arrange 0
--export-3mf` argv through Native and Ares: a valid `center`
volume, a `left` volume carrying a dormant `wall_loops=3`, a
multipart object whose second volume is precise (the GUI shape:
helper beside a model part), and the two inert controls (invalid
seam value; seam metadata on a normal part), which already export
today and must keep exporting with no seam metadata. Whole-archive
compare against live Native in both lanes.

## Deferred

- Precise-seam slice semantics: seam placement from these helper
  volumes is consumed in the slice pipeline by `SeamPlacer`
  (`src/libslic3r/GCode/SeamPlacer.cpp`: `init_precise_seam_data`
  at `:2131`, `PreciseSeam::insert_strong_seam_point` at `:696`,
  `apply_weak_modifiers_to_perimeter` at `:884`, backed by
  `src/libslic3r/GCode/PreciseSeam.cpp`). That consumer is not
  ported here; the sliced and direct-slice routes refuse precise
  volumes loudly instead of slicing them as plain modifiers.
- Legacy inline precise subtype strings (a part whose `subtype`
  attribute itself is `precise_seam_*`): still rejected at load.
- Texture displacement, parametric shapes, sliced fuzzy skin
  (bounded slice-pipeline admission), `paint_supports` on the
  unsliced route (held), and the retained-settings
  `project_settings.config` refresh (held).
