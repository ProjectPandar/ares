# CLI loose printer preset compatibility and machine switch

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):
`OrcaSlicer.cpp:2289-2304,2922-2988,3000-3004` resolves a loaded machine
preset's system name (`from == "system"` uses the preset name, otherwise
`inherits`) and decides a printer switch only when the embedded process is not
compatible with the loaded machine via `is_compatible_with_printer`
(`Preset.cpp:987-996,940-972`). A user machine with no parent has an empty
system name, which `is_compatible_with_printer` accepts for a non-empty
process list (`:968`).

## Rust destination

`crates/ares-core/src/project/domain/profile_input/overlay.rs::machine_switch`
now evaluates `retained_process_compatible` from
`project_slice/compatibility.rs` using the loaded machine's raw config and
`PresetDescriptor::system_name` instead of comparing printer names or scanning
the embedded list. The switch state only affects `(auto)` process renaming and
the appended `print_compatible_printers` entry; the `-17` adjudication keeps
using the same compatibility helper. The `(auto)` rename writes scalar
`print_settings_id` (upstream `OrcaSlicer.cpp:3051`), not a vector with an empty
tail.

## Verification

`crates/ares-cli/tests/orca_parity/cli_loose_printer_switch.rs` compares Native
and Ares output for loose presets with/without `inherits`, same/other printer
name, saved 3MF and STL.
