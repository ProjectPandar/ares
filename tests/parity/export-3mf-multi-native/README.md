# Recorded Native two-file `--export-3mf` archives

These archives and `result.json` files are recorded from successful Native 2.5.0
runs with two 3MF inputs. They replace live Native two-file calls in the parity
tests because Native 2.5.0 has a race in `CLI::run`'s `m_models` vector
reallocation: copying the first `Model` with `assign_copy(const Model&)` drops
`backup_path`, and the old model's background `RemoveBackup` task races the
merge's `get_backup_path()` cleanup (`boost::filesystem::remove: Directory not
empty "3D"`). Native aborts intermittently (16/48 observed) and varies only
parallel object-member/object-id order between successful runs.

The tests run Ares on the same two input files with the same command line and
compare the complete archive (including `source_file`, `source_object_id`,
`identify_id`, names) and `result.json` against these fixtures.

Commands (cwd contains `a.3mf` and `b.3mf`):

- `arrange-multi-plain.3mf`: `a.3mf = plain.3mf`, `b.3mf = plain_b()`,
  `orca-slicer --arrange 1 --export-3mf out.3mf a.3mf b.3mf`
- `orient-multi-plain.3mf`: same inputs,
  `orca-slicer --orient 1 --export-3mf out.3mf a.3mf b.3mf`
- `embedded-second.3mf`: `a.3mf = plain.3mf`, `b.3mf = plain_b_embedded(...)`,
  `orca-slicer --export-3mf out.3mf a.3mf b.3mf`
- `embedded-second-arrange.3mf`: same inputs,
  `orca-slicer --arrange 1 --export-3mf out.3mf a.3mf b.3mf`
- `multi-instance-second.3mf`: `a.3mf = plain.3mf`, `b.3mf = plain_b_two()`,
  `orca-slicer --export-3mf out.3mf a.3mf b.3mf`

`plain.3mf` is `tests/parity/export-stl-plain-raw/plain.3mf`; the `b.3mf`
variants are produced by `plain_multi_support.rs`.
