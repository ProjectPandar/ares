use std::{
    fs,
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

use serde_json::{Value, json};

use crate::{OrcaRunner, golden};

const TPU: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/h2c-0.8-right-tpu.3mf");
const STOCK: &[u8] =
    include_bytes!("../../../../../tests/parity/bbl-type1-tower/h2c-0.8-stock.3mf");

#[test]
fn selected_manual_plate_rejects_tpu_on_the_left_head() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let runs = slice_both(&runner, "tpu-left", &tpu_on_left());
    for (exit, report, output) in runs {
        assert_eq!(exit, Some(188), "{output:?}");
        assert_eq!(report["return_code"], -68, "{output:?}");
        assert_eq!(
            report["error_string"], "Some filaments cannot be printed on the extruder mapped to.",
            "{output:?}"
        );
        assert_eq!(report["plate_index"], 1, "{output:?}");
        assert_eq!(report["layer_height"].as_f64(), Some(0.0), "{output:?}");
        assert_eq!(report["wall_loops"], 0, "{output:?}");
        assert_eq!(
            report["sparse_infill_density"].as_f64(),
            Some(0.0),
            "{output:?}"
        );
        assert!(report.get("sliced_plates").is_none(), "{output:?}");
        assert!(!output.exists(), "{output:?}");
    }
}

#[test]
fn selected_manual_plate_accepts_tpu_on_the_right_head() {
    compare_success("tpu-right", TPU, "1,2");
}

#[test]
fn selected_h2c_plate_accepts_the_stock_single_filament() {
    compare_success("stock", STOCK, "2");
}

fn compare_success(label: &str, project: &[u8], map: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let [native, ares] = slice_both(&runner, label, project).map(|(exit, report, output)| {
        assert_eq!(exit, Some(0), "{output:?}");
        assert_eq!(report["return_code"], 0, "{output:?}");
        let gcode = fs::read(output).unwrap();
        let map = format!("; filament_map = {map}");
        assert!(
            std::str::from_utf8(&gcode)
                .unwrap()
                .lines()
                .any(|line| line == map)
        );
        gcode
    });
    golden::compare_ordered_bytes_generator_only(&native, &ares).unwrap();
}

fn slice_both(
    runner: &OrcaRunner,
    label: &str,
    project: &[u8],
) -> [(Option<i32>, Value, PathBuf); 2] {
    let root = runner.work_dir().join(label);
    fs::create_dir(&root).unwrap();
    let input = root.join("input.3mf");
    fs::write(&input, project).unwrap();
    [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ]
    .map(|(producer, bin)| {
        let cwd = root.join(producer);
        fs::create_dir_all(cwd.join("out")).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(bin)
                .args(["--slice", "1", "--outputdir", "out"])
                .arg(&input)
                .current_dir(&cwd),
        );
        fs::write(cwd.join("stdout"), &output.stdout).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
        let report =
            serde_json::from_reader(fs::File::open(cwd.join("out/result.json")).unwrap()).unwrap();
        (output.status.code(), report, cwd.join("out/plate_1.gcode"))
    })
}

fn tpu_on_left() -> Vec<u8> {
    let mut input = zip::ZipArchive::new(Cursor::new(TPU)).unwrap();
    let mut output = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for index in 0..input.len() {
        let mut entry = input.by_index(index).unwrap();
        let bytes = match entry.name() {
            "Metadata/project_settings.config" => {
                let mut settings: Value = serde_json::from_reader(&mut entry).unwrap();
                assert_eq!(settings["filament_map"], json!(["1", "2"]));
                settings["filament_map"] = json!(["2", "1"]);
                settings["filament_map_2"] = json!(["2", "1"]);
                settings["filament_nozzle_map"] = json!(["1", "0"]);
                serde_json::to_vec(&settings).unwrap()
            }
            "Metadata/model_settings.config" => {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let before = "key=\"filament_maps\" value=\"1 2\"";
                assert_eq!(xml.matches(before).count(), 1);
                xml.replace(before, "key=\"filament_maps\" value=\"2 1\"")
                    .into_bytes()
            }
            _ => {
                output.raw_copy_file(entry).unwrap();
                continue;
            }
        };
        output
            .start_file(entry.name(), zip::write::SimpleFileOptions::default())
            .unwrap();
        output.write_all(&bytes).unwrap();
    }
    output.finish().unwrap().into_inner()
}
