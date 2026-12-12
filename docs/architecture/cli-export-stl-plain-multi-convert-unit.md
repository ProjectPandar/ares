# Top-level raw multi-object plain 3MF `--export-stl` with `--convert-unit`

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`src/OrcaSlicer.cpp:4961-4972` runs the `convert_unit` transform
over every loaded model (`m_models`): if
`model.looks_like_saved_in_meters()` then
`model.convert_from_meters(true)`, else if
`model.looks_like_imperial_units()` then
`model.convert_from_imperial_units(true)`. It runs before
orient and before `--arrange 0` skips the arrange block
(`:5051-5066`, `:5057`), and `:6398-6412` exports STL. There is
no input-format condition.

`src/libslic3r/Model.cpp`:

- `looks_like_saved_in_meters` (`:1018-1028`): true when any
  object of the model has volume `< volume_threshold_meters`
  (`0.008`, `:1016`).
- `convert_from_meters(true)` (`:1030-1041`): scales only the
  objects whose volume is `< 0.008`, by `1000`
  (`scale_mesh_after_creation`, `:1991-1998`: scales volume
  geometry and volume offsets, not instance offsets).
- `looks_like_imperial_units` (`:978-1000`): true when any
  object has volume `< volume_threshold_inches` (`8.0`, `:976`;
  cut objects have their own all-parts condition, unreachable
  for plain meshes).
- `convert_from_imperial_units(true)` (`:1003-1013`): scales
  only the objects whose volume is `< 8.0`, by `25.4f`.

Both decisions are therefore literally, per model:

1. meters mode iff some object's volume is `< 0.008`;
2. else imperial mode iff some object's volume is `< 8.0`;
3. then scale each object iff its own volume is below the
   active mode's threshold.

Thresholds are strict `<`: a volume of exactly `0.008`
converts as imperial (never meters), exactly `8.0` does not
convert. Already measured witnesses on the single-object
route (`cli-export-stl-plain-convert-unit.md`) pin both
boundaries; the multi-object witnesses below pin the
per-object gating inside one file.

## Ares destination

The per-object volumes come from the existing plain loader
and the existing upstream volume (`its_volume`,
`TriangleMesh.cpp:1479-1495`, already reused for the
single-object route in
`crates/ares-core/src/project/export_stl/geometry.rs:306`).

- `geometry::solid_volumes` (new, beside `solid_volume`):
  for a `.3mf` input, the `its_volume` of every plain mesh,
  in build order; for `.stl`, the single
  `load_closed` volume as a one-element list. This is the
  per-object volume list of that input's model — no
  reduction (no minimum) is applied.
- `geometry::plain`: the `count != 1` refusal under a unit
  is dropped. When a unit is passed, each mesh is scaled
  (and `unit_converted` set) **iff that mesh's own
  `its_volume` is below the unit's threshold**, reusing the
  existing `StlUnit` thresholds in
  `crates/ares-core/src/project/domain/stl_units.rs`
  (`infer_from_solid_volume` encodes meters `< 0.008`, else
  imperial `< 8.0`); no new constants are introduced and
  the scaled-mesh arithmetic (center stays unscaled for
  plain volumes, measured on the single-object route) is
  unchanged per mesh. `None` is unchanged.
- `export_models` / `export_stls_arranged_inner`
  (`crates/ares-core/src/project/export_stl.rs`): the
  per-input volumes become the flattened per-object volumes
  of every input, and `StlUnit::infer_from_solid_volumes`
  over that flat list is exactly upstream's per-model rule
  above (`any < 0.008` -> meters, else `any < 8.0` ->
  imperial) — this is the predicate the upstream code
  expresses, not an approximation of it. The per-input
  pass-through (`infer_from_solid_volume(volumes[index]) ==
  Some(unit)`) becomes per-input: an input receives the
  merged unit iff any of its objects infers to it. For STL
  inputs (one object per input) this is identical to
  today's behavior. For the singular plain file the CLI
  admits, the input's objects are exactly its model
  objects, so the pass-through is always the merged unit
  and the per-mesh gate in `plain()` decides scaling.
- `crates/ares-cli/src/export_stl.rs::run_direct` is
  unchanged: the `--convert-unit` guard (`:166`) already
  admits exactly the singular raw plain case
  (`plain_raw_convert`, `:144-145`). Plural, multi-input,
  default-arranged and orient combinations keep today's
  refusals, so the widened core decision is reachable only
  through that arm (the arranged inner route is STL-only
  at the CLI and keeps refusing plain inputs before its
  decision is consulted).

## Included behavior

Witnesses are byte-compared against Native in both lanes
(official and seeded), including stderr, the complete file
inventory, and `report/result.json` modulo time fields.
Packages are generated in-test in the same minimal plain
3MF form as the existing single-object witnesses
(`plain_multi_convert_unit.rs`), now with two objects (names,
sizes, and where needed translation-only build items):

- `alpha` 0.1^3 (vol 0.001) + `beta` 20^3: meters mode;
  alpha exports 100^3 at min -49.95, beta unchanged.
- `alpha` 1^3 (vol 1) + `beta` 20^3: imperial; alpha
  25.4^3 at min -12.2, beta unchanged.
- `alpha` 0.1^3 + `beta` 1^3: meters mode (any object
  sub-0.008); alpha scaled, beta (vol 1) **unscaled** —
  the per-object gate discriminator.
- `alpha` 0.2^3 (vol == 0.008) + `beta` 20^3: imperial;
  alpha 5.08^3 at min -2.44, beta unchanged.
- `alpha` 1^3 + `beta` 2^3 (vol == 8): imperial; alpha
  scaled, beta **unscaled**.
- `alpha` 10^3 + `beta` 20^3: no conversion; both
  unchanged.
- Translated items (`alpha` 0.1^3 at (10,20,0), `beta`
  20^3 at (0,30,0)): converted alpha keeps the unscaled
  offset (min -39.95 = 10 - 49.95), beta keeps (0,30).
- Empty-name alpha 0.1^3 + beta 20^3: `obj_1_Object_1.stl`
  scaled, beta unchanged (naming already accepted on the
  raw route composes with conversion).

The five single-object witnesses and the raw/STL controls
stay green unchanged. No witnesses assert refusals: arms
Native accepts but Ares does not yet port are deferred
behavior, not pinned states.

## Deferred behavior

- Plain 3MF on the default arranged route, with or without
  `--convert-unit`, and plural plain arranged (needs a
  non-STL arranged loader; plural plain currently exports
  raw).
- `--orient` with plain inputs (volume-rotation composition
  over plain geometry; Native lays a plain tower down on
  the raw route).
- Plural / multi-input plain `--convert-unit` (the CLI
  guard admits singular only; upstream decides per model,
  so multi-file plain needs per-file mode decisions wired
  through the merged path first).
- OBJ inputs everywhere (no parser in either loader);
  STEP and other dispatched formats; slice-subcommand
  export flags (separate adapter path).

## Scope limits

Top-level singular `--export-stl --arrange 0
--convert-unit` on a plain metadata-free multi-object 3MF
(the `check_plain_xml` subset) only. Everything above stays
refused loudly.
