# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift by applying each model part's volume matrix and finding the lowest point across the parts.
- `Format/bbs_3mf.cpp:2376–2400` bounds saved selectors by the number of configured filament presets. `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding painted assignments. `Print.cpp:689–725` collects demand from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates them.
- `Print.cpp:773–782,1987–2009` validates actual filament demand. The belt validation in `Print.cpp:2144–2186` applies feature-specific conditions, and the purge warning in `Print.cpp:2289–2301` checks the number of used filaments. `libslic3r.h:69–70` defines 64 as the global configured slot limit for single-extruder multi-material projects.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

A stock single-nozzle IdeaFormer IR3 V2 can print multiple model parts in one placement using a single assigned filament. Each part participates in the same region, slicing, and transform operations. With three or four parts, the two-slot print has the same ordered positive-extrusion motion as the matching one-slot print.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, apply the `admits_unused_slot` exception to one printable placement with one nozzle and at least two volumes, each a nonempty model part. At least two logical slots must be configured and exactly one resolved used index must be below the configured count. The exception uses the existing assignment, material validation, owner, region, and tool-ordering paths.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization for separate three- and four-part prints that use only the second of two slots. Use the matched one-slot prints and the existing two-part prints as controls. Check that the two-slot prints select only the second tool, record zero usage in the first slot, and emit no prime tower. The existing five- and 64-slot prints cover the configured slot range. Run both Native configurations on the committed test-only revision before changing admission.
