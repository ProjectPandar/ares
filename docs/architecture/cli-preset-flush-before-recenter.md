# Full flush-matrix preparation before the CLI bed recenter

Upstream authority: OrcaSlicer v2.5.0-beta `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`OrcaSlicer.cpp:3866-4022` runs the complete flush-table preparation with its
own condition before the old-plate-grid and bed-size recenter steps
(`:4447-4456,4602-4620`) and before `check_plate_wipe_tower` (`:4679ff`).
`Project::with_3mf_profiles` and `project_slice/state.rs::load_project_source`
call `project.prepare_cli_flush_matrix(&preparation, overrides)` before
`recenter_cli_once`; the latter consumes that prepared `Project::settings`,
so no separate "missing matrix only" helper is added. The later conditional
call in `project_slice/state/validation.rs` is removed.

That ordering also covers `shrink_to_new_bed == 2` with a prime tower: the
tower footprint measured in `profile_input/recenter.rs` uses the table built
from the loaded filament colours, so a lone `--filament-colour` override on a
Prusa MK4 single-extruder project (`interface-shells/two-region-prism.3mf`)
recenters with the same tower width as the original.

The clip is also the short `nozzle_volume_type` vector path of `:3950-3965`:
a saved vector shorter than the nozzle count does not broadcast into missing
nozzles. `options/flush_matrix/calculation.rs::dataset` returns dataset `0`
when a nozzle has no stored volume type, matching the oracle's unresolved
variant lookup (original header `371/225` rather than `270/150` for the
four-flush H2C fixture). A single CLI `--nozzle-volume-type "High Flow"` value
is not rejected before slicing; the typed vector is applied with the
upstream `get_at` first-entry fallback for printers with two or more heads.
