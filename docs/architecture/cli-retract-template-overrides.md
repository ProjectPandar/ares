# Filament retraction overrides in templates

## Scope

A filament retraction override reaches G-code template placeholders only when
`compute_filament_override_value` sees a difference from the previous print
config value.

## Upstream contract (v2.5.0)

- `PrintConfig.cpp:12356-12390` (`compute_filament_override_value`): clone the
  new machine option, apply the filament override at the filament map indices,
  and record the key in `filament_overrides` only when the result differs from
  `opt_old_machine`.
- `PrintApply.cpp:317` (`print_config_diffs`) passes the previous
  `m_config` option as `opt_old`; `Print.cpp:4733-4750` applies only the
  resulting `filament_overrides` to the placeholder parser. A filament
  override equal to the previous print config therefore does not replace the
  machine value in templates, while a changed override does.
- The same previous value is the option's default FullPrintConfig value.

## Ares destination

- `crates/ares-core/src/project_slice/gcode_emit/placeholders/retraction.rs`:
  compare each runtime retraction config value with the default
  `ProjectSettings`/`GCodeOptions` value and skip inserting it into the
  placeholder config when equal, leaving the config block's machine value.
  `retract_length` is not a config key: `GCode.cpp:3830` always sets
  `placeholder_parser().set("retract_length", print.config().retraction_length)`,
  so Ares inserts `retract_length` unconditionally from the effective runtime
  value (a filament override equal to its own default still changes
  `retract_length`, while the gated `retraction_length` placeholder keeps the
  machine/config-block value).

## Deferred

- Non-template runtime retraction behavior is unchanged.

## Verification

Native-backed tests compare complete G-code for a default-valued filament
retraction override and a changed one in both lanes.
