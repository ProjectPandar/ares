# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift using the printable parts and their volume matrices.
- `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding any painted assignments. `Print.cpp:688–725` collects filaments from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates demand. It does not add every configured slot to that list.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

On a stock single-nozzle IdeaFormer IR3 V2, Native prints two model parts in one placement with two or three configured PLA slots and any one assigned filament. In the three-slot fixtures, changing only the inherited object selector leaves the ordered positive-extrusion motion unchanged. Native retains all three slots, selects only the assigned tool (`T0`, `T1`, or `T2`), records zero usage for the other two slots, and emits no prime tower.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, the `(3, [0])` arm of `admits_unused_slot` rejects the other two sole-used assignments despite their equivalent demand. With two or three configured logical slots, require exactly one effective used index within that range. Keep exactly one printable placement, two nonempty model parts as the only volumes, one nozzle, and the existing usage collection, material and feature guards, and owner, region, and tool-ordering paths. No slot is removed or remapped. More than three configured slots or more than one used slot are outside this exception.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization for all three sole-used assignments on the three-slot multipart fixture and its single-part controls. Require only the selected tool, positive use of its filament and zero use of the other configured filaments, and no prime tower. The three-slot filament-1 multipart remains an admitted control; filaments 2 and 3 are the two new admission witnesses. Keep existing one- and two-slot coverage and the `placement_volumes_reject_second_configured_slot` boundary unchanged. Run both Native configurations on the committed test-only revision before changing admission.
