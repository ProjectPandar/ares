# Saved-project STL export actions

Upstream reference: OrcaSlicer v2.5.0 (`OrcaSlicer.cpp`, `Model.cpp`,
`bbs_3mf.cpp`, `Format/STL.cpp`, `TriangleMesh.cpp`). Ares destination:
`crates/ares-core/src/project/export_stl/geometry/saved.rs`, the saved
entry points in `crates/ares-core/src/project/export_stl.rs`, and the CLI
request plumbing in `crates/ares-cli/src/export_stl.rs`.

## Admission and error order

`Model::read_from_file` loads a saved 3MF with
`LoadStrategy::LoadModel | LoadStrategy::LoadConfig | AddDefaultInstances`
(`OrcaSlicer.cpp:1751-1770`). After loading, an empty model raises
`"The supplied file couldn't be read because it's empty."`
(`Model.cpp:500-501`), including when the graph has no build objects. The
caller catches the exception, prints `<resolved input>: <message>` to stderr,
records the data-file error (`-6`, POSIX status 250), and exits before
creating an output directory or report (`OrcaSlicer.cpp:1998-2002`).

The application-version check runs after `read_from_file` returns
(`OrcaSlicer.cpp:1775-1780`), so an empty saved project reports the model
error first. Nonempty saved projects keep `-24` for a newer file version.

## Object names and the output filename

`Model::read_from_file` assigns the resolved positional input string to every
loaded object's `input_file` (`Model.cpp:505-511`). `CLI::output_filepath`
derives each STL name as `obj_<index>_<name>.stl`, using the object name and
falling back to `input_file` when the name is empty
(`OrcaSlicer.cpp:8475-8495`). Positional inputs are resolved to absolute,
component-collapsed paths while the process is still in the invocation
directory (`OrcaSlicer.cpp:8214-8216`, `utils.cpp:1577-1588`).

For an unnamed object the fallback therefore embeds a path containing
directory separators. `store_stl` always returns true
(`Format/STL.cpp:42-56`), while the binary writer logs
`its_write_stl_binary: Couldn't open <path> for writing` and returns without
writing (`TriangleMesh.cpp:1793-1797`). The output subdirectory is created
before the write attempt, the action continues, and a normal success report
is written.

## Saved-project transform options

The CLI applies transform options to the loaded model before STL export:

- `convert_unit`: infer meters or inches from the model's object volumes and
  scale the qualifying objects (`OrcaSlicer.cpp:4961-4972`,
  `Model.cpp:978-1041`). The conversion uses the existing saved-project unit
  inference and scale routine shared with 3MF export.
- `repair`: repair each volume at its argv position in the ordered transform loop (`OrcaSlicer.cpp:5246-5258`).
- `orient`: orient every loaded object (`OrcaSlicer.cpp:5268-5288`), reusing
  `apply_cli_orientation` on the saved project.
- `arrange`: an explicit forced arrange (`--arrange 1`) applies the saved
  project CLI arrangement (`OrcaSlicer.cpp:5051-5066`, `:5619-6093`,
  `:5964-6014`). Saved BBL projects leave the default arrange decision off
  (`:1768`), so an omitted arrange option or an auto value keeps the loaded
  placement. With replacement presets the project is composed through the
  saved export profile path before transforms; without presets the embedded
  project settings drive arrangement.

`Metadata/cut_information.xml` records cut identities and connectors
(`bbs_3mf.cpp:2317-2334`, `:7883-7944`). It does not change the model-part
geometry that STL export writes, so the sidecar and connector metadata are
accepted without refusal.

## Included

- Empty saved 3MF: model-read `-6` error, resolved-path stderr, no report.
- Unnamed and empty-name saved objects: filename fallback, failed-open log,
  empty output subdirectory, success report.
- Saved 3MF orient, forced arrange, convert-unit, repair, and cut-information
  input on the singular and plural export actions, with and without explicit
  presets.
- Direct and slice CLI routes share the same saved-project export routine.

## Deferred

- Saving a modified saved project back to 3MF is outside this action.
- Cut-connector editing and unsupported cut-family sidecars on other export
  actions remain governed by their own routes.
