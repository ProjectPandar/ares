# ARD: Last non-gapfill extrusion role uninitialized read

Date: 2026-12-16
Status: proposed.
Scope: `retract_lift_enforce` values `Top Only` and `Top and Bottom` when
`GCode::retract` runs before the first non-gapfill extrusion.

## Decision

Ares does not reproduce the upstream uninitialized read of
`m_last_notgapfill_extrusion_role`. Upstream reads an indeterminate byte for
this member before the first non-gapfill extrusion; that byte can select either
`erTopSolidInfill` or `erIroning` and make the top-surface predicate true.

Ares keeps its defined behavior. `EmitState` starts with
`last_notgapfill_feature: None`; until a non-gapfill feature is emitted, the
top-surface predicate is false, so `Top Only` and `Top and Bottom` do not
request a lift before that extrusion. Writer-level height and position guards
still apply afterward.

Top Only parity fixtures must not depend on a retraction before the first
non-gapfill extrusion. A fixture that exercises Top Only lift on later layers
can keep the writer height guard independent of the uninitialized role by
setting `retract_lift_above` or `filament_retract_lift_above` above the first
layer's print Z (for example `0.3` for a `0.2` mm first layer); later layers at
or above the threshold still allow the Top Only lift.

## Upstream boundary

At OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/libslic3r/GCode.hpp:845` declares
  `ExtrusionRole m_last_notgapfill_extrusion_role;` without an initializer.
  The constructor `GCode.hpp:231-255` initializes adjacent members
  `m_last_processor_extrusion_role(erNone)` (`:237`) and
  `m_last_extrusion_role(erNone)` (`:244`) but omits this member.
- `ExtrusionRole` is `: uint8_t` (`ExtrusionEntity.hpp:26-49`). Relevant
  values are `erNone = 0`, `erTopSolidInfill = 6`, `erBottomSurface = 7`,
  `erIroning = 8`, and `erGapFill = 11`.
- The only write is `GCode.cpp:10331-10333`: when
  `path.role() != ExtrusionRole::erGapFill`, assign `path.role()`.
- `GCode.cpp:10866` reads `retract_lift_enforce` through `FILAMENT_CONFIG`;
  `:10872` derives `last_fill_extrusion_role_top_infill` from
  `m_last_notgapfill_extrusion_role == erTopSolidInfill || erIroning`;
  `:10874-10888` computes `can_lift` (All Surfaces true, physical layer 0 true
  for Bottom Only and Top and Bottom, the top predicate for Top Only and Top
  and Bottom, otherwise false); `:10890-10895` calls `eager_lift` or
  `lazy_lift` only when `needs_lift && can_lift`.
- `GCodeWriter.cpp:901-932` (`lazy_lift`) and `:936-978` (`eager_lift`) read
  `retract_lift_above`, `retract_lift_below`, and `z_hop` at
  `filament()->config_index()` (`:910-914`, `:943-947`). Both require
  `m_pos.z() >= above && (m_pos.z() <= below || below == 0.)` before
  selecting `z_hop`; a lift is emitted immediately or recorded as `m_to_lift`
  only when `target_lift > 0`.
  Raising `above` past the current layer Z rejects a layer-0 lift even when
  the uninitialized role makes `can_lift` true.

## Seed-replay boundary

The seeded replay source differs from the pinned upstream source only in
`src/libslic3r/Feature/FuzzySkin/FuzzySkin.cpp:36-43` (`random_value` seeds
`std::mt19937` from `ORCA_REPLAY_SEED`) and `GCode.cpp:3582-3585` (placeholder
parser RNG seed). Neither change initializes `GCode::m_last_notgapfill_extrusion_role`,
changes the constructor, or alters the role write. Seeding therefore leaves
this uninitialized read open.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/motion/state.rs:21-22,147-151`
  derives `Default` for `EmitState` and defines
  `last_notgapfill_feature: Option<&'static str>` with an absent initial value.
- `crates/ares-core/src/project_slice/gcode_emit/motion/path.rs:269-274`
  updates `last_notgapfill_feature` for every emitted extrusion path whose
  feature is not `"Gap infill"`.
- `crates/ares-core/src/project_slice/gcode_emit/motion/travel/lift.rs:150-166`
  computes the top predicate as
  `matches!(state.last_notgapfill_feature, Some("Top surface" | "Ironing"))`
  and uses it only for Top Only and Top and Bottom. `orchestration/state.rs:155-166`
  constructs `EmitState` with `..Default::default()`.

## Observations

For `tests/parity/custom-gcode-overview/two-plates.3mf` with
`--retract-lift-enforce=Top Only` on the saved slice route:

- 100 consecutive unmodified seeded Native runs exited 0 and produced the same
  post-header output (4,349 lines, SHA-256 prefix `92c3ca10a07eb02c`). The
  earlier bad capture was not reproduced by frequency alone.
- With `MALLOC_PERTURB_`, a freshly allocated byte has value
  `perturb ^ 0xff`. `255` (byte 0, `erNone`), `250` (byte 5), and `248`
  (byte 7, `erBottomSurface`) produced the 4,349-line output.
- `249` (byte 6, `erTopSolidInfill`) and `247` (byte 8, `erIroning`) produced
  the 4,350-line output with SHA-256 prefix `67856606623fc20d` and an extra
  `G1 Z.6 F9000` travel lift before the first extrusion. That output is
  byte-identical (after the generator line) to the retained seeded bad
  capture. The allocated values that set the top predicate are exactly the two
  enum values treated as top roles.
- Ares produced the 4,349-line output for every perturbation value and with no
  perturbation. Official and seeded Native lanes agreed on the same
  perturbation-dependent output; both lanes passed at baseline and `255`, and
  both lanes failed the same whole-G-code comparison at `247` and `249`.
- Sibling measurements showed the same boundary on
  `saved_slice_filament_retract_lift_enforce_matches_native` (`filament_retract_lift_enforce=Top Only`),
  `attached_filament_retract_lift_enforce_matches_native` (direct STL with
  fabricated filament values), and `bbl_eager_enforce_top_only_complete_output`.
  Controls `All Surfaces`, `Bottom Only`, and `Top and Bottom` did not depend
  on the uninitialized byte. The direct-STL `--retract-lift-enforce=Top Only`
  case stayed stable because its effective filament column was `All Surfaces`.

## Test-only mitigation

The uninitialized byte is not ported and no production code is changed. The
four cases that reached `GCodeWriter` with a Top Only layer-0 lift awaiting emission now
place the height threshold above the first layer (`0.3` versus `0.2`):

- `saved_slice_retract_lift_enforce_matches_native` passes
  `--retract-lift-enforce=Top Only`, `--retract-lift-above=0.3`, and
  `--retraction-minimum-travel=0`.
- `saved_slice_filament_retract_lift_enforce_matches_native` passes
  `--filament-retract-lift-enforce=Top Only` and
  `--filament-retract-lift-above=0.3` and `--retraction-minimum-travel=0`.
- `attached_filament_retract_lift_enforce_matches_native` passes
  `--filament-retract-lift-enforce=Top Only` and
  `--filament-retract-lift-above=0.3` and `--retraction-minimum-travel=0` on
  the existing cube STL fixture; its expected dirty-column string and footer
  assertion include `filament_retract_lift_above = 0.3`. The filament-level
  option is required because the loaded direct-STL filaments carry explicit
  `filament_retract_lift_above = 0,0`, which keeps the writer's effective
  threshold at zero when only the print-level option is raised.
- `bbl_eager_enforce_top_only_complete_output` passes
  `--retract-lift-above=0.3` and `--retraction-minimum-travel=0` to the
  Native CLI, the Ares direct saved-route CLI, and the Ares public API
  override map. The input archive and its recorded SHA are unchanged; no
  Native output is committed.

`--retraction-minimum-travel=0` makes the final top-surface travel retract, so
all four cases exercise a Top Only lift after layer 0. They retain
whole-output Native/API/CLI comparison; no production code or other fixtures
change.

## Consequences

- No Ares lift implementation change and no seeding change.
- A parity fixture that selects Top Only or Top and Bottom must avoid a
  retraction before the first non-gapfill extrusion, or raise the writer lift
  threshold above the first layer's print Z when layer-0 lift is not the
  behaviour under test.
- Native parity claims do not treat the observed extra layer-0 lift as a
  required Ares behaviour; it is an upstream undefined read.
