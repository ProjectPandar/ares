# Printable-copy validation for spiral vase

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/PrintApply.cpp:193–218,1956–1959` skips nonprintable
  model instances when building print objects and separates printable belt
  instances into their own print objects.
- `src/libslic3r/Print.cpp:2323–2330` (`Print::validate`) sums the
  instances of those applied print objects. Spiral vase with more than one
  copy must use By Object sequencing. The exact diagnostic is
  `Please select "By object" print sequence to print multiple objects in spiral vase mode.`
- `src/libslic3r/Print.cpp:2153–2160` rejects an active belt brim in spiral
  vase before checking the copy count. That error keeps precedence.
- `src/OrcaSlicer.cpp:7033` and `src/libslic3r/Utils.hpp:72` route a
  failed print validation to `CLI_VALIDATE_ERROR` (-51, shell exit 205).

## Rust destination

At `693420ec3`, `crates/ares-core/src/project_slice/state.rs:177–186`
checks belt admission before general print validation. The spiral block in
`project_slice/belt.rs:164–179` correctly rejects active brim first, but
then reports multiple placements as an unsupported feature instead of a
print validation error.

**The non-belt path does not already count applied printable copies.**
`crates/ares-core/src/print/validate.rs:106–111` sums
`project.objects().iter().map(|object| object.instances().len())` without
filtering for printability. The count runs on belt projects too, so it
rejects one printable copy plus one disabled copy after belt admission
accepts the single placement.

Replace the raw count at `print/validate.rs:106–111` for **all** projects
with the sum of `instance_indices.len()` in the resolved print objects.
`project/effective_config/grouping.rs:36–64` already filters nonprintable
instances. It separates belt copies but can group several non-belt copies
under the same transform, so count the instances, not the groups. Keep
one spiral copy-count rule and the existing generic `SliceError::Validate`
with the selected plate and its process values.

A belt project in the supported configuration must reach that shared
validation rather than fail as unsupported for its By Layer copy count.
Check active belt brim before the shared rule, including when validating
without slicing. Do not let a route that skips general print validation
start generating belt vase output for multiple printable copies.

By Object belt spiral, multiple filament slots, support and other
unsupported belt combinations remain outside this slice. Do not change
belt brim generation, vase motion, or CLI exit mapping.

## Public CLI parity

Use synthetic projects with one logical filament slot, By Layer
sequencing, spiral vase enabled, and no support. For the X45 belt
witnesses, keep the part and placements fixed and change only the second
build item's `printable` flag. Include a flat-bed witness with one
printable and one disabled copy. Run with the pinned official and seeded
Native oracles:

| Case | Required observable behavior |
| --- | --- |
| Belt: two printable copies, no brim | Native and Ares exit 205, `result.json` reports -51, stderr contains the exact copy diagnostic as its own line, and neither writes G-code. |
| Belt: one printable copy and one disabled copy, no brim | Both succeed and emit `plate_1.gcode`. Compare the whole ordered file with the existing generator-only comparator, without adding exclusions. |
| Flat bed: one printable copy and one disabled copy, no brim | Both succeed and emit `plate_1.gcode`. Compare the whole ordered file with the same comparator. |
| Belt: one copy, no brim | Both succeed and emit `plate_1.gcode`; compare the whole ordered file with the same comparator. |
| Belt: two printable copies, active outer brim | Both exit 205 with `result.json` reporting -51 and the exact active-brim incompatibility diagnostic, not the copy diagnostic. Neither writes G-code. |

The disabled-copy witnesses distinguish applied copies from raw build
items. The one-copy and active-brim controls protect the existing
single-placement output and error order.

In both oracle modes, also run the spiral and vase parity families at
the base and changed revisions, selecting all test names matching
`test(/spiral|vase/)`. Compare sorted outcomes by test name, accounting
for the new cases and reporting any previously passing test that no
longer passes. Existing cases must not regress.
