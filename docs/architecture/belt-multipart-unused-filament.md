# Belt multipart with one used filament and two configured slots

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift using the printable parts and their volume matrices.
- `Print.cpp:688–725` collects object filaments from effective print regions, volume assignments (including paint), and layer-range selectors, then deduplicates them. It stores the selected filament as its zero-based index: either configured slot may be the sole member, not just index zero.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

On a stock single-nozzle IdeaFormer IR3 V2, Native prints two model parts in one placement with two configured PLA slots and either filament as the only one used. Both two-slot fixtures have the same ordered positive-extrusion motion as the one-slot multipart. Native retains both configured slots, selects the assigned tool (`T0` or `T1`), and emits no prime tower.

In `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes`, extend the existing `[0]` exception to one effective used-filament index within the configured slot range. Keep the other limits: exactly one printable placement, exactly two nonempty model parts as the only volumes, one nozzle, and exactly two configured logical slots. Keep the existing bounded usage collection, material and feature guards, and owner, region, and tool-ordering paths. No slot is removed or remapped.

## Verification

Compare full ordered CLI output to Native with generator-line-only normalization. The multipart witness using filament 2 must select only `T1`, consume no filament from slot 1 and a positive amount from slot 2, and emit no prime tower. The single-part and multipart projects with one configured slot, and the three other two-slot cases (single part using either slot and multipart using filament 1), remain parity controls. The existing `placement_volumes_reject_second_configured_slot` boundary remains unchanged: two placements still reject with `belt_printer: volumes`. Run both Native configurations on the committed test-only revision before changing admission.
