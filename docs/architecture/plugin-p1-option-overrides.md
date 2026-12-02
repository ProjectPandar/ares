# P1: Scoped plugin option overrides

Port option resolution after the [P1 core seam](plugin-p1-core-seam.md) and the
[final G-code hook](plugin-p1-gcode-post-process.md), before adding the Wasmtime
host. The three preset keys already round-trip as strings. Making them usable
by attached Rust hooks gives the host a typed contract to project rather than
letting a guest encoding define the contract. The accepted hook surface is
sufficient to exercise this through exported G-code, without a runtime or
changes to geometry or emission.

## Source and destination

Sources are relative to OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

| Upstream | Included behavior and Rust destination |
| --- | --- |
| `src/libslic3r/PrintConfig.cpp:1300–1313`, `PrintConfig.hpp:2069–2071`; `src/libslic3r/Preset.cpp:1393–1396,1582,1645,1757–1763` | Keep `print_plugin_config_overrides`, `printer_plugin_config_overrides`, and `filament_plugin_config_overrides` as separate empty-default strings. Reuse the registry and `options/{process_options/print_source,printer_options/remaining,filament_options/preset_source}.rs` under `crates/ares-core/src`. No new config keys, migration, CLI flags, or encoding. |
| `src/libslic3r/PresetBundle.cpp:5534–5542,5621–5627,5724–5735`, `PresetBundle::full_fff_config` | Read the effective print, printer, and scalar filament values. In a multi-filament full config, upstream copies scalar filament options from the first preset; Ares's `profiles/full_fff_config.rs::compose_filaments` does the same. Expose one filament-scope value from that effective field, not a value for each slot or nozzle. |
| `src/slic3r/plugin/PluginConfig.hpp:21–26`; `PluginConfig.cpp:43–74,108–123,131–135,165–169,331–350`, `CapabilityConfigEntry`, `CapabilityConfigDocument::from_entries`, and `parse_plugin_overrides` | Read the existing JSON array and look up its entries by identity. Add a resolver in `crates/ares-core/src/plugin/` called by the existing `PluginSliceSession`. Do not rewrite the stored strings. |
| `src/slic3r/plugin/PythonPluginInterface.hpp:18–27,39–50`; `PluginResolver.cpp:142`; `PluginConfig.cpp:402–423,490–515`, `PresetPluginConfigService::get_effective_config`, `capability_get_config`, and `capability_get_config_version` | Read the resolved override for the bound capability, not its display name. Borrow validated options alongside `HookInput` on `SlicingPipelineHook::run` in `crates/ares-core/src/plugin.rs`. This replaces the GUI/Python config accessor for slicing hooks without passing raw project config through the options argument. |

Resolve through the existing attached path in `project_slice/compensation.rs::prepare_post_compensation`,
after `project/effective_config` prepares the effective config and before the
first hook runs. Use the same selection order and manifest binding. Parse only
for a nonempty selection and only the scopes declared by selected capabilities.
No session means no plugin decoding, validation, or option allocation. Opening
a project and slicing with an empty selection do not resolve options either.

## Resolution and hook contract

- Extend a `PluginCapability` registration with its version and option
  declarations. Each declaration has a key, print/printer/filament scope, a
  typed default, a label and a tooltip. Support booleans, integers and finite
  numbers with optional inclusive bounds, strings, and string enums with
  explicit choices. Keys are unique within a capability and scope. Validate
  defaults and constraints for selected capabilities.
- An empty string or empty array contributes no overrides. Array entries use
  `plugin_key`, `capability`, `capability_type`, `plugin_version` and
  `cap_config`. Match the bound UUID (or the manifest name for a local reference
  with no UUID), capability name, and the `slicing-pipeline` type. The last
  entry for that identity wins in its own scope, as upstream. Consume that
  entry only if its version exactly matches the registration; absent or stale
  entries use the declared defaults. A missing `cap_config` is an empty object.
- Apply overrides only to declared keys in their own scope. Ignore unrelated
  identities and undeclared properties; their data remains in the project but
  is not included in the resolved options. Reject malformed JSON or a non-array
  document in a needed scope, a non-object `cap_config` on a matching entry, and declared
  values with a wrong type, out-of-range number, or unknown enum choice. Do
  not coerce types or mask invalid active configuration with defaults. Report
  the scope and, when known, capability and option key before invoking any
  hook or publishing bytes. The typed declaration, exact version match, and
  explicit slice error are Ares behavior under [ARD-0112](ard-0112-plugin-host.md)
  decision 8, not the upstream GUI's base-config lookup or error fallback.
- Give each hook read-only access to its resolved values by scope and key as
  part of its invocation. Keep the existing stage payloads, edits, and
  selection order. Resolve once per attached slice; a subsequent slice
  through the same session uses that slice's effective options.

Upstream routes print override changes to `posSlice` (`src/libslic3r/PrintApply.cpp:1646`,
`src/libslic3r/Print.cpp:484–505`). The current Ares session does not reuse
slicing checkpoints. When reuse is added, ARD-0112's invalidation rule applies
to the effective typed values, not the raw JSON formatting. This slice does
not add step caching. Separate per-filament-slot or per-object storage, the
GUI's untyped/global `config.json`, legacy untyped entries, preset editing and
pruning, version migration, host runtimes, hot reload, and embedded modules
remain out of scope. Existing Ares config fields remain the upstream storage
boundary; no separate options namespace or pipeline is introduced.

## Verification

1. Write failing public-API slice tests first. Use a synthetic 3MF with the
   upstream fields and registered Rust final hooks that emit comments from
   resolved options. Read those comments through the public plate export to
   verify scope separation, defaults, identity/version isolation, and updated
   values when slicing again with the same session.
2. Check that invalid active options abort a sink export before either hook
   invocation or byte publication. With the same malformed string and no
   attachment, or with an attachment and empty selection, export remains
   available. No runtime or Orca CLI is needed to assert the attached
   behavior: the Orca CLI installs no slicing plugin dispatcher.
3. Run fmt, native workspace and WASM clippy, and the focused plugin tests.
   Export the existing unattached fixture (same metadata and input) and
   compare the entire result with the pre-plugin baseline using `cmp` and
   SHA-256. Do not compare outputs of different input projects: the exported
   config comments can contain the original strings.
