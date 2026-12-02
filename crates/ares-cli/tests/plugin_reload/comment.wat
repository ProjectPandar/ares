(module
  (memory (export "memory") 16)
  (data (i32.const 128) "\0a; guest A mode 0\0a")

  (func (export "ares_alloc_v1") (param i32) (result i32)
    i32.const 1024)

  (func (export "ares_gcode_post_process_v1")
    (param $gcode i32) (param $len i32) (param $options i32) (param $options_len i32)
    (result i64)
    (local $mode i32)
    (if (i32.ne (local.get $options_len) (i32.const 49)) (then unreachable))
    (local.set $mode (i32.load8_u offset=32 (local.get $options)))
    (memory.copy (local.get $options) (i32.const 128) (i32.const 18))
    (i32.store8 offset=16 (local.get $options) (local.get $mode))
    (i64.or (i64.shl (i64.extend_i32_u (local.get $gcode)) (i64.const 32))
            (i64.extend_i32_u (i32.add (local.get $len) (i32.const 18))))))
