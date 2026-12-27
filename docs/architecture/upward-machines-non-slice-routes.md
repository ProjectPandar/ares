# Upward machines on every saved-project route

`OrcaSlicer.cpp:2820-2842,3005` publishes `upward_compatible_machine`
before value validation (`:4272-4283`) and before non-slice export/inspect
success reports. W39's P2 change keeps the list across `--info` validation
refusals and saved project refresh; this slice reuses that recorded upward
source on the remaining routes:

- `export_stl/saved.rs` carries the selected upward machine list on
  `InvalidValuesInProject` from project refresh and unsliced STL export.
- `export_3mf/errors.rs` keeps the report on unsliced `InvalidValuesInProject`
  refusals.
- `settings_export.rs` computes and carries the upward list on catalog and
  refresh value refusals instead of clearing it.
- `dispatch.rs` fills the saved-project upward list before writing a success
  result for actions such as `--uptodate` that do not slice or export.

The shared helper remains `compatible_machine::admitted_upward/project_upward`
so these routes do not add a second resolution path.
