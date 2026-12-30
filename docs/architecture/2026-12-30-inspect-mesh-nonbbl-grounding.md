# Non-Bambu first 3MF grounding lives in the shared loader

## Upstream boundary

`OrcaSlicer.cpp:2005-2017` grounds every object loaded from a file that is not
from the Bambu family (`ModelObject::ensure_on_bed`), after the file's
objects are loaded and before later action-specific transforms. The same
loader also seeds plain-source provenance for those objects (`Model.cpp`
source tracking used by `--info`/save paths).

## Ares destination

`CliModel::first_open_project` is the single constructor for the first
non-Bambu 3MF that is already open. It calls
`project.ensure_import_objects_on_bed()`, seeds plain source provenance, sets
`source_model_path`, and returns `CliModel::Saved`. Both load doors use it:

- `crates/ares-core/src/project/domain/multipart/cli_stl.rs`
  (`plain_3mf_selected`, first non-Bambu branch) replaces its inline grounding
  and provenance calls with `Self::first_open_project`.
- `crates/ares-cli/src/first_3mf/take.rs` (`take_first_model`) uses
  `CliModel::first_open_project` for every already-open non-Bambu project;
  Bambu-family saved projects keep the ungrounded saved path.

`build_inspect_project` no longer contains any grounding step. The already-open
preloaded doors in `inspect_load.rs`, `cli_info.rs` and
`inspect_project.rs` also wrap their first project with
`CliModel::first_open_project`. `--info`, `--inspect-paint` and `--assemble`
therefore share the same loader behavior as `--inspect-mesh`.

## Witness

`three-mf-geometry-import/{prusa-nonempty,prusa-empty,
other-unknown-project-config,other-empty,malformed-project-config,
other-nonempty}.3mf` with `--inspect-mesh`, plus `--info` and
`--inspect-paint` on `prusa-nonempty.3mf`, now compare their complete stdout
byte-for-byte through `cli_inspect_mesh.rs::compare_summary` /
`compare_flag_summary` (same input path, so `sources` is equal).
