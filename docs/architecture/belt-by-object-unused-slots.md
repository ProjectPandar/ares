# Belt By-object printing with unused configured filament slots

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source citations are relative to `src/libslic3r`; Rust paths are relative to
`crates/ares-core/src`.

## Decision

Admit a belt plate using By-object sequencing when it has multiple configured
logical filament slots but only one used material, provided the existing belt
and sequential predicates pass. The measured witness has two distinct model
objects, two configured slots, and all object regions assigned to slot 0. The
second configured slot is unused. Keep the configured slot vector intact for
loading and output; admission follows the material actually used by model
regions, not the configured vector length.

This slice changes only the By-object belt admission condition in
`project_slice/belt/sequential_admission.rs`. It retains the existing
requirements for no marked belt purge tower, no spiral mode, no custom layer
G-code, no support, and no active brim. It also retains the general belt
material, volume, raft, draft-shield, contour, height, rotation, remap and
sequential-clearance validation paths. Multi-used-filament By-object prints,
support, brim, spiral vase, purge, custom layer G-code and collision-producing
arrangements remain deferred.

## Upstream boundary

`Print.cpp:2238–2254` invokes sequential clearance validation when By-object
has multiple model objects or instances. `Print.cpp:895–995` checks each
transformed instance hull and reports a collision; this slice does not replace
that validation or change its error channel.

`GCode.cpp:3506–3531` counts each object's own printable layers and instances
for By-object output. `GCode.cpp:3614–3648` orders object instances in model
order and prepares the sequential tool state. These existing exporter paths
are reused unchanged; this slice only allows the measured input to reach them.

The normal GUI exposes support at `GUI/Tab.cpp:3303–3308`, brim and print
sequence at `GUI/Tab.cpp:3442–3459`, and adds configured filament slots through
`GUI/Plater.cpp:5826–5834`. Thus the witness requires no imported-only state:
the operator adds a filament slot and selects By object on a separated
multi-object belt plate.

## Rust destination

`project_slice/belt.rs:97–102` continues to dispatch By-object belt admission
to `belt/sequential_admission.rs`. The sequential admission predicate changes
from requiring `resolved.logical_filament_count == 1` to requiring exactly one
entry in `resolved.usage.supported_used_filaments`. The latter is the existing
resolved used-material set and preserves the configured slot count for all
other validation and emission consumers. No new helper or parallel used-slot
calculation is introduced.

## Public witnesses

The positive witness is the two-object `tests/parity/belt-placement/by-object.3mf`
project with its project filament vectors expanded to two slots while all
region selectors remain slot 0 and `print_sequence = by object`. Controls are
the original one-slot By-object project and the same two-slot project with
`print_sequence = by layer`. Run Native official before Ares and repeat in the
seeded lane. Compare complete ordered Native/API/CLI output after removing
only the generated timestamp/banner normalization already used by the belt
parity harness. The positive witness must slice in both Native modes, fail
first at `belt_printer: instances` on the unmodified Ares tip, then match
Native after the admission change. Both controls must remain byte-equal.

Do not store Native output in the repository. Do not broaden this boundary
from one used material to multiple used materials or from ordinary model
regions to support, brim, purge, painted facets, custom G-code, vase mode or
sequential collisions.
