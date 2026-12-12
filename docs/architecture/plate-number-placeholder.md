# Formatted `plate_number` placeholder

Upstream publishes `plate_number` on the persistent placeholder
parser before any custom G-code runs
(`GCode.cpp:4042`), as
`ConfigOptionString(print.get_plate_number_formatted())`.
`Print::get_plate_number_formatted` (`Print.cpp:5693-5699`) is
`get_plate_index() + 1` (`PrintBase.hpp:526`) left-padded with
`'0'` to width two: plate one renders `01`, plate two `02`,
plate twelve `12`. The same helper feeds output filenames
(`Print.cpp:5659`), and stock presets use it in
`filename_format`, so the padded form is user-visible behaviour.

Ares binds the name once in the shared base config
(`placeholders::insert_runtime_placeholders`,
`gcode_emit/placeholders.rs:228`) as the constant string `"1"`,
for every plate. A template referencing `plate_number`
therefore renders `1` where upstream renders `01` (and `2`
where upstream slicing plate two renders `02`): one missing
`'0'` byte per render, with every other byte of the file
otherwise identical on the tracked single-plate fixture.

Fix: bind `plate_number` from the sliced plate index the
traversal already carries, formatted with the upstream
zero-padding rule. The project slice selects one plate at a
time (`Project::select_plate` sets
`Model::curr_plate_index`, `plate_selection.rs:65,163`), and
`Project::current_plate_index()` exposes that selection inside
`ares-core`, so no new selection state is introduced:
`placeholders.rs` formats
`traversal.project.current_plate_index() + 1` padded to width
two. Existing scaffolding at this site is just the constant
placeholder string; this slice replaces it with the upstream
helper's rule. No new pipeline stage is introduced.

Witnesses, whole-G-code comparison through the live CLI seam
in both Native lanes (official and seeded replay), against
tracked fixtures with a single-key variant:

- `tests/parity/sparse-pattern-solid-anchor/mk4-stock.3mf`: a
  `layer_change_gcode` template renders `pn=01` at every layer
  (22 renders). Sibling controls render unchanged:
  `[plate_name]` stays empty, `[current_filament_id]` stays `0`.
- `tests/parity/custom-gcode-overview/two-plates.3mf`: sliced
  with `--slice 2`, a `layer_change_gcode` template renders
  `pn=02` at every layer of plate two. This pins the index
  source to the sliced plate instead of the first plate.

Deferred: `initial_filament_id` /
`initial_no_support_filament_id` at `layer_change_gcode`
(bound only in the machine-start config today) and
`model_name` empty-versus-first-object-name derivation are
separate premises; they are not touched here.
