# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift using the printable parts and their volume matrices.
- `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding any painted assignments. `Print.cpp:688–725` collects filaments from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates demand. It does not add every configured slot to that list.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

On a stock single-nozzle IdeaFormer IR3 V2, Native prints two model parts in one placement with two, three, or four configured PLA slots and any one assigned filament. `ModelVolume::get_extruders` and `Print::object_extruders` use the same inherited selector and zero-based index path for the fourth slot as for the first three. Adding a configured slot changes neither that path nor the scheduled extrusion when only one filament is assigned. The four-slot fixtures retain all slots, select only the assigned tool (`T0` through `T3`), record zero usage for the other three slots, and emit no prime tower. The ordered positive-extrusion motion matches the three-slot multipart control.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, extend the existing `admits_unused_slot` exception to four configured logical slots, still requiring exactly one effective used index within range. Keep exactly one printable placement, two nonempty model parts as the only volumes, one nozzle, and the existing usage collection, material and feature guards, and owner, region, and tool-ordering paths. No slot is removed or remapped. Five or more configured slots, multiple used slots, additional nozzles, other volume types, and additional placements are outside this exception.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization for each of the four sole-used assignments in a four-slot multipart print. Verify only the selected tool is used, its filament use is positive, all other configured filament use is zero, and no prime tower is emitted. Use the first- and fourth-slot single-part prints and the three-slot multipart print as admitted controls. Keep existing slot coverage and the `placement_volumes_reject_second_configured_slot` boundary unchanged. Run both Native configurations on the committed test-only revision before changing admission.
