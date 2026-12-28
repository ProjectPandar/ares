# `--inspect-mesh`: non-Bambu first 3MF settings and grounding

Upstream `OrcaSlicer.cpp:1759-1768` treats a first BBL-family 3MF as a saved
project (`is_bbl_3mf`): it keeps the loaded plate positions and does not set
`need_arrange`. The other branch at `:1924-1979` is used for a plain/foreign
3MF (and other geometry inputs): it sets `need_arrange = true`, calls
`ModelObject::ensure_on_bed()` for every object (`:1978`), and still merges the
embedded config into `m_print_config` (`:1994-1996`). `MeshInspect.cpp:43-46`
reports `bbox_world = instance_bounding_box(0)` and `instance_offset =
instances.front()->get_offset()`, so both the grounding and the loaded bed
settings are visible in the JSON.

Ares' `inspect_project.rs::build_inspect_project` used
`saved_first = merged.merged_saved_first || merged.documents().bbl_family_3mf`
both to choose whether to keep the merged project and to skip auto-arrange.
For a non-Bambu first 3MF carrying `project_settings.config` or plate records,
`CliPresetProject::is_plain_3mf()` is false, so `inspect_load` already
composed the project (`saved_refreshed = true`), but `build_inspect_project`
then took the "fresh model" path because `bbl_family_3mf` and
`merged_saved_first` were false. It replaced the embedded settings with
default settings and never grounded plain geometry unless `--ensure-on-bed`
was passed. Six `three-mf-geometry-import` fixtures therefore reported
`instance_offset.z = 0` and `bbox_world` Z `-5..5` instead of native's `0..10`
(`z = 5`); `cli-arrange-copies/fa-n2sup.3mf` arranged on the default bed
instead of its embedded 220x220 bed.

Fix: preserve the merged project when `saved_first || options.saved_refreshed`;
call `ensure_import_objects_on_bed()` for the non-BBL branch before validation,
transforms and arrangement; keep `saved_first` (not `saved_refreshed`) for the
auto-arrange skip so non-BBL projects still set `need_arrange` like upstream.
