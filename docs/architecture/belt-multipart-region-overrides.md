# Belt multipart copies with a per-volume region override

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1156–1185` walks model volumes in saved order. Each model part receives a region from `region_config_from_model_volume`, while an overlapping modifier may derive a new region from its parent configuration.
- `PrintApply.cpp:193–218,1945–1959` preserves printable instances and makes each belt placement a separate `PrintObject`.
- `Print.cpp:689–713` collects filament assignments from every generated region and model volume, converts them to zero-based indices, and deduplicates actual demand. A configured but unused filament slot does not become object demand.
- `PrintObjectSlice.cpp:479–497,518–543` slices each volume, applies modifier intersections and multipart clipping, and retains the resulting regions. `PrintObjectSlice.cpp:961–1038` applies each placement's belt layer-Z correction after slicing.

## Scope

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, extend the existing by-layer multipart-copy exception for one sole-used logical filament slot to permit ordinary model-part region overrides. Keep the current one-nozzle, nonempty-model-part, in-range-sole-used-slot conditions and the existing per-placement, region, assignment, and tool-ordering paths.

This slice covers only multiple placements of one multipart source object in by-layer order, with region overrides on model parts and exactly one used configured slot. It does not change admission for modifiers, negative volumes, support enforcers or blockers, multiple used slots, by-object/sequential order, or unrelated volume composition. The two-used-slots witness remains rejected.

## Verification

Use the stock IdeaFormer IR3 V2 two-placement, three-part project with one model part carrying `wall_loops=3`. Compare full ordered Native and Ares CLI output with only the generator line normalized. Include the matching one-slot region-override control and the matching two-slot no-override control. Include a two-used-slots project that remains rejected by Ares while Native accepts it.

Run each case in Official and Seeded Native-comparison environments. Native must accept the region-override witness and use only the second tool; Ares must match it after the change. The one-slot override and two-slot no-override controls must remain byte-identical. The two-used-slots case must remain rejected at the existing admission boundary.
