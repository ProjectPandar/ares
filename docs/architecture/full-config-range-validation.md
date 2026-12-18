# FullPrintConfig range validation

`DynamicPrintConfig::validate` (`PrintConfig.cpp:10677-10694`) builds a
`FullPrintConfig` from the defaults, copies the dynamic configuration into it
with `fpc.apply(*this, true)` (`Config.hpp:2802-2807`, `Config.cpp:484-520`),
and runs the generic numeric loop (`PrintConfig.cpp:12618-12662`) over the
resulting `fpc.keys()`. Keys that are not static members of
`PrintObjectConfig + PrintRegionConfig + PrintConfig` are dropped by the
`ignore_nonexistent` apply and therefore never reach the range loop:
`ironing_expansion` is a registry/UI key (`PrintConfig.cpp:5248-5258`) with no
`FullPrintConfig` member, and the legacy dynamic `extruder` selector
(`PrintConfig.cpp:2798`) is likewise absent from it.

Legacy `extruder` is normalized only after the CLI overrides are applied to the
loaded configuration (`OrcaSlicer.cpp:4168,4226`): `normalize_fdm` /
`normalize_fdm_1` (`PrintConfig.cpp:10350-10378`, `10428-10452`) spread a
non-zero extruder index into the six `*_filament_id` keys, which are
`FullPrintConfig` members and are validated at the loaded stage
(`OrcaSlicer.cpp:4277-4285`). A `-1` selector therefore passes CLI validation
and fails the loaded range check on those six keys.

Ares carries `FullPrintConfig` membership on each registry definition as
`full_config_default` (`options/registry.rs`). `collect_range_errors`
(`options/validation/loaded.rs`) must skip every definition whose
`full_config_default` is false, on both the CLI and loaded validation paths;
the existing dynamic filament-override exemption remains. CLI setup values
that fail lexical decoding are rejected before the validation map in
`ConfigOverrides::from_cli_json`; the CLI validation projection only consumes
already-decoded tokens and does not turn a decode failure into a semantic
diagnostic.
