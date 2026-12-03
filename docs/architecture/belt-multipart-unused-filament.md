# Belt multipart with an unused second filament slot

## Upstream boundary

The source references below use OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) under `src/libslic3r/`.

- `PrintApply.cpp:1945–1959` makes each belt placement a separate `PrintObject`. `PrintApply.cpp:1156–1169` gives each printable volume in that owner a region using its effective configuration. `PrintObjectSlice.cpp:199–233` slices the volumes in the shared owner frame. `BeltSliceStrategy.cpp:12–75` computes that frame's rotation and floor lift using the printable parts and their volume matrices.
- `Print.cpp:688–725` collects object filaments from effective print regions, volume assignments (including paint), and layer-range selectors, then deduplicates them. It does not enumerate every configured slot as used.
- `GCode/ToolOrdering.cpp:824–895` collects tool demand from each layer's printable wall and fill entities. `:1257–1264` accumulates and deduplicates these layer tools. `Print.cpp:3806–3816` records the scheduled tools as used and requires the tool ordering to request the wipe tower. A configured slot with no assignment or scheduled extrusion adds no tool or tower to this print.

## Admission

On a stock single-nozzle IdeaFormer IR3 V2, Native prints two model parts in one placement with two configured PLA slots and only filament 1 used. The two-slot and one-slot multipart fixtures have identical ordered positive-extrusion motion. The two-slot output retains both configured slots, selects only `T0`, and emits no prime tower.

Ares already slices the geometry with one configured slot and handles an unused second slot on a single-part owner. Extend `crates/ares-core/src/project_slice/belt/volume_admission.rs::admits_volumes` for exactly one printable placement, exactly two nonempty model parts as the only volumes, one nozzle, exactly two configured logical slots, and effective used filaments `[0]` (zero-based, filament 1). Use the existing bounded usage collection and apply the established material and feature guards. The admitted configuration and geometry flow through the existing owner, region, and tool-ordering paths.

## Verification

Exercise the CLI parity seam with the four stock combinations of one or two printable parts and one or two configured slots. The two-slot witness must select `T0` only, have nonzero first-slot and zero second-slot filament use, and emit no prime tower. Compare the full ordered CLI output to Native with generator-line-only normalization. The other three combinations are parity controls. Run the existing `placement_volumes_reject_second_configured_slot` boundary test, which expects `belt_printer: volumes` and no G-code for two placements of a multipart object. Run both Native configurations on the committed test-only revision before changing admission.
