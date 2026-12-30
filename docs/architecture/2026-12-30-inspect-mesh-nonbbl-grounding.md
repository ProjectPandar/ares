# `--inspect-mesh` grounds non-Bambu geometry imports

## Upstream boundary

`OrcaSlicer.cpp:1948-2018` loads non-BBL 3MF geometry in the plain-model
branch and calls `ModelObject::ensure_on_bed()` on every imported object
(`Model.cpp:1896-1921`). `ModelObject::ensure_on_bed(false)` shifts the
instance by the first instance's minimum Z only for auto-drop objects.

## Ares destination

`crates/ares-core/src/project_slice/inspect_project.rs` applied
`ensure_import_objects_on_bed()` only when the explicit `--ensure-on-bed`
option was set, and only after arrangement; non-BBL 3MF geometry imports
arrived as saved-first projects with their original `-5..5 mm` Z bounds and
`--inspect-mesh` reported the wrong `bbox_world`/`instance_offset` Z. The
builder now grounds non-BBL projects before CLI transforms and arrangement,
matching the upstream load branch; BBL-family saved projects keep their saved
instances.

Included: non-BBL geometry import grounding in `build_inspect_project`.

Deferred: explicit `--ensure-on-bed` behavior after arrangement is unchanged.

## Witness

`tests/parity/three-mf-geometry-import/{prusa-nonempty,prusa-empty,
other-unknown-project-config,other-empty,malformed-project-config,
other-nonempty}.3mf` with `--inspect-mesh`: Ares reported `bbox_world` Z
`-5..5` and `instance_offset` Z `0`; the reference grounds the cube to
`0..10` and offset Z `5`.
