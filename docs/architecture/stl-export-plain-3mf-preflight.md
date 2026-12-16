# Plain-3MF STL export through the shared project loader

## Boundary and upstream behavior

This change aligns the unsliced STL export routes (`--export-stl` and
`--export-stls`) for plain 3MF archives with OrcaSlicer v2.5.0
(`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

A plain 3MF input reaches `CLI::export_models` (`src/OrcaSlicer.cpp:8332-8374`),
which enumerates `model.objects` and calls `Slic3r::store_stl`
(`:8358`). The archive reader does not impose an STL-only member allowlist or
an XML allowlist: `_BBS_3MF_Importer::_extract_model_from_archive`
(`src/libslic3r/Format/bbs_3mf.cpp:2038-2044`) reads
`Metadata/project_settings.config`, skips unknown and auxiliary archive
members in the final `else` branch (`:2125-2135`), and the XML importer accepts
the ordinary 3MF metadata/resources/build schema (including metadata and
auxiliary members). `Model::read_from_file` (`Model.cpp:531-554`) returns the
`is_bbl_3mf` result to the CLI.

`Ares` already has that tolerant plain-loader in
`crates/ares-core/src/project/export/geometry/load.rs`. The STL route instead
repeats a narrower preflight in `project/export_stl/geometry.rs::plain`: it
rejects every archive member outside `3D/3dmodel.model`, `_rels/.rels` and
`[Content_Types].xml` (`:173-182`), requires exactly one root relationship
(`:183-195`), and runs `check_plain_xml` (`:196`, `:271-334`) with strict
element/attribute allowlists and millimetre-only checks. Those checks reject
archive members accepted by `--export-3mf` and advanced XML accepted by the
shared loader.

### BBL-family placement

After loading, the CLI distinguishes BBL-family 3MF input for bed placement:

- `need_arrange` starts true (`OrcaSlicer.cpp:1545`). For a BBL-family 3MF,
  the load branch clears it (`:1759-1768`); the non-BBL branch sets it true
  and calls `ModelObject::ensure_on_bed` (`:1926`, `:1969-1979`).
- `--arrange` `0` clears `need_arrange`, `1` forces it (`:5051-5066`);
  arrangement runs only when `need_arrange` is true (`:5343-5346`).
- `--orient 1` marks objects for orientation (`:4973-5002`). Orientation calls
  `ModelObject::ensure_on_bed` (`Orient.cpp:625-635`) for oriented objects.

Therefore, for a BBL-family plain 3MF, default export (and `--repair`) keeps
the loaded object centered at the origin and ungrounded; `--arrange 1`
arranges XY without grounding Z; and `--orient 1` rotates and grounds Z without
arranging XY. Non-BBL plain 3MF keeps its existing load grounding and default
arrangement.

The CLI-to-core arrange decision must distinguish omitted/auto (`--arrange`
absent or values other than 0/1) from explicit `--arrange 1`. Use the existing
typed `CliArrangeMode::{Auto, Force, Disable}` rather than a boolean sentinel,
threaded through the arranged STL export entry points and `LoadSettingsSliceRequest`
placement: `Force` arranges, `Disable` never arranges, and `Auto` arranges
except for BBL-family plain inputs. The raw `--arrange 0` route remains raw,
with BBL-family grounding skipped there as well.

### Malformed embedded project settings

`bbs_3mf.cpp:2791-2810` extracts a nonempty `Metadata/project_settings.config`
to `model.get_backup_path() + "/_temp_3.config"` (`:2794-2796`) and calls
`config.load_from_json`. If parsing fails, `Config.cpp:1151-1171` logs the
`load_from_json: parse <path> got a nlohmann::detail::parse_error, reason = ...`
line, then `_extract_project_config_from_archive` records
`Error load config from json:<reason>` (`:2807-2810`), and loading continues
with defaults (`:2042-2044`, `OrcaSlicer.cpp:4255-4256`).

On the `--export-3mf` route only the export archive/result is observable (see
`3mf-plain-malformed-settings-export.md`). On the STL export routes Native
writes `00000.log` with the two lines above while still exiting 0 and writing
the STL. The log contains the run-local `_temp_3.config` path derived from the
process temp directory and model backup path (`OrcaSlicer.cpp:1335`,
`utils.cpp:1568`, `Model.cpp:1105-1114`). The STL export must emit the same
message content through `DiagnosticLog` (so `--debug 0` suppresses it,
`--logfile` redirects it, and tests normalize only the run-local path
components).

## Contract

1. `project/export_stl/geometry.rs::plain` removes the STL-only archive-member
   allowlist and `check_plain_xml`, and uses the shared project loader
   (`load_project`) for archive members, metadata, settings and model XML.
   Post-load checks retained here: printable/auto-drop instance, safe object
   leaf names, one volume and one instance per object, and the existing
   unit-conversion rules.
2. Plain 3MF loading reports BBL-family identity to STL placement. Non-BBL
   behavior is unchanged (grounded and arranged by default). BBL-family plain
   inputs are ungrounded and unarranged by default and with `--repair`;
   explicit `--arrange 1` arranges XY without grounding; `--orient 1` grounds
   through orientation. The plural route applies identical rules.
3. `export_stls_arranged` and
   `export_stls_arranged_with_unit_conversion` take the typed
   `CliArrangeMode` parameter from the CLI. No sentinel boolean is used to
   distinguish forced from default arrangement.
4. A nonempty embedded project-settings member whose JSON fails to parse logs
   the two Native-compatible records while export continues with default
   settings, writes the STL and exits 0. Empty/missing settings members do not
   produce these records.
5. The failed STL-write log path for empty object names follows upstream
   `output_filepath` (`OrcaSlicer.cpp:8440-8467`): it falls back to the absolute
   input path and appends `.stl`; `STL.cpp:43-57` ignores the `write_binary`
   failure. This is deterministic upstream behavior, not undefined behavior.
   The component/repeated-instance expansion that reaches the third split copy
   is covered by the stacked components change.

## Verification

Failing-first parity tests exercise all 27 single-object plain-3MF fixtures
under `tests/parity/three-mf-geometry-import` across the eight routes
(`export-stl`/`export-stls` × plain/arrange/orient/repair), comparing Native
and Ares exit codes, stderr, inventories, STL bytes and result reports in both
`official` and `seeded` lanes. Log comparison asserts the complete two-line
message content after normalizing only the run-local temp/backup path; the
failed-write path assertion is normalizable to the run root and canonical
`obj_3_<input>.stl` suffix. The existing plain controls and `--export-3mf`
invalid-plate/archive suites must remain unchanged.
