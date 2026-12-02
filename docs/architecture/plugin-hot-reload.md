# Native hot reload for final G-code

This is the native half of [ARD-0112 decision 5](ard-0112-plugin-host.md), following the [Worker witness](plugin-worker-hot-reload.md). OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) invalidates affected steps in `src/libslic3r/PrintApply.cpp:1646–1656`, `Print.cpp:484–505,666–672`, and `PrintObject.cpp:1875–1917`. `src/slic3r/GUI/PostProcessor.cpp:266–331,502–510` consumes the completed G-code export on a working file. The native adapter uses `ares-core::ResidentProjectSlice` to retain that step's pristine input via the existing saved-CLI 3MF path. The existing `ares slice` and Worker APIs remain unchanged. This slice does not add hosted hooks, a JS resident attachment, preset refresh, STL input, all-plates slicing, or archive export.

## CLI protocol

`ares ares-slice-session PROJECT.3mf [--plate N] [--resources-dir DIR] [--ares-wasm-plugin FILE --ares-plugin-declaration FILE]` owns a snapshot of one embedded 3MF, its plate (first by default), and the same original-machine and catalog inputs as the embedded one-shot CLI path. The optional attachment flags are the existing Wasm pair. Relative paths resolve from the process's working directory. stdin and stdout use JSON Lines; G-code goes only to the requested file. The CLI flushes each event before continuing. After startup it emits `{"event":"ready"}`. Commands are serialized:

| Request | Response |
| --- | --- |
| `{"command":"slice","output":"plate.gcode","overrides":{}}` | After successful capture and before selection or reuse, `{"event":"slice-started","pluginRevision":null}` (or the captured SHA-256). On success, `{"event":"sliced","pluginRevision":null,"pristineExport":"built"}` (or `"reused"`). Overrides are optional and use the same serialized option map as `--overrides`. |
| `{"command":"configure","wasm":"guest.wasm","declaration":"guest.json"}` | `{"event":"configured","pluginRevision":null}` (or the last accepted revision). Installs the watched paths; admits their content at the next slice boundary. |
| `{"command":"detach"}` | `{"event":"detached","pluginRevision":null}`. Drops the watcher and clears the attachment for the next slice; no active slice is affected. |
| `{"command":"close"}` | `{"event":"closed"}` followed by exit zero. EOF also ends the session. |

A request failure returns `{"event":"error","message":"…","pluginRevision":null}` with the last accepted revision or `null`, and the session remains open. On a guest trap this is the revision captured by that slice. Failures before capture do not emit `slice-started`. The adapter atomically stages and replaces regular-file destinations with the existing CLI sink. It commits a new checkpoint only after successful publication.

## Native change detection

`ares-plugin-host` watches both parent directories while a pair is configured (one watch when both files share a parent). In-place writes and atomic replacement may produce coalesced events. Watch notifications mark the pair dirty; they never enqueue or mutate a slice. At slice start, take two matching bounded byte reads of the pair and compare its revision with the accepted one. Content comparison is authoritative even if events are missed or writes preserve file size. Revision is the same length-framed `ares-gcode-attachment-v1` SHA-256 as the Worker. An unchanged pair reuses its admitted module. A changed pair becomes visible only after admission and compilation from the captured bytes. File I/O errors, disagreement between reads, and invalid candidates preserve the previous accepted revision and fail before publication. Writers updating both files must complete both writes before requesting the new revision; independent paths are not a filesystem transaction.

The current declaration and typed overrides are resolved per request. Match validated overrides to reuse the pristine export, as in the accepted Worker slice: changing option or selection overrides can affect the config block or visible custom-template values and rebuilds that export. Detaching with unchanged effective unselected inputs can reuse it; a selected capability cannot run until a guest is attached or selection is cleared. The reported revision is independent of resolved option values.

## Acceptance

Through the CLI, compare resident output and revision to clean one-shot slices after atomically replacing a module, editing it in place at the same size, and updating a declaration in a different parent directory. Use the flushed start signal to replace a file after capture without sleeps. Exercise a mismatched pair read, disappearance, malformed admission, and a valid guest trap; verify preservation of the destination and accepted revision as applicable, repair on the same session, and checkpoint reuse on unchanged overrides. Show the scoped option change under the same revision, independent export invalidation on an ordinary override, and byte identity after detachment and selection clearing. Record G-code, hashes, session events and process exit. The deterministic inter-read witness uses a Linux FIFO to synchronize the writer, not an injected hook.
