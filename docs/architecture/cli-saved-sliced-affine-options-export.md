# Options on affine instances in saved sliced 3MF export

## Boundary

OrcaSlicer v2.5.0. The 3MF exporter writes each object's own config
keys (`src/libslic3r/Format/bbs_3mf.cpp:8324-8326`, iterating
`obj->config.keys()`) and each volume's own config keys
(`bbs_3mf.cpp:8395-8400`, iterating `volume->config.keys()`), with
values from `opt_serialize`, on every export route: the writer has
no option-dependent branch on the affine path, so a saved project
whose instance carries a rotation and whose object or part carries
print settings round-trips unchanged through `--slice 1
--export-3mf` exactly as through the unsliced route.

Ares already writes those keys from the typed overrides on both
routes (`crates/ares-core/src/project/export/geometry/saved_part.rs:29-35`
for parts, `crates/ares-core/src/project/export/saved.rs:148-157`
for objects), and affine sliced export without options already
works (the prism rotations in
`crates/ares-cli/tests/orca_parity/export_3mf_sliced/saved_build_transforms.rs`).
The only refusal is the build-transform gate's sliced arms
(`crates/ares-core/src/project/export/saved/transform.rs:26-36`
admits object options on the sliced route only when every retained
entry is `extruder`=`1`, or the full-slice Bambu arm;
`transform.rs:51` admits a part only when it retains no options).
The gate is consulted only for non-translation instances
(`export/saved/instances.rs:13-17`), so sliced translation-only
objects carrying options export today while their rotated twins are
refused with `saved model metadata or transforms` (exit 243) —
measured against Native, which exits 0 and writes the keys, in both
lanes, for a part-level and an object-level `wall_loops=3`.

## GUI reachability of the measured shapes

Rotating an instance is an Object Manipulation state
(`src/slic3r/GUI/Selection.cpp:1343` `Selection::rotate`), and
per-object/per-part print settings come from the object-settings
dialog, which copies every print-config key that differs from the
edited preset into the selected object/volume config
(`src/slic3r/GUI/GUI_ObjectSettings.cpp:324-336`
`add_missed_options`). Rotate one instance of a part whose walls
were changed in that dialog and slice-and-export: exactly the
measured shape. The test inputs insert the option metadata at
archive level into a Native-generated project, rotate the build
item, and re-save through Native, so the measured input is
Native-written.

## Included

- The sliced-route affine gate admits retained options the same way
  the unsliced route does: the `supported_options` restriction and
  the per-part `options_admitted` check are removed from
  `supports_build_transform`. A key-subset filter would be a new
  Ares gate with no upstream counterpart.
- Every other sliced restriction is unchanged: single-part objects
  only on the sliced route, exact volume identity for one part,
  safe names, part-id match, parametric-shape refusal, source
  provenance, and the invertible-affine check.
- No writer change: emission already comes from the typed
  overrides (`serialized_options`, re-serialized values in sorted
  key order), never the retained loaded strings.
- One shared `serialize_option` helper next to
  `serialize_config_value` (`options/config_export/value.rs`),
  replacing the two verbatim copies in `options/object_options.rs`
  and `options/region_options/overrides.rs`.

## Deferred

- Multipart objects on the sliced affine route (the sliced
  single-part restriction stays).
- Bool load spellings beyond `0`/`1` in model-config metadata:
  Native substitutes through `enum_looks_like_true_value`
  (`src/libslic3r/Config.cpp:688-696`, `Config.hpp:118-121`) for
  scalars and per element with the option-default rule for vectors
  (`Config.cpp:672-679`, `Config.hpp:2016-2045`); Ares' typed parse
  rejects them. Measured separately; a larger load-boundary port.
- Texture displacement, parametric shapes and precise-seam volumes
  (no loader storage today), `paint_supports` on the unsliced route
  (held), sliced fuzzy (bounded slice admission), and the
  retained-settings `project_settings.config` refresh (held).

## Public verification

Spec-paired parity tests, Native-resaved inputs frozen by sha256:
sliced whole-archive matches for a rotated single instance carrying
a part-level option and one carrying an object-level option, in
both lanes, against the strict sliced comparator. Failing-first on
the final tests content in both lanes; the code commit touches no
test files. The `export_3mf`, unsliced-saved and
`export_3mf_sliced` cohorts show zero pass-to-fail transitions
against the base in both lanes, with formatting, native and wasm
clippy, and the MSVC `ares-cli` clippy target run at the tip.
