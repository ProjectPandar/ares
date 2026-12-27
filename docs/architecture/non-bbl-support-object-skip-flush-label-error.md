# Non-BBL support_object_skip_flush label error

## Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`GCode::apply_print_config` (`src/libslic3r/GCode.cpp:8240`) initialises
`m_enable_exclude_object` from the effective `exclude_object` print option.
`GCode::do_export` (`:4248-4267`) only populates `m_label_objects_ids` for a
BBL printer in `CalibMode::Calib_None`, where it also forces
`m_enable_exclude_object = true`; non-BBL printers keep the configured value
and an empty label registry.

In `GCode::process_layer` (`:7480-7502`), the by-layer mask path runs when
`print_sequence == ByLayer`, `m_enable_exclude_object` is true, and
`support_object_skip_flush` is set. The mask collects label IDs from the
current extruder's live instances (and mixed-sublayer instances) into a sorted
unique set, clears `m_filament_instances_code` when the set is empty, and
otherwise encodes it with `_encode_label_ids_to_base64` (`:10416-10427`).
That encoder asserts the registry has fewer than 64 entries, looks up every
requested ID by lower_bound, and throws
`Slic3r::LogicError("Unknown label object id!")` when an ID is absent; an
empty bitset throws `"Label object id error!"`.

In the sequential by-object transition (`GCode.cpp:4676-4684`), when a tool
change is needed before the next object and `m_enable_exclude_object &&
support_object_skip_flush` is true, upstream encodes the incoming instance's
single labeled ID into `m_filament_instances_code` before `set_extruder`.
On a non-BBL printer the label registry is empty, so any nonempty mask throws
the same `Unknown label object id!` through `_encode_label_ids_to_base64`.
A single-filament by-object job takes the no-tool-change branch, leaves the
mask unset, and remains admitted.

On a non-BBL printer with `exclude_object=1` and
`--support-object-skip-flush=1` in by-layer mode, the nonempty skip set is
looked up in the empty registry. The exception reaches the CLI slice path
(`src/OrcaSlicer.cpp:6286-6291`): exit code 156, stdout
`run found error, return -100, exit...`, stderr `Unknown label object id!`,
`out/result.json` with `return_code` -100 and the generic slicing error string,
`00000.log` containing `found slicing or export error for partplate 1`, no
`out/plate_1.gcode`, and the input copy `saved.3mf` left byte-identical.

## Ares boundary

`crates/ares-core/src/project_slice/gcode_emit/layers.rs` gates
`filament_instances` on `state.tags.is_bbl()`, so a non-BBL printer with
`exclude_object` enabled and `support_object_skip_flush` set skips the mask
path and exports successfully. `object/label_inventory.rs::encode` assumes the
global inventory is always the registry and panics on an unknown ID instead of
reporting a slicing exception.

The fix computes the upstream condition separately from the BBL-only registry:
`enable_exclude_object` is true for BBL printers or when the print option
`exclude_object` is enabled. Both the by-layer skip-flush path and the
by-object transition's `changed_tool` branch use that condition, and the mask
encoder receives whether the registry is populated (`state.tags.is_bbl()`).
For a nonempty set on a printer with an unpopulated registry, or an ID missing
from a populated registry, the encoder returns `Unknown label object id!`; an
empty set clears the pending mask. The error is mapped through the existing
`SliceError::Slicing` export path with the plate index, layer height, wall
loops and sparse infill density, producing the upstream CLI failure and file
inventory before any plate G-code is published.

BBL header label inventory, individual object labels, layer envelopes, and
successful by-layer skip masks are unchanged. A by-object transition without
a tool change (including a single-filament job) does not set the mask and
remains admitted; a by-object job with a tool change before the next object
fails with the same label error when `exclude_object` and
`support_object_skip_flush` are enabled on a non-BBL printer.

## Controls and scope

Rows use the K1 witness save
(`585142f51a87f6a93ef90fdd794053715d1a6be7de8265f60bbdb661dccbe7e6`,
16061 bytes) and the CORE ONE plate fixture
(`803ea2d86b60ef44db35daf1f4e225d7ee204fad6099270e8fbbbeeb37e35cb5`,
17845 bytes). A row with `--support-object-skip-flush=1` must match Native's
failure inventory, exit status, stdout, stderr, diagnostic log and result report
on both official and seeded lanes. The two-boxes by-object witness
(`tests/parity/sequential-incoming-tool-prime/two-boxes.3mf`) with only
`--support-object-skip-flush=1` must match Native's failure inventory, exit
status, stdout, stderr, diagnostic log and result report. Control rows with
`--support-object-skip-flush=0` or
`--support-object-skip-flush=1 --exclude-object=0` on that witness, and the
single-filament K1/CORE ONE `--print-sequence "by object"` controls, must
continue to produce matching successful G-code with only the generator banner
normalised.
