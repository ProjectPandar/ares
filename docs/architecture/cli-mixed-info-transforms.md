# Mixed `--info` lists run the ordered transform loop

## Decision

Native loads every positional file into `m_models` and runs the ordered CLI
transform loop over every model (`OrcaSlicer.cpp:4909-5265`), regardless of
whether the formats match. `--info` then prints each object
(`OrcaSlicer.cpp:6335-6340`).

Ares' `cli_info` previously sent mixed lists through a per-model shortcut that
called `CliModel::object_infos` directly. That shortcut only applied ordered
transforms for saved/plain 3MF models, so rotations, scales, `--orient`, and
`--repair` had no effect on OBJ/AMF/DRC or mixed STL/non-STL lists.

## Ares boundary

Route every multi-input `--info` list through the same merged inspect loader
used by STL and single-mesh lists (`inspect_load::load_models` /
`load_cli_inspect_project_from_models`). That loader merges the models,
applies the ordered CLI transforms and orientation marks, and prints each
object with its source model path. Single saved/plain 3MF and single STL
inputs keep their existing paths.

## Verification

Parity tests compare Native and Ares stdout/stderr and output files for mixed
lists (`stl+obj`, `obj+stl`, `obj+obj`, `3mf+stl`, `stl+3mf`, `saved 3MF+stl`)
under `--rotate 30`, `--rotate-x 20`, `--scale 1.5`, `--orient 1`, and
`--repair` on an open OBJ.
