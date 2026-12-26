# Belt Printer Admission Parity for Multi-Volume, Support, Brim, and Independent-Head Combinations

## Upstream Source Boundary

In upstream `OrcaSlicer/src/libslic3r`, belt-printer validation rejects only incompatible print-level features:

- `Print.cpp:2145-2161` — rejects `raft_layers > 0`, `draft_shield != Disabled`, and `has_belt_brim() && spiral_mode`.
- `Print.cpp:2304-2309` — rejects multiple managed belt purge towers when `enable_belt_purge_tower` is enabled.

All remaining geometry, volume, support, brim, and filament combinations are handled uniformly by the standard belt pipeline without extra admission gates:

- `PrintApply.cpp:1956-1959` — splits each printable belt instance into an independent `PrintObject` carrying its own global Z offset.
- `PrintObjectSlice.cpp:170-175, 482-513` — slices `ModelPart`, `ParameterModifier`, and `NegativeVolume` meshes through the shared belt transform before support generation.
- `PrintObject.cpp:4378-4417, 5088-5146` — resolves per-part filament selectors and generates normal or tree supports per `PrintObject` with belt global Z offset handling.
- `Support/SupportMaterial.cpp:923-936, 1592-1597, 1741-1762` — applies `SupportBlocker` subtraction (including `Snug`) and `SupportEnforcer` contact projection independently of brim generation.
- `Support/TreeSupport.cpp:1901-1955` — dispatches `Organic`, `TreeHybrid`, `TreeSlim`, and `TreeStrong` across arbitrary placements and landing modes (`support_on_build_plate_only` enabled or disabled), as well as `TreeManual` with support enforcers.
- `BeltBrim.cpp:391-448, 507-595` — clips each object's `OuterOnly`, `InnerOnly`, `OuterAndInner`, or `AutoBrim` against all objects' layers and that object's installed support fills regardless of object count or filament slot count.
- `GCode.cpp:4641-4652, 4710-4716` — prints `ByObject` layers per instance independently of two-slot part filament assignments.
- `ToolOrdering.cpp:1799-1806, 3063-3090` — schedules independent dual-head extruders alongside brim and support extrusions.

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/belt/admission.rs`
- `crates/ares-core/src/project_slice/belt/support_admission.rs`
- `crates/ares-core/src/project_slice/belt/volume_admission.rs`
- `crates/ares-core/src/project_slice/belt/filament_admission.rs`
- `crates/ares-core/src/project_slice/belt/brim/mod.rs`

These files are temporary incremental admission guards around the upstream belt pipeline; each slice below relaxes a specific proven-parity guard while keeping the upstream validation errors unchanged.

## Included Behavior

1. **Multi-volume + support admission**:
   - Admit belt objects combining `ModelPart` with `ParameterModifier` and/or `NegativeVolume` meshes under normal (`Default`, `Grid`, `Snug`) and tree (`Default`, `Organic`, `TreeHybrid`, `TreeSlim`, `TreeStrong`) supports.
   - Admit `SupportBlocker` with `NormalAuto` + `Snug` / `Default`, `SupportEnforcer` with `TreeManual` + `Organic` / `Default`, and `TreeAuto` + `TreeStrong` with `support_on_build_plate_only = 0`.
2. **Multi-placement tree support, multi-object support-brim, and multi-placement brim styles**:
   - Admit multi-placement `TreeAuto` (`Organic`, `Default`, `TreeHybrid`, `TreeStrong`, `TreeSlim`) on staggered/distinct XY copies (`admits_distinct_xy_copies`) in addition to collinear lateral placements.
   - Admit tilted-belt support + brim across multi-object and multi-slot non-purge projects, and admit `OuterAndInner` / `InnerOnly` alongside `OuterOnly` / `AutoBrim` on two-slot multi-placement projects when `enforce_support_layers == 0`.
3. **Two-slot multi-part `ByObject`, brim, support, and enforcer + brim**:
   - Admit two-slot two-part objects (`admits_two_part_filaments`) under `ByObject`, with `enable_support`, and with `has_belt_brim`.
   - Admit `SupportEnforcer` alongside `has_belt_brim` on single-placement belt projects.
4. **Independent dual-head brim and support**:
   - Admit `enable_support` and `has_belt_brim` on independent two-head belt projects (`admits_independent_heads`).

## Deferred Behavior

- `filament_is_mixed`, clustered multi-nozzle heads (`extruder_max_nozzle_count > 1`), active belt purge tower on independent dual-head projects, and MMU-painted belt objects remain gated until their underlying multi-material paths are verified against Native 2.5.0.
- `TreeManual` with `TreeSlim` (without support enforcers) and unwitnessed multi-annotation combinations (`SupportBlocker` mixed with `SupportEnforcer` / modifier / second model part, or `enforce_support_layers > 0` combined with multi-placement non-outer brim or independent dual heads) remain gated.
