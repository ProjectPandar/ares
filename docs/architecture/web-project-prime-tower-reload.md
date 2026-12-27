# Web project session prime tower reload fit

Status: Accepted slice specification.

## Decision and upstream boundary

Upstream pin: OrcaSlicer v2.5.0-beta `345efec64`.

The GUI plater refits every plate's stored prime tower when the scene reloads
(`GLCanvas3D::reload_scene`, `src/slic3r/GUI/GLCanvas3D.cpp:3597-3664`). The
refit writes the moved `wipe_tower_x`/`wipe_tower_y` values into the project
config and shows a relocation notice. The Ares web project route
(`PlaterSession::from_import_with_presets` → `slice_plater_with_profiles`)
currently only runs the CLI pre-slice fit (`plater/slice_tower_fit.rs`), so a
project whose stored tower no longer fits on the plate loads and then fails
slicing with "Prime tower is partially outside the printable area".

| Upstream | Behavior |
| --- | --- |
| `GLCanvas3D.cpp:3597-3664` | Per-plate reload fit: belt/printer/filament/timelapse/wrapping gate, by-object printable-instance gate, empty plate and footprint-depth gates, stored-position clamp and project-config write-back. |
| `PartPlate.cpp:3982-4034`, `estimate_wipe_tower_footprint` | Tower footprint size and resolved brim from the plate's own objects and the full config. |
| `PartPlate.cpp:4065-4155`, `estimate_wipe_tower_polygon` | Stored position kept, snapped or relocated; `WipeTowerRelocation` records whether it moved and whether it overlaps objects. |
| `GCode/WipeTowerEstimate.cpp:247`, `nearest_clear_wipe_tower_anchor` | Clear anchor when a relocated tower overlaps objects. |

## Ares destination

- Reuse the existing GUI-reload port `PlaterSession::shown_towers`
  (`crates/ares-core/src/plater/arrange_job/wipe_tower.rs`, already used by the
  GUI arrange job) instead of creating a second clamp implementation.
- `plater/slice_tower_fit.rs` exposes `reload_wipe_tower_positions`,
  `reloaded_tower_positions` and `edits_with_reloaded_towers`. They build the
  full tower config through the existing `tower_config` helper, compute IMEX
  zones once, and call `shown_towers` with the stored positions. A changed
  position is stored on the session (`wipe_tower`) so the scene layout, saved
  3MF, profile export and slicing edits all read the same values.
- `plater/session/import.rs` runs the fit after opening a project (and
  best-effort for the geometry import route); `plater/session.rs::
  load_with_profiles` runs it after profile placement; `ares-wasm::plater::
  layout` runs it before serializing the scene layout; `plater/slice.rs` and
  `plater/save.rs` carry the fitted positions even when slicing or saving
  happens before a layout refresh; layer-height profile edits use the same
  edits helper.
- The fit keeps the upstream gates exactly: classic tower suppressed on belt
  printers; `enable_prime_tower`; smooth timelapse or wrapping detection or
  more than one filament; by-object plates only when the printable instance
  count is exactly one; skip empty plates and footprints with `depth <= 0`;
  compare stored and clamped `float` positions with `EPSILON`; write the
  clamped `float` value back.

## Included and deferred

Included: saved-project session load, scene layout refresh after edits
(import, added objects, painting, filament count, plate edits), session
slicing, session save/export, and layer-height profile edits. The command-line
slice fit (`fit_slice_wipe_tower`) stays as it is; the session shares its
`Towers`/`shown_towers` primitives.

Deferred: the two `GLCanvas3D.cpp:3647-3661` notification messages. The web
shell has no tower-relocation notification surface (only load warnings and
slicing warnings), so the position is updated silently; a later UI slice can
add the notice channel when there is a place to show it.

## Profile overlay ordering

`Project::with_3mf_profiles` overlays the selected preset raw after applying
`PlaterEdits`; the selected full-config raw still holds the stored
`wipe_tower_x`/`wipe_tower_y`, so the reloaded session edit is reapplied to the
merged raw before user overrides run (matching `GLCanvas3D::reload_scene`
writing `project_config` after the project load). Without this the session
pitched a fitted tower that the merge had replaced.
