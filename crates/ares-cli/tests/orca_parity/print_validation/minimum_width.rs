//! Print.cpp:1524-1556,1654-1671: unchanged stock minimum-width rejection inputs.
use std::fs;

use ares_core::{ConfigOverrides, GenerationMetadata, SliceError, SlicerContext};
use serde_json::{Value, json};

use crate::runner::{OrcaRunner, stages};

const ERROR: &str = "Line width too small";

macro_rules! stock_case {
    ($name:ident, $fixture:literal, $hash:literal, $label:literal, $overrides:expr) => {
        #[test]
        fn $name() {
            verify(
                $label,
                include_bytes!(concat!("../../../../../", $fixture)),
                $hash,
                $overrides,
            );
        }
    };
}

stock_case!(
    o4_cr10se_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-cr10se-0.2.3mf",
    "d2ee61aafbcdcc1309e4d647ceae8437b88730c2bf05bc1b1a833d8b5661c120",
    "stock/Creality/Creality CR-10 SE 0.2 nozzle",
    json!({"line_width":"0.19"})
);
stock_case!(
    o4_ender3_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-ender3-0.2.3mf",
    "64b1078d290227f33e133b275bf5f85d96aaeb3bf84ae7f147898c4eb01ebe8f",
    "stock/Creality/Creality Ender-3 0.2 nozzle",
    json!({})
);
stock_case!(
    o4_ender3pro_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-ender3pro-0.2.3mf",
    "d139349e4db217bc08eaecf6a2584186fb93637ed854d52b994ccf5a1ae81a06",
    "stock/Creality/Creality Ender-3 Pro 0.2 nozzle",
    json!({})
);
stock_case!(
    o4_ender3s1plus_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-ender3s1plus-0.2.3mf",
    "4de8e901f28ab9512a95f553ef2c8e6e082bcf09776a2775f2a171f42906b506",
    "stock/Creality/Creality Ender-3 S1 Plus 0.2 nozzle",
    json!({})
);
stock_case!(
    o4_ender3v3ke_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-ender3v3ke-0.2.3mf",
    "12bce451a996ed62d19056a292647e99f74548c5f02fd2d503b54dfe4651c1dc",
    "stock/Creality/Creality Ender-3 V3 KE 0.2 nozzle",
    json!({"line_width":"0.19"})
);
stock_case!(
    o4_ender3v3se_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-ender3v3se-0.2.3mf",
    "8bc16f77ea7594820f8fc78e648251465925f3ca0a8d54ac334d5b32ec243d1d",
    "stock/Creality/Creality Ender-3 V3 SE 0.2 nozzle",
    json!({"line_width":"0.19"})
);
stock_case!(
    o4_lk10_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-lk10-0.2.3mf",
    "63279a329ca1bb31f56a36aedd7fd0569ffdbc37e4ec8efdaddeed75110c41fb",
    "stock/LONGER/LONGER LK10 (0.2 nozzle)",
    json!({})
);
stock_case!(
    o4_lk10plus_0_2,
    ".generated-fixtures/tests/parity/validation/minimum-width-lk10plus-0.2.3mf",
    "edf4f49adae5be4250d5562686ff45e3990c0a1e55f7a154ad5f8a94ecb3d3bc",
    "stock/LONGER/LONGER LK10 Plus (0.2 nozzle)",
    json!({})
);

fn verify(label: &str, input: &[u8], expected_hash: &str, fields: Value) {
    assert_eq!(super::sha256(input), expected_hash);
    let directory = super::evidence_directory("o4-stock-");
    let path = directory.join("input.3mf");
    fs::write(&path, input).unwrap();
    let runner = OrcaRunner::from_env().unwrap();
    let oracle = runner.as_ref().map(|runner| {
        let output = directory.join("orca");
        fs::create_dir(&output).unwrap();
        let mut args = Vec::new();
        for (key, value) in fields.as_object().unwrap() {
            args.push(format!("--{}", key.replace('_', "-")));
            args.push(value.as_str().unwrap().to_owned());
        }
        args.extend([
            "--slice".to_owned(),
            "0".to_owned(),
            "--outputdir".to_owned(),
            output.to_str().unwrap().to_owned(),
            path.to_str().unwrap().to_owned(),
        ]);
        let error = stages::run(runner.bin(), args, stages::Stage::Slice, &directory).unwrap_err();
        let captured = error.captured.as_ref().unwrap();
        assert_eq!(
            captured.code,
            Some(if cfg!(unix) { 205 } else { -51 }),
            "{error}"
        );
        assert_eq!(captured.stderr, b"Line width too small\n", "{error}");
        assert!(!output.join("plate_1.gcode").exists());
        json!({"code":captured.code, "stderr":"Line width too small\n", "evidence":error.evidence})
    });
    let overrides = ConfigOverrides::from_json(fields.to_string().as_bytes()).unwrap();
    let validation = ares_core::validate_project_plate(input, None, &overrides);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let sliced = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        runtime.block_on(crate::runner::application::slice_project_plate_validated(
            input,
            GenerationMetadata::default(),
            None,
            &overrides,
            SlicerContext::new(0),
        ))
    }));
    let slice_report = match &sliced {
        Ok(Ok(gcode)) => {
            fs::write(directory.join("ares.gcode"), gcode).unwrap();
            json!({"status":"GENERATED", "bytes":gcode.len(), "sha256":super::sha256(gcode)})
        }
        Ok(Err(error)) => json!({"status":"ERROR", "error":error.to_string()}),
        Err(payload) => {
            json!({"status":"PANICKED", "error":payload.downcast_ref::<&str>().copied().or_else(|| payload.downcast_ref::<String>().map(String::as_str))})
        }
    };
    let validation_report = match &validation {
        Ok(()) => json!({"status":"VALIDATED"}),
        Err(error) => json!({"status":"ERROR", "error":error.to_string()}),
    };
    fs::write(directory.join("result.json"), serde_json::to_vec_pretty(&json!({
        "printer":label, "input_sha256":expected_hash, "expected_error":ERROR, "overrides":fields,
        "oracle":oracle, "ares_validation":validation_report, "ares_validated_slice":slice_report,
    })).unwrap()).unwrap();
    assert!(
        matches!(validation, Err(SliceError::Validate { message: ref text, .. }) if text == ERROR),
        "independent Print validation must match native; evidence: {}",
        directory.display()
    );
    assert!(
        matches!(sliced, Ok(Err(SliceError::Validate { message: ref text, .. })) if text == ERROR),
        "validated composition must match native; evidence: {}",
        directory.display()
    );
    assert!(!directory.join("ares.gcode").exists());
}
