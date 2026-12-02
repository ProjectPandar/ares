(module
  (memory (export "memory") 16)
  (data (i32.const 0) "{\22filament\22:{\22enabled\22:true},\22print\22:{\22mode\22:\227\22},\22printer\22:{\22mode\22:\22fast\22}}")
  (data (i32.const 128) "\0a; scoped options received\0a")

  (func (export "ares_alloc_v1") (param i32) (result i32)
    i32.const 1024)

  (func (export "ares_gcode_post_process_v1")
    (param $gcode i32) (param $len i32) (param $options i32) (param $options_len i32)
    (result i64)
    (local $i i32)
    (if (i32.ne (local.get $options_len) (i32.const 76)) (then unreachable))
    (block $matched
      (loop $compare
        (br_if $matched (i32.eq (local.get $i) (local.get $options_len)))
        (if (i32.ne (i32.load8_u (local.get $i))
                    (i32.load8_u (i32.add (local.get $options) (local.get $i))))
          (then unreachable))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $compare)))
    (memory.copy (local.get $options) (i32.const 128) (i32.const 27))
    (i64.or (i64.shl (i64.extend_i32_u (local.get $gcode)) (i64.const 32))
            (i64.extend_i32_u (i32.add (local.get $len) (i32.const 27))))))
