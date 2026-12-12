# Object overrides of per-variant keys take the variant slot, not source columns

## Rewrite boundary

Source: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `ConfigOptionVector::set_to_index` (`libslic3r/Config.hpp:612-632`):
  the target is resized to `dest_index.size() * stride` (an existing
  prefix is retained; new slots are filled with the source front
  value). A slot copies its source column only when that column is in
  range and not nil; negative, out-of-range, and nil columns keep the
  retained or filled value.
- `set_variant_override` (`libslic3r/PrintConfig.cpp:11392-11401`): a
  non-nil single-value source replaces every dest index with 0, then
  calls `set_to_index`.
- `update_static_print_config_from_dynamic`
  (`libslic3r/PrintConfig.cpp:12391-12413`): keys in
  `print_options_with_variant` (`libslic3r/PrintConfig.cpp:10105`) are
  applied through `set_variant_override` (`:12404`); every other key
  is a plain `set`.
- `PrintObject::object_config_from_model_object`
  (`libslic3r/PrintObject.cpp:4289-4298`) runs that over the whole
  object config. The region build
  (`apply_to_print_region_config`, `libslic3r/PrintObject.cpp:4323-4393`;
  `region_config_from_model_volume`, `:4395`) uses the same rule for
  region keys.
- `PrintApply.cpp:1424-1429` computes `print_variant_index` from
  `update_values_to_printer_extruders` over
  `print_options_with_variant`. On a one-extruder High Flow printer
  whose process columns are synthesized from
  `extruder_variant_list=[Standard, High Flow]`, the index is `[1]`.

Destination boundary: `ObjectOptions::overlay` in
`crates/ares-core/src/options/object_options.rs`, the one place object
metadata overrides are applied over the process object defaults. The
region merge already ports the same rule
(`options/region_options/merge.rs` routes nullable-vector fields
through `apply_nullable_vector`,
`options/project_variants.rs:149-167`); this slice brings the object
overlay to the same rule and folds the two existing support-speed
special cases into it.

## Rule

One rule, driven by the registry key list
(`registry::print_options_with_variant()`, the same list used by
`options/extruder_variant.rs` and `options/parameter_size.rs`):

- An object override field whose key is in
  `print_options_with_variant` is applied with
  `apply_nullable_vector(target, source, process_variant_indices)`:
  non-nil singletons broadcast to every slot, other shapes read the
  source column named by each slot index, and nil or out-of-range
  columns retain the target value. This is `set_variant_override` /
  `set_to_index` at stride 1.
- Every other field keeps the plain set (whole-value clone).

Included: every current and future `ObjectOptions` field whose key is
in the registry list (today the accelerations, jerks,
`default_junction_deviation`, and the two support speeds). The rule is
key-driven, not a per-field list, so a field joining
`print_options_with_variant` upstream joins this rule automatically.

Deferred: region-scope keys are unchanged (already on this rule);
non-nullable region keys `print_extruder_id` /
`print_extruder_variant` keep their clone arm (no measured producer);
printer- and filament-variant gathers are unchanged.

## Measured divergence

Fixture: `tests/parity/remaining-filament-variants/distinct.3mf`
Native-resaved (1 extruder, Standard/High Flow variants,
`filament_self_index=[1,1,2,2]`, `nozzle_volume_type=[High Flow]`),
with one object metadata entry added and the project Native-resaved
again before slicing.

- Object `default_jerk="3,7"`: slot index 1 selects `7`, so Native
  emits `M205 X7 Y7`. Ares cloned `[3,7]` and its read site indexed
  by mapped extruder (0), emitting `M205 X3 Y3`.
- Object `outer_wall_acceleration="311,411"` with project
  `default_acceleration=["300"]` (the value that opens the per-role
  acceleration branch): Native emits `M204 S411` on outer walls;
  Ares emitted `M204 S311`.
- Controls byte-equal before and after: single values (broadcast),
  `nil,7` (slot column), and `3,nil` (nil column retains the process
  default). Region-scope speeds (`outer_wall_speed`,
  `inner_wall_speed`) at object, part, and modifier scope were already
  byte-equal and stay untouched.
