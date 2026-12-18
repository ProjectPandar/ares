# Thumbnails CLI override does not rerun composite conversion

`thumbnails` is a `coString` option (`PrintConfig.cpp:8598-8603`). When a 3MF
or configuration JSON is loaded as a whole, `ConfigBase::load_from_json` runs
`handle_legacy_composite()` once before returning (`Config.cpp:1151-1154`);
the thumbnail composite in `PrintConfigDef::handle_legacy_composite`
(`PrintConfig.cpp:10046-10075`) parses `thumbnails` with
`GCodeThumbnails::make_and_check_thumbnail_list` and throws
`BadOptionValueException` on an invalid authored value (caught at
`Config.cpp:1166-1170`); otherwise it rewrites the authored value into the
canonical `WxH/EXT, ...` form. The embedded 3MF config is loaded through that
path (`Format/bbs_3mf.cpp:2806,2846`).

CLI overrides are applied later with `m_print_config.apply(m_extra_config,
true)` (`OrcaSlicer.cpp:4168`), followed by `normalize_fdm` (`:4226`) and
`validate(true)` (`:4277-4285`); no composite conversion runs on the merged
configuration. An invalid CLI string such as `--thumbnails census` therefore
reaches slicing unchanged for a BBL printer, whose G-code export writes the
config block instead of the non-BBL thumbnail parser branch
(`GCode.cpp:4310-4334`).

Ares already composite-normalizes the authored embedded raw settings during
load (`project/load.rs:224-230`, `raw_settings.rs:122-138`) before overrides
are merged. The refreshed project-settings decode
(`deserialize_project_builder_with_overrides`,
`project_deserialize.rs:59-67,119-121`) must therefore skip
`apply_thumbnail_composite` when the CLI overrides contain `thumbnails`; the
authored load-time validation and error stay intact, while the CLI override
value is accepted as a plain string like Native.

The loaded-range validation view (`options/validation/loaded.rs:257-325`)
likewise decodes a typed `SliceOptions` from the merged raw map. `SliceOptions`
deserialization normally runs `handle_legacy_composite` (`options/legacy.rs:49-58`),
which would repeat thumbnail validation on the CLI override; that validation
view must apply only `handle_legacy` normalization and skip composite
conversion, since authored composites already ran during load and upstream
`validate(true)` does not rerun them.
