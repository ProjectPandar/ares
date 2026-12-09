# Group a used whole-layer mix in static Auto For Flush

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
resolves a used logical mix to physical filaments before static grouping
(`GCode/ToolOrdering.cpp:443–450,2255–2271,2903–2908`). The existing mix
scheduler supplies those physical layer tools; the logical slot must not
become a physical solver input.

Geometric restrictions still name the logical slot. For each head, replace
such a restriction with the slot's declared physical components and retain
ordinary filament IDs (`ToolOrdering.cpp:2910–2923`,
`FilamentMixer.cpp:615–634`). Expand before merging with physical restrictions.
Use the declaration, not only the component selected on any particular layer.
Physical and flow restrictions remain keyed by the resolved physical IDs.

Keep the existing static map merge and variant refresh:
`ToolOrdering.cpp:3062–3090` changes head and volume for used physical IDs,
retains the virtual slot's head and volume as config entries, and publishes the
solver's full nozzle map. Do not infer a virtual slot's physical assignment
from its nozzle-map entry or change the whole-layer mix scheduler.

## Scope and witnesses

Admit resolved whole-layer mixes in static Auto For Flush by layer. Keep
unresolved used slots and active sublayer/gradient mixes outside this slice;
Manual, Match, by-object and hardware-dependent behavior are unchanged.

The `r2-isolated` fixed 50/50 mix uses physical PLA slots 1 and 2 on alternating
whole layers. Its archive derives from an actual unsliced H2C 0.6 GUI save.
The tower-off setting and original input change macro isolate the accepted
B82 retraction dependency, which is missing on `15a860cc09`. Native `--slice 0`
uses head/nozzle/volume maps `2,1,1` / `1,0,1` / `0,0,0`; the logical slot has
no physical filament usage. The existing no-mix and unused-mix cases remain
whole-output controls.

A second, authored derivative changes only the mixed cube's X translation
from 115.4 to 15 mm (build and assembly metadata), placing it at X10–20 mm,
outside the right head's stock printable area starting at X25. The other cube
stays in the shared area. This is not a second GUI save. Both components must
be grouped to head 1: Native maps `1,1,1` / `0,0,1` / `0,0,0`. This case tests
the geometric expansion rather than only removing the refusal.

In both Official and Seeded run Native first and compare the complete ordered
Native/API/CLI output under the existing generator/vendor timestamp
normalization; require raw API/CLI equality. No Native G-code is committed.
The exact stock `r1` replay still waits for the B86 assembly.
