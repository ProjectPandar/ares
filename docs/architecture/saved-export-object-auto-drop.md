# Preserve object auto-drop on saved 3MF export

A saved project exported with `--export-3mf` must retain each object's
`auto_drop` flag in `Metadata/model_settings.config`. A disabled flag lets
objects keep their vertical placement during later edits.

## Object state

OrcaSlicer reads the optional object attribute at `bbs_3mf.cpp:4502`.
It takes precedence over legacy build items, where any disabled item
turns auto-drop off for the object (`:4131-4132` and `:2263-2288`).
The default is enabled (`Model.hpp:405`). On save the writer emits the
object's current boolean as `0` or `1` (`bbs_3mf.cpp:8312-8313`).

Ares stores the loaded object attribute on its instances. The saved
object projection in `project/export/saved.rs` should read the first
instance's flag, as `project/export/scene.rs` does. The XML writer already
emits the projected value. Loading, transform checks, and the defaults
for newly created objects stay unchanged.

## Verification

Use the planar-cut projects `align-z-two-objects.3mf` and
`align-centerz-distributez-three-objects.3mf`. Each object has auto-drop
disabled. In memory, shorten only the four-entry `nozzle_diameter` to
one entry so both exporters reach the saved writer. Leave the model,
object settings and build items intact.

For each project, pass identical copies of the edited archive to live
Native and Ares in both lanes. Compare their exported archive members.
Use the existing saved multi-object comparison for the variable ordering
of split meshes and complete object records. All five object flags must
remain disabled. Existing saved multi-object cases cover enabled flags.
