# Two Grid support enforcers on one belt placement

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` uses the owning placement's belt transform and layer planes in `PrintObject::slice_support_volumes`. It slices every volume of the requested type, appends their polygons by layer, and unions layers with contributions from multiple volumes. The normal support generator intersects the enforcer layers with model slices and adds support contacts under the enforced regions. [PrintObjectSlice.cpp:1738–1795](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L1738) · [Support/SupportMaterial.cpp:1741–1761](../../OrcaSlicer/src/libslic3r/Support/SupportMaterial.cpp#L1741)

## Ares boundary

Extend `project_slice::belt::admit` to accept one nonempty printable model part and two support enforcers on one printable placement with one configured filament slot, when support is enabled in manual Grid mode. Admission is a temporary compatibility shell around the upstream behavior. The existing `support_admission::admits_support` prerequisites cover the tilt, painted facets, enforced layers, raft, and brim. `project_slice::support_material::project::annotations::slice_volumes` already applies the owner transform and merges annotation slices by layer. [Belt admission](../../crates/ares-core/src/project_slice/belt.rs#L58) · [Support settings](../../crates/ares-core/src/project_slice/belt/support_admission.rs#L7) · [Annotation slicing](../../crates/ares-core/src/project_slice/support_material/project/annotations.rs#L18)

Deferred combinations include two blockers, mixed annotation kinds, disabled support with two enforcers, additional printable parts or placements, multiple configured slots, and other support modes. The separately scoped negative-volume cases cover one or two cutters and one cutter with a parameter modifier. Those compositions belong to the negative-volume predicate. The two-enforcer composition belongs to the support-volume predicate.

## CLI parity

Slice a synthetic cantilever on the stock IdeaFormer IR3 V2 0.4 mm profile with one Generic PLA slot and manual Grid support. Two disjoint enforcers cover the two sides of the cantilever. Use one side enforcer and one full-width enforcer as controls. Both Native builds emit support and support-interface extrusion for the pair. The pair extends support across both sides and matches the full-width control. Compare each project's complete ordered G-code with only the generator line normalized.
