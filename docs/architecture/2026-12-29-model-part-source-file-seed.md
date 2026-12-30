# Model-part source file seeding on load

`bbs_3mf.cpp:2361-2375` walks every loaded object/volume after a 3MF read
and, for a `MODEL_PART` whose `source.input_file` is empty, fills
`source.input_file` with the opened archive filename, plus the object and
volume indices when unset. `Project::seed_missing_part_sources` is this rule.
It runs wherever a whole 3MF is taken over with its sources:

- `load_project_from_archive`, for an archive of the BBL family or with
  `Metadata/model_settings.config`;
- `import_archive`, the assemble package, and the window session
  (`plater/session.rs`), for every 3MF.

It does not run when the command line loads a plain 3MF. There an empty
`source_provenance.input_file` means "not given in the file": the export
reads it that way and writes the file name, the indices and the source
offsets itself (`project/export/geometry/load/build.rs`). Filling only the
name at load would make the export write zero offsets.

The mixed BBL-plain-plus-STL regression compares the complete exported archive.
