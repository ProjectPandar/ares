# Region overrides of non-nullable per-variant keys take the variant slot, not a verbatim clone

## Rewrite boundary

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `apply_to_print_region_config`
  (`libslic3r/PrintObject.cpp:4323-4393`, variant arm at
  `:4366-4375`): for every key present on the target
  `PrintRegionConfig` whose value differs, a key in
  `print_options_with_variant` (`libslic3r/PrintConfig.cpp:10105`) is
  applied through `set_variant_override`; every other key is a plain
  `set`. The arm is type-blind: it dispatches on the key list, not on
  the option type, so non-nullable vectors
  (`print_extruder_id` coInts, `print_extruder_variant` coStrings)
  take the same remap as nullable ones.
- `region_config_from_model_volume`
  (`libslic3r/PrintObject.cpp:4395`) runs that one arm for each
  region scope in order — object config (`:4413`), volume config
  (`:4417`), material config (`:4419`), and layer-range config
  (`:4423`) — all with the same `variant_index`
  (`PrintApply.cpp:1424-1429`, from
  `update_values_to_printer_extruders` over
  `print_options_with_variant`). On a one-extruder High Flow printer
  whose process columns are synthesized from
  `extruder_variant_list=[Standard, High Flow]`, the index is `[1]`.
- `set_variant_override` (`libslic3r/PrintConfig.cpp:11392-11401`) and
  `ConfigOptionVector::set_to_index` (`libslic3r/Config.hpp:612-632`):
  the target is resized to `dest_index.size()` slots (existing prefix
  retained, new slots filled with the source front value); a slot
  copies the source column its dest index names (in range and not
  nil); a non-nil single-value source broadcasts from column 0.
- Region identity: `PrintApply.cpp:1095-1106` (`get_create_region`)
  dedupes regions by config hash + full config equality, and
  `GCode.cpp:4346-4359` emits one extrusion-width header block per
  print region. A source vector that collapses onto the base config
  therefore produces no second region and no second header block.

Destination boundary: `apply_overrides` in
`crates/ares-core/src/options/region_options/merge.rs`, the one place
every region scope (object, volume, material, layer range) is applied
over the base region config. The nullable-vector fields already port
the rule there (`apply_nullable_vector`,
`crates/ares-core/src/options/project_variants.rs:149-167`); the two
non-nullable variant fields take the generic clone arm
(`merge.rs:227-231`) today.

## Rule

One rule, driven by the registry key list
(`registry::print_options_with_variant()`), applied in the shared
`apply_overrides` arm at every region scope — no layer-range-only
path:

- A region override field whose key is in
  `print_options_with_variant` is applied with the `set_to_index`
  remap at stride 1: non-nil singletons broadcast to every slot,
  other shapes read the source column named by each slot index, and
  out-of-range columns retain the filled or existing target value.
  Nullable fields keep `apply_nullable_vector` (nil columns retain).
  The non-nullable vector fields — today exactly
  `print_extruder_id` (`OrcaInts`) and `print_extruder_variant`
  (`OrcaStrings`), the only non-nullable region fields in the
  registry list — take a plain-vector sibling of the same helper.
- Every other field keeps the plain set (whole-value clone).

Included: object, volume (part), material, and layer-range scopes,
through the one shared arm, exactly as upstream's single
`apply_to_print_region_config` arm. Deferred: load-time process
normalization of `print_extruder_*`
(`options/project_variants/index.rs`) is unchanged; ranges without
`layer_height` keep Ares' unsupported boundary (upstream
`Slicing.cpp:259` dereferences the missing height — undefined
behaviour, not ported); printer- and filament-variant gathers are
unchanged.

## Measured divergence

Fixture: `tests/parity/remaining-filament-variants/distinct.3mf`
Native-resaved (1 extruder, Standard/High Flow variants,
`nozzle_volume_type=[High Flow]`, process `print_extruder_id=['1']`),
with one targeted edit and a second Native resave before slicing
(Native-first, both lanes identical):

- Layer range `print_extruder_id="1,1"` (with `layer_height=0.2`):
  upstream collapses the slot to `[1]`, the base region config is
  unchanged, and Native emits one header width block. Ares clones
  `[1,1]`, the range region differs from the base region, and Ares
  emits the width block twice (16 diff lines, no other change).
- Layer range `print_extruder_id="2,1"`: same divergence (upstream
  slot = source column 1 = `1`; Ares keeps `[2,1]`).
- Part (volume) scope `print_extruder_id="1,1"`: Native emits one
  width block and its E values; Ares emits two blocks and differs in
  E rounding across the file.
- Controls byte-equal before and after: single values (`"1"` and
  `"2"` — the latter still forms a second region in both engines),
  layer-range nullable keys in every shape (single, list2, nil
  columns), and object-scope `print_extruder_id="1,1"`/`"2,1"`
  metadata (byte-equal at the base; kept as a control because the
  shared arm now covers that scope too).
- `print_extruder_variant` list2 shapes do not survive a Native
  resave as lists (a range value is re-quoted as one string;
  an object-metadata value breaks the resave), so no parity witness
  exists for the strings field; it follows the same
  registry-driven arm by construction.
