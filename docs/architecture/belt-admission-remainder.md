# Belt admission remainder: cutters, spare slots, spare heads, and layer-height profiles

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/libslic3r/` unless noted.
Ares destination: `crates/ares-core/src/project_slice/belt/{admission,filament_admission,brim/mod}.rs`
and `crates/ares-core/src/project_slice/profile.rs`.

## Upstream boundary

- Multiple negative volumes are ordinary region inputs. `PrintObjectSlice.cpp:497–510`
  subtracts every negative region from preceding regions in order, and
  `PrintApply.cpp:1956–1959` gives each belt instance its own `PrintObject`.
  No belt validation in `Print.cpp:857–868` limits a single placement to one cutter.
- `Print.cpp:689–727,772–804` separates configured object extruders from material
  actually used. A project with configured physical heads but one supported used
  filament does not enter a multi-tool failure: `ToolOrdering.cpp:557–615` orders only
  layers and requested extruders. A belt print with two configured heads and only the
  first head assigned is therefore accepted by Native.
- Raw part extruder ids are not a rejection surface. `PrintObject.cpp:4283–4288` clamps
  per-feature filament ids to the valid range, and `PrintApply.cpp:1314–1315` builds the
  applied object from the model object without a belt fault for an out-of-range part
  selector. Native slices a single logical filament whose second part carries raw
  extruder 2.
- Support generation runs before belt brim (`Print.cpp:3519–3537`), and
  `BeltBrim.cpp:403–435,438–448` clips brim against installed support fills on a tilted
  floor. Tree generation (`Support/TreeSupport.cpp:1901–1955`) and plate-only ownership
  (`Support/TreeSupportCommon.hpp:87,300`) do not depend on the configured slot count;
  unused configured slots are not support tools.
- Belt brim activation is defined by `PrintObject.cpp:1369–1393` and
  `BeltBrim.cpp:504–524,561–595`; outer-only brim geometry does not depend on whether
  an unused configured slot exists.
- Adaptive, smooth, and brush layer-height APIs (`Slicing.cpp:319,419–524,528–721`;
  `GLCanvas3D.cpp:778–822`) operate on object slicing parameters before belt transform
  placement. There is no belt-printer refusal in those upstream routines.

## Included

- Admit a single-placement belt object with one model part and three negative cutters
  through `belt/volume_admission.rs::admits_volumes`.
- Remove the `belt_printer: materials` admission refusal when a raw usage slot is at
  least the logical slot count; the shared option normalization still clamps applied
  feature selectors, matching Native's out-of-range part behavior.
- Admit multiple configured heads when the resolved supported filament set has only one
  used slot, and admit plate-only organic tree support on multiple placements when the
  only used slot is the first slot and no other refusal applies.
- Extend `admits_support_brim` to a single owner with a spare configured slot when the
  owner uses only slot 0; extend `brim::admits_placements` to admit outer-only brim on
  multiple placements with an idle spare slot and no support.
- Remove the belt refusal from `profile_slicing_parameters` and update the adaptive,
  smooth, and brush documentation; profile generation and adjustment use the same
  slicing parameters as Cartesian printing.

## Deferred

- Belt profiles for shapes outside existing belt admission, and any non-X/Y belt
  arrangement changes.
- Generator changes for new admission combinations are limited to the existing shared
  pipelines; mismatches stop the slice rather than adding new geometry paths.
- Belt arrangement, preview back-transform remainder, and belt pressure-advance
  calibration are separate follow-on chains.
