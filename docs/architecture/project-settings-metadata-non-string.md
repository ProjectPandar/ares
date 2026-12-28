# Non-string preset metadata ends a config JSON load

## Boundary and authority

`ConfigBase::load_from_json` (`Config.cpp:939-980`, `:1156-1170`) handles the
preset metadata keys before ordinary options. Every metadata value is passed
to `key_values.emplace(key, it.value())`, whose nlohmann conversion to
`std::string` throws for a number, boolean, null, array or object. The generic
catch records the reason and returns `-1`, so the key loop stops at the failing
metadata key:

- keys sorted before it keep the values they had already loaded;
- the failing key and all later keys stay absent/default;
- `handle_legacy_composite()` (`:1153`) and the `is_project_settings` block
  (`:1078-1147`) do not run;
- `is_custom_defined` (`:945-947`) is skipped without any type check.

For project settings, the 3MF reader records the load error and continues with
the partially loaded config (`Format/bbs_3mf.cpp:2806-2810`); the later CLI
slice then observes the keys that were never loaded. For preset files,
`load_config_file` (`OrcaSlicer.cpp:2217-2221`) returns
`CLI_CONFIG_FILE_ERROR` (-5) with no stderr line when `load_from_json` sets a
reason.

## Ares boundary and rule

Project settings: `ProjectSettingsRaw::from_embedded_json` reaches
`options/json_deserialize/substitutions.rs::load_embedded_values`. Metadata
keys are matched ASCII case-insensitively through the dedicated metadata
helper before `option_definition`. A string value is retained untouched for
the typed metadata builder. A non-string value stops the loop before that key,
retains only keys strictly before it, and records the load interruption so
`normalize_loaded_composites` and the derived `different_settings_to_system`
update are skipped. This also keeps the last sorted key `version` from running
the thumbnail composite conversion, matching the original spacing of
`thumbnails`.

Preset files: `sanitize_preset_document` rejects non-string metadata with the
same load-failure boundary; `profiles/load_settings.rs::parse_file` maps that
failure to `PresetFileFailure::NoMessage` (silent exit family -5). This covers
`from`, `name`, `version`, `type`, `url`, `setting_id`, `filament_id`,
`description`, `instantiation` and `renamed_from`; `is_custom_defined` is still
ignored regardless of type.

## Failure model

Returning success after dropping a scalar metadata value, hard-failing with a
Rust error instead of the partial load, retaining keys at or after the failing
key, running composite conversions on an aborted load, or printing a stderr
message for a preset config load failure all diverge from Native.
