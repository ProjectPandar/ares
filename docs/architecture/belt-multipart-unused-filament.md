# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:193–218,1945–1959` makes each printable belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift from all model parts. `PrintObjectSlice.cpp:961–976,1017–1025` applies the position-dependent layer Z offset separately in each owner.
- `Format/bbs_3mf.cpp:2376–2400` bounds saved selectors by the number of configured filament presets. `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding painted assignments. `Print.cpp:689–725` collects demand from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates them.
- `Print.cpp:773–782,1987–2009` validates actual filament demand. The belt validation in `Print.cpp:2144–2186` applies feature-specific conditions, and the purge warning in `Print.cpp:2289–2301` checks the number of used filaments. `libslic3r.h:69–70` defines 64 as the global configured slot limit for single-extruder multi-material projects.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

A stock single-nozzle IdeaFormer IR3 V2 can print multiple model parts in one placement using a single assigned filament. Each part participates in the same region, slicing, and transform operations. With three or four parts, the two-slot print has the same ordered positive-extrusion motion as the matching one-slot print.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, the `admits_unused_slot` exception requires one nozzle and at least two volumes, each a nonempty model part. At least two logical slots must be configured and exactly one resolved used index must be below the configured count. In addition to a single placement, admit copies of one printable source object in by-layer order when its parts have no per-volume print setting overrides. Reuse the existing assignment, material validation, per-placement owner, region, and tool-ordering paths.

Multiple source objects, per-volume print setting overrides, non-model-part volumes, multiple used slots, and by-object order are outside the new admission. Existing single-placement and one-slot admission are unchanged.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization for three- and four-part single placements that use only the second of two slots. Use the matched one-slot prints and the existing two-part prints as controls. The five- and 64-slot prints cover the configured slot range.

On the stock single-nozzle IdeaFormer IR3 V2, compare lateral and along-belt copies of two- and three-part objects in each slot configuration, one case per combination. The two-slot prints must select only the second tool, record zero usage in the first slot, and emit no prime tower. The matched one-slot prints exercise both placements without the unused-slot exception. Run both Native configurations on the committed test-only revision before changing admission.
