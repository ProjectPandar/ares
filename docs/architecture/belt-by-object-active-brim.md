# Belt By-object printing with an active brim

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source citations are relative to `src/libslic3r`; Rust paths are relative to
`crates/ares-core/src`.

## Decision

Admit a belt plate using By-object sequencing when its objects have a valid
active outer brim. The measured witness has two distinct printable belt
objects, `print_sequence = by object`, `brim_type = outer_only`,
`brim_width = 2`, `brim_object_gap = 0`, and a 45-degree X belt tilt. The
matching control keeps the same active brim and changes only the sequence to
By layer.

This slice removes only the active-brim rejection from
`project_slice/belt/sequential_admission.rs`. It retains the used-material,
marked purge, spiral-mode, custom layer G-code, support, and every other belt
and sequential admission predicate. It does not alter belt brim geometry,
obstacle clipping, band generation, or G-code emission under `belt/brim/*`.

## Upstream boundary

`PrintObject.cpp:1369–1393` defines `has_belt_brim`. A tilted belt, a
non-purge object, a non-`NoBrim` type, and a positive outer brim width produce
an active belt brim. `BeltBrim.cpp:438–448` starts generation only after that
check. The geometry path builds the flattened footprint region at
`BeltBrim.cpp:489–524` and emits layer bands and the prologue at
`BeltBrim.cpp:561–599`.

`Print.cpp:2157–2202` validates active belt brim settings. It warns about
unsupported brim variants and spacing, while permitting an active brim on a
tilting belt. It does not reject By-object sequencing because a brim is active.

`GCode.cpp:3506–3531` includes each object's belt-brim prologue bands when it
counts layers for `PrintSequence::ByObject`. The same By-object path orders
object instances and prepares sequential tool state at `GCode.cpp:3614–3648`.
These exporter paths already emit each object's brim with that object's
sequence. This slice only admits the measured input so those paths execute.

The GUI exposes brim and print sequence settings at `GUI/Tab.cpp:3442–3459`.
The witness therefore uses ordinary GUI-reachable settings and does not depend
on imported-only project state.

## Rust destination

`project_slice/belt.rs:97–102` dispatches By-object belt admission to
`belt/sequential_admission.rs`. The current sequential predicate rejects any
object for which `brim::enabled(settings, &object.object)` is true. Remove
only that predicate. Do not change `belt/brim/*`, add a helper, or alter the
separate support-brim admission path.

## Public witnesses

The positive witness is based on
`tests/parity/belt-placement/by-object.3mf` with the active outer-brim
settings above. The By-layer active-brim project is the control for the brim
path. Run Native official before seeded Native and compare complete ordered
Native/API/CLI output using the parity harness normalization. The positive
witness must fail first at `belt_printer: instances` on the unmodified Ares
tip, then slice and match Native after the admission change. The By-layer
control must remain accepted and byte-equal.

Do not store Native output in the repository. Do not broaden this boundary to
support, spiral vase mode, custom layer G-code, purge, or other brim geometry
or placement predicates. If emission order requires a change under
`belt/brim/*`, stop and request review before coding.
