# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:193–218,1945–1959` makes each printable belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift from all model parts. `PrintObjectSlice.cpp:961–976,1017–1025` applies the position-dependent layer Z offset separately in each owner.
- `PrintObject.cpp:4395–4424` applies the model object's region settings and then each part's overrides. `Layer.cpp:157–165` keeps perimeter generation separate for regions with different `wall_loops`. `PerimeterGenerator.cpp:1545,2703` uses the region's wall count to determine the number of loops on each surface. The same override applies to the part in every copy.
- `Format/bbs_3mf.cpp:2376–2400` bounds saved selectors by the number of configured filament presets. `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding painted assignments. `Print.cpp:689–725` collects demand from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates them.
- `Print.cpp:773–782,1987–2009` validates actual filament demand. The belt validation in `Print.cpp:2144–2186` applies feature-specific conditions, and the purge warning in `Print.cpp:2289–2301` checks the number of used filaments. `libslic3r.h:69–70` defines 64 as the global configured slot limit for single-extruder multi-material projects.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

A stock single-nozzle IdeaFormer IR3 V2 can print multiple model parts in one placement using a single assigned filament. Each part participates in the same region, slicing, and transform operations. With three or four parts, the two-slot print has the same ordered positive-extrusion motion as the matching one-slot print.

For multipart belt projects with spare slots, `admits_volumes` in `crates/ares-core/src/project_slice/belt/volume_admission.rs` requires one nozzle, at least two configured slots and exactly one used filament within that range. Each placement has its own print object.

For by-layer printing on a plate with distinct printable source objects, count placements separately for each object. `PrintApply.cpp:1956–1959` groups instances by source before creating their print objects. Lines 1156–1170 assign the volumes of that source to regions. A second object on the plate therefore adds no placement to the first. Admit this layout when every printable source has only nonempty model parts with default per-volume region settings and support disabled. Keep the plate-wide placement count for the existing rules on helpers, cutters, support and sequential printing.

For by-layer copies of a single source made up of nonempty model parts, each part may inherit the wall count or override `wall_loops`. The existing region graph registers the resolved settings for each part, so the same wall count applies in every copy. Other per-volume region overrides remain unsupported on copies with unused slots. Copies with [negative volumes](belt-negative-volume-spare-slot.md) still require default region settings on every volume. Single placements and one-slot projects retain their existing rules.

## Sequential copies

`PrintApply.cpp:1956–1959` gives each belt instance independent layer heights. For by-object printing, `Print.cpp:2238–2253` checks sequential clearance. `GCode.cpp:3506–3538,3614–3629` counts each instance's printable layers and orders instances in model order. `GCode.cpp:4641–4652,4710–4716` selects the tool ordering for each instance and prints all its layers before starting the next one.

Extend `admits_volumes` for by-object copies when all printable placements belong to one source with only nonempty model parts and default per-volume region settings. Require a single nozzle, one used filament, at least one unused slot, and no support, brim or belt purge tower. Keep clearance validation, the tool ordering in `gcode_emit/layers/schedule.rs` and the copy phases in `gcode_emit/layers.rs` unchanged. Distinct sources, region overrides, helpers and cutters retain their by-layer rules.

### Deferred

Multipart projects with two physical heads require separate filament and nozzle mapping checks (`GCode/ToolOrdering.cpp:1796–1812,3063–3090`).

## Verification

Compare two lateral copies of a two-part object using each of two slots separately. The by-object prints must finish the first copy before starting the second. Use the same layout with a single configured slot and with both copies printed by layer as controls. For each saved project, compare the complete ordered public API and CLI G-code against live Native, normalizing only the generator line. Verify tool selection, filament amounts and the entire slice report including warnings, normalizing only elapsed times in the report.

Compare full ordered CLI output to Native with generator-line-only normalization for three- and four-part single placements that use only the second of two slots. Use the matched one-slot prints and the existing two-part prints as controls. The five- and 64-slot prints cover the configured slot range.

On the stock single-nozzle IdeaFormer IR3 V2, compare lateral and along-belt copies of two- and three-part objects in each slot configuration, one case per combination. The two-slot prints must select only the second tool, record zero usage in the first slot, and emit no prime tower. The matched one-slot prints exercise both placements without the unused-slot exception. Run both Native configurations on the committed test-only revision before changing admission.

Compare two lateral copies with two model parts, a default of two walls and a three-wall override on the second part. Use the first slot alone in one project and the second alone in the other. Compare the complete ordered API and CLI G-code against live Native, including both copies, tool selection and filament use. Normalize only the generator line.

Compare two distinct objects on one plate, first with a single part each and then with a second part on one object. Both projects use the first of two slots. Compare the complete ordered CLI and public API G-code with live Native, normalizing only the generator line. Check tool selection and filament amounts. Compare the complete slice reports after normalizing elapsed times only, including all warnings.
