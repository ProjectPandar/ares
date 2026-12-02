;; From the repo root: wat2wasm crates/ares-plugin-host/tests/fixtures/prefix_scoped_mode.wat
;;   -o web/e2e/plugin-attachment-page/prefix-scoped-mode.wasm
;; The scoped-options JSON used by this fixture starts with
;; {"filament":{"enabled":true},"print":{"mode":"; byte 46 is the mode digit.
(module
  (memory (export "memory") 16)
  (data (i32.const 0) "; scoped mode 0\0a")

  (func (export "ares_alloc_v1") (param i32) (result i32)
    i32.const 1024)

  (func (export "ares_gcode_post_process_v1")
    (param $gcode i32) (param $len i32) (param $options i32) (param $options_len i32)
    (result i64)
    (if (i32.ne (local.get $options_len) (i32.const 76)) (then unreachable))
    ;; Use the allocator's unused prefix so the original G-code stays intact.
    (local.set $gcode (i32.sub (local.get $gcode) (i32.const 16)))
    (memory.copy (local.get $gcode) (i32.const 0) (i32.const 16))
    (i32.store8 offset=14 (local.get $gcode) (i32.load8_u offset=46 (local.get $options)))
    (i64.or (i64.shl (i64.extend_i32_u (local.get $gcode)) (i64.const 32))
            (i64.extend_i32_u (i32.add (local.get $len) (i32.const 16))))))
