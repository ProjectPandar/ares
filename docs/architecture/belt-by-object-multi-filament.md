# Belt By-object printing with multiple used filaments

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source citations are relative to `src/libslic3r`. Rust paths are relative to
`crates/ares-core/src`.

## Decision

Admit belt plates using By-object sequencing when more than one configured
filament is used by model regions. The witnesses cover two distinct objects
assigned to separate filaments and one object whose outer wall and internal
solid infill use separate filaments. The By-layer two-object case remains the
control. Both witnesses set `disable_m73 = 1` to keep the unrelated print-time
estimate model outside this admission slice. The separate-object witness also
sets `z_hop = 0` and `filament_z_hop = 0` to keep the unrelated sequential tool
transition path outside this admission slice.

The decision follows Native's By-object validation. Native warns that its belt
purge tower is not generated for By-object mode when more than one extruder is
used, and says filament changes will not be purged at
`Print.cpp:2278–2286`. The warning does not reject the plate. The existing
sequential object ordering and tool state paths remain responsible for the
emitted filament changes.

This slice changes only the used-filament clause in
`project_slice/belt/sequential_admission.rs`. It keeps the marked-object
requirement and all other belt and sequential admission predicates intact.

## Upstream boundary

`Print.cpp:2247–2250` applies sequential clearance validation when By-object
has multiple model objects or instances. This slice does not replace that
collision validation or change its error channel.

`Print.cpp:2278–2286` handles the multi-extruder belt By-object case as a
warning. `GCode.cpp:3506–3531` counts object layers and instances for
sequential output, and `GCode.cpp:3614–3648` prepares the sequential object
order and tool state. These exporter paths are reused unchanged after
admission.

The Native GUI exposes per-object and per-feature filament selection through
the ordinary object and process settings. The witnesses use the persisted
object extruder setting for separate objects and
`internal_solid_filament_id` for two feature filaments on one object.

## Rust destination

`project_slice/belt.rs:97–102` dispatches By-object belt admission to
`belt/sequential_admission.rs`. The current predicate requires exactly one
entry in `resolved.usage.supported_used_filaments`. The change removes that
used-filament-count requirement. `marked_count == 0` remains required, along
with the other existing belt predicates in their owning admission modules.

## Public witnesses

The separate-object witness starts from
`tests/parity/belt-placement/by-object.3mf`, expands its filament vectors to
two slots, assigns object one to slot 1 and object two to slot 2, and sets
`print_sequence = by object`. Its By-layer version is the control.

The same-object witness starts from
`tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf`, configures two
filament slots, keeps outer wall on slot 1, assigns internal solid infill to
slot 2, and sets `print_sequence = by object`. It verifies that two used
filaments can come from feature assignments on one model object. The test
suite does not use its By-layer version as a passing control because Native
emits a duplicate no-op move in that case.

Native official runs first, followed by seeded Native. Each lane must accept
both By-object witnesses and the two-object By-layer control. Complete ordered
G-code is compared after removing only generated timestamp or banner lines.
The By-object witnesses must first fail on the unmodified Ares tip with
`belt_printer: instances`, then match Native after the admission change.

Do not modify support, brim, purge, marked-object, spiral, custom-G-code, or
sequential-clearance behavior in this slice. Do not store Native output in
the repository.
