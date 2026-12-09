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
    run(gcode, args, false)
}

#[unsafe(no_mangle)]
unsafe extern "C" fn ares_perimeters_v1(
    paths: *const u8,
    paths_len: usize,
    args: *const u8,
    args_len: usize,
) -> u64 {
    let (paths, args) = unsafe {
        (
            std::slice::from_raw_parts(paths, paths_len),
            std::slice::from_raw_parts(args, args_len),
        )
    };
    run(paths, args, true)
}

fn run(input: &[u8], args: &[u8], perimeters: bool) -> u64 {
    let (source, rest) = read_field(args);
    let (integer_keys, options) = read_field(rest);
    let runtime = Runtime::new().unwrap();
    runtime.set_max_stack_size(128 << 10);
    let context = Context::full(&runtime).unwrap();
    context.with(|ctx| {
        let prepare: Function = ctx.eval(PREPARE_OPTIONS).unwrap();
        let options: Object = prepare.call((text(options), text(integer_keys))).unwrap();
        ctx.eval::<(), _>(source).unwrap();
        let (name, input) = if perimeters {
            ("perimeters", ctx.json_parse(input).unwrap())
        } else {
            (
                "gcodePostProcess",
                TypedArray::<u8>::new_copy(ctx.clone(), input)
                    .unwrap()
                    .into_value(),
            )
        };
        let hook: Function = ctx.globals().get(name).unwrap();
        let result: Value = hook.call((input, options)).unwrap();
        if result.is_undefined() {
            return u64::MAX;
        }
        if perimeters {
            let json = ctx
                .json_stringify(result)
                .unwrap()
                .unwrap()
                .to_string()
                .unwrap();
            assert!(json.len() <= 1 << 20);
            leak(json.into_bytes())
        } else {
            let result = TypedArray::<u8>::from_value(result).unwrap();
            let output = unsafe { result.as_bytes() }.unwrap();
            assert!(output.len() <= 24 << 20);
            leak(output.to_vec())
        }
    })
}

fn leak(output: Vec<u8>) -> u64 {
    let output = Box::leak(output.into_boxed_slice());
    ((output.as_ptr() as u64) << 32) | output.len() as u64
}

fn read_field(bytes: &[u8]) -> (&[u8], &[u8]) {
    let (head, tail) = bytes.split_first_chunk::<4>().unwrap();
    tail.split_at(u32::from_le_bytes(*head) as usize)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}
