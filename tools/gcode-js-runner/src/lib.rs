use rquickjs::{Context, Function, Object, Runtime, TypedArray, Value};

const PREPARE_OPTIONS: &str = r#"
(text, integerKeys) => {
    delete globalThis.Date;
    delete globalThis.Temporal;
    delete globalThis.SharedArrayBuffer;
    delete globalThis.Atomics;
    delete globalThis.WeakRef;
    delete globalThis.FinalizationRegistry;
    delete Math.random;
    const options = JSON.parse(text);
    for (const [scope, key] of JSON.parse(integerKeys)) {
        options[scope][key] = BigInt(options[scope][key]);
    }
    return options;
}
"#;

#[unsafe(no_mangle)]
extern "C" fn __rquickjs_host_now_us() -> f64 {
    0.0
}

#[unsafe(no_mangle)]
extern "C" fn ares_alloc_v1(len: usize) -> *mut u8 {
    Box::leak(vec![0; len].into_boxed_slice()).as_mut_ptr()
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ares_gcode_post_process_v1(
    gcode: *const u8,
    gcode_len: usize,
    args: *const u8,
    args_len: usize,
) -> u64 {
    // The host filled both ranges in the allocation owned by this instance.
    let (gcode, args) = unsafe {
        (
            std::slice::from_raw_parts(gcode, gcode_len),
            std::slice::from_raw_parts(args, args_len),
        )
    };
    let (source, rest) = read_field(args);
    let (integer_keys, options) = read_field(rest);
    let runtime = Runtime::new().unwrap();
    runtime.set_max_stack_size(128 << 10);
    let context = Context::full(&runtime).unwrap();
    context.with(|ctx| {
        let prepare: Function = ctx.eval(PREPARE_OPTIONS).unwrap();
        let options: Object = prepare.call((text(options), text(integer_keys))).unwrap();
        ctx.eval::<(), _>(source).unwrap();
        let hook: Function = ctx.globals().get("gcodePostProcess").unwrap();
        let gcode = TypedArray::<u8>::new_copy(ctx.clone(), gcode).unwrap();
        let result: Value = hook.call((gcode, options)).unwrap();
        if result.is_undefined() {
            return u64::MAX;
        }
        let result = TypedArray::<u8>::from_value(result).unwrap();
        // Shared memory is unavailable and no JS executes during the copy.
        let output = unsafe { result.as_bytes() }.unwrap();
        assert!(output.len() <= 24 << 20);
        let replacement = Box::leak(output.to_vec().into_boxed_slice());
        ((replacement.as_ptr() as u64) << 32) | replacement.len() as u64
    })
}

fn read_field(bytes: &[u8]) -> (&[u8], &[u8]) {
    let (head, tail) = bytes.split_first_chunk::<4>().unwrap();
    tail.split_at(u32::from_le_bytes(*head) as usize)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}
