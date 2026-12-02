use crate::{
    artifacts,
    case_support::cli_compatible_expression_group::stage_installed_cli,
    golden,
    runner::{
        OrcaRunner,
        stages::{self, Stage},
    },
};
use std::{fs, process::Command};

fn compare(name: &str, project: &[u8], heads: &str, volumes: &str, speeds: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let folder = tempfile::Builder::new()
        .prefix(name)
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    fs::write(folder.join("input.3mf"), project).unwrap();
    let args = ["--slice", "1", "--outputdir", "native", "input.3mf"];
    fs::create_dir(folder.join("native")).unwrap();
    let native = stages::run(runner.bin(), args.map(str::to_owned), Stage::Slice, &folder);
    let ares = stage_installed_cli(&folder);
    fs::create_dir(folder.join("ares")).unwrap();
    let result = Command::new(ares)
        .args(["--slice", "1", "--outputdir", "ares", "input.3mf"])
        .current_dir(&folder)
        .output()
        .unwrap();
    fs::write(folder.join("ares.stdout"), &result.stdout).unwrap();
    fs::write(folder.join("ares.stderr"), &result.stderr).unwrap();
    fs::write(
        folder.join("ares.exit"),
        format!("{:?}\n", result.status.code()),
    )
    .unwrap();
    if heads.is_empty() {
        let error = native.expect_err("Native should reject the bridge width");
        assert!(
            error.input_rejection("bridge_line_width"),
            "{error}; {folder:?}"
        );
        assert_eq!(result.status.code(), Some(238), "{folder:?}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(stderr.contains(
            "bridge_line_width: Bridge line width must not exceed nozzle diameter: 0.600000"
        ));
        for producer in ["native", "ares"] {
            let output = folder.join(producer);
            let report: serde_json::Value =
                serde_json::from_slice(&fs::read(output.join("result.json")).unwrap()).unwrap();
            assert_eq!(report["return_code"], -18, "{producer}; {folder:?}");
            assert_eq!(report["plate_index"], 0, "{producer}; {folder:?}");
            assert!(
                !output.join("plate_1.gcode").exists(),
                "{producer}; {folder:?}"
            );
        }
        return;
    }
    native.unwrap_or_else(|error| panic!("{error}; {folder:?}"));
    assert!(
        result.status.success(),
        "Ares {:?}; {folder:?}",
        result.status
    );
    let reference = fs::read_to_string(folder.join("native/plate_1.gcode")).unwrap();
    let actual = fs::read(folder.join("ares/plate_1.gcode")).unwrap();
    assert!(reference.contains(&format!("; filament_map = {heads}\n")));
    assert!(reference.contains(&format!("; filament_volume_map = {volumes}\n")));
    assert!(reference.contains(&format!("; filament_max_volumetric_speed = {speeds}\n")));
    assert!(reference.contains("; prime_tower_skip_points = 0\n"));
    let dual = heads == "1,2";
    for command in ["T0", "T1", "; WIPE_TOWER_START"] {
        assert_eq!(
            reference.lines().any(|line| line == command),
            dual,
            "{command}; {folder:?}"
        );
    }
    let consumption = reference
        .lines()
        .find_map(|line| line.strip_prefix("; filament used [mm] = "))
        .unwrap();
    assert_eq!(consumption.split(',').count(), if dual { 2 } else { 1 });
    assert!(
        consumption
            .split(',')
            .all(|value| value.trim().parse::<f64>().unwrap() > 0.0)
    );
    golden::compare_ordered_bytes_generator_only(reference.as_bytes(), &actual)
        .unwrap_or_else(|error| panic!("{error}; {folder:?}"));
}

macro_rules! stock_case {
    ($name:ident, $file:literal, $heads:literal, $volumes:literal, $speeds:literal) => {
        #[test]
        fn $name() {
            compare(
                stringify!($name),
                include_bytes!(concat!(
                    "../../../../tests/parity/h2c-stock-nozzles/",
                    $file,
                    ".3mf"
                )),
                $heads,
                $volumes,
                $speeds,
            );
        }
    };
}

stock_case!(h2c_02_uses_left_head, "02-left", "1", "0", "2");
stock_case!(h2c_02_uses_right_head, "02-right", "2", "0", "2");
stock_case!(
    h2c_02_switches_heads_with_tower,
    "02-dual",
    "1,2",
    "0,0",
    "2,2"
);
stock_case!(h2c_06_uses_left_head, "06-left", "1", "0", "30");
stock_case!(h2c_06_uses_right_head, "06-right", "2", "0", "30");
stock_case!(
    h2c_06_switches_heads_with_tower,
    "06-dual",
    "1,2",
    "0,0",
    "30,30"
);
stock_case!(h2c_08_uses_left_head, "08-left", "1", "0", "30");
stock_case!(h2c_08_uses_right_head, "08-right", "2", "0", "30");
stock_case!(
    h2c_08_switches_heads_with_tower,
    "08-dual",
    "1,2",
    "0,0",
    "30,30"
);
stock_case!(
    h2c_mixed_flow_uses_standard_head,
    "06-hf-left",
    "1",
    "0",
    "30"
);
stock_case!(
    h2c_mixed_flow_uses_high_flow_head,
    "06-hf-right",
    "2",
    "1",
    "40"
);
stock_case!(
    h2c_switches_between_standard_and_high_flow,
    "06-hf-dual",
    "1,2",
    "0,1",
    "30,40"
);
stock_case!(
    h2c_mixed_diameter_rejects_stock_bridge_width_on_left,
    "04-06-left",
    "",
    "",
    ""
);
stock_case!(
    h2c_mixed_diameter_rejects_stock_bridge_width_on_right,
    "04-06-right",
    "",
    "",
    ""
);
stock_case!(
    h2c_mixed_diameter_rejects_stock_bridge_width_on_both_heads,
    "04-06-dual",
    "",
    "",
    ""
);
stock_case!(
    h2c_mixed_diameter_rejects_stock_bridge_width_with_direct_return,
    "04-06-dual-direct",
    "",
    "",
    ""
);
