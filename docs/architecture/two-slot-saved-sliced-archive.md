# Per-slot metadata in saved sliced 3MF exports

A full selected-plate saved Bambu export can slice one ordinary object with
its default filament selector while the project has two logical filament
slots on one physical nozzle. The archive should keep both slots in the
plate's restriction and assignment vectors even though only one is used.

## Native behavior

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/libslic3r/GCode.cpp:3028–3030` passes `Print::get_filament_maps()`
  to `GCodeProcessor::check_multi_extruder_gcode_valid`. That getter
  returns the applied print config's `filament_map` (`Print.cpp:4893–4896`).
  The processor clears and sizes `limit_filament_maps` to the applied
  map length, initially with zero masks (`GCode/GCodeProcessor.cpp:2939–2944`).
  Nonzero restriction masks from `3106–3119` are outside this port.
  `src/slic3r/GUI/PartPlate.cpp:8476` copies the result to the plate.
  `src/libslic3r/Format/bbs_3mf.cpp:8809–8812` serializes the nonempty
  vector as space-delimited integers in `Metadata/slice_info.config`.
- `src/libslic3r/GCode.cpp:4964–4969,5033–5036` fills `optimal_assignment`
  from the applied one-based filament map, writing `id - 1` for positive
  entries and `0` otherwise. `src/slic3r/GUI/PartPlate.cpp:8480` copies it
  into the plate, and `src/libslic3r/Format/bbs_3mf.cpp:8666–8686` writes it
  in `Metadata/filament_sequence.json`. This vector describes assignments
  for all slots, not the sequence of used filaments.

## Observed difference

Both reference modes exported a synthetic ordinary two-slot, one-nozzle
project with a default-selector object. Comparing all members of the
admitted control found two mismatches: `limit_filament_maps` was `0 0`
instead of `0`, and `plate_1.optimal_assignment` was `[0,0]` instead of
`[0]`. No other changes were observed, including in `filament_maps`, the
filament records, layer filament lists, or G-code under the existing
producer/timestamp normalization and checksum verification.

`crates/ares-core/src/project/export/xml.rs` emits singleton literals for
both fields. An existing single-slot export does not reveal the mismatch.
The observation used an affine instance, but neither field depends on
its build transform. The main parity fixture uses a translation-only
instance with the default selector; it does not require support for
nondefault saved object selectors.

## Port and limits

Capture the final resolved plate filament map, including unused slots,
from `project_slice/gcode_emit/archive.rs` where the slice captures its
archive facts. Carry the map as private plate data to
`project/export/sliced.rs` and `project/export.rs`. Use it as the single
source for both vectors in the existing `project/export/xml.rs` writers:
one zero restriction mask per map entry on the scoped unrestricted
route, and the Native one-based to zero-based assignment conversion.
Do not infer the width from the used filament list, raw saved settings,
object selector, or the number of physical nozzles. Do not resolve the
map a second time or add a second writer.

This covers full saved selected-plate CLI sliced export of otherwise
admitted ordinary static, one-nozzle projects without restriction masks.
Keep member order and formatting, sequence contents, filament reporting,
all admission predicates, G-code and project settings unchanged. Preserve
unsliced, minimum-save, direct and arranged STL outputs. Nondefault
object selector export, nonzero restriction masks, dynamic mapping and
multi-nozzle support are not part of this change. No public API or archive
reopen is needed.

## Verification

Generate a synthetic saved archive from an ordinary mesh and two logical
slots using the same filament preset. Keep the instance translation-only,
one nozzle, one part and object selector `1`, without a volume override.
In each reference mode, assert that Native and Ares both export, verify
the two vector values, and use the existing strict whole-archive
comparator. Preserve the one-slot control and pair the saved project
load, export and transform suites against the parent. An additional
mismatch in the focused control is a separate finding; do not weaken the
comparator or widen the port to hide it.
