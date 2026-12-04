# Belt multipart with one used filament and unused configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift using the printable parts and their volume matrices.
- `Model.cpp:2689–2700,2713–2744` resolves each printable volume's filament from its own selector or its object's selector, adding any painted assignments. `Print.cpp:688–725` collects filaments from those assignments, effective regions, and layer-range selectors, converts explicit IDs to zero-based indices, and deduplicates demand. It does not add every configured slot to that list.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

On a stock single-nozzle IdeaFormer IR3 V2, Native prints two model parts in one placement with two configured PLA slots and either filament as the only one used. Adding a third configured PLA slot with filament 1 still the only assignment leaves the ordered positive-extrusion motion unchanged. Native retains all three slots, selects only `T0`, records no use for slots 2 and 3, and emits no prime tower.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, the `slots == 2` term of `admits_unused_slot` blocks the three-slot case before the used-index check. Extend only that exception to the witnessed three configured slots with effective used list `[0]`, retaining the existing two-slot behavior for either used index. The extra unused slot does not change the assigned demand or scheduled tools. Keep exactly one printable placement, two nonempty model parts as the only volumes, and one nozzle. Keep the existing usage collection, material and feature guards, and owner, region, and tool-ordering paths. No slot is removed or remapped. Other three-slot assignments and larger configured slot counts are outside this slice.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization. The three-slot witness must select only `T0`, consume filament from slot 1 only, and emit no prime tower. The five controls are the multipart one- and two-slot cases and the single-part one-, two-, and three-slot cases, all using only filament 1. Keep the existing filament-2 coverage and `placement_volumes_reject_second_configured_slot` boundary unchanged. Run both Native configurations on the committed test-only revision before changing admission.
