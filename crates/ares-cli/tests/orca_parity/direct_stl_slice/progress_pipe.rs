use std::{
    fs::{self, File},
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

use super::{inventory, normalized_gcode, normalized_report, square_stl};
use crate::{artifacts, case_support::fifo_case, runner::OrcaRunner};

#[test]
fn cli_direct_stl_streams_slice_progress_to_fifo() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("direct-stl-progress-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let profiles = crate::runner::repo_root().join("OrcaSlicer/resources/profiles/BBL");
    let machine = profiles.join("machine/Bambu Lab X1 Carbon 0.4 nozzle.json");
    let process = profiles.join("process/0.20mm Standard @BBL X1C.json");
    let filament = profiles.join("filament/Bambu PLA Basic @BBL X1C.json");
    let settings = format!("{};{}", machine.display(), process.display());
    let input = root.join("block.stl");
    fs::write(&input, square_stl([0.0, 0.0], 10.0, 10.0)).unwrap();
    let run = |bin: &Path, name: &str, pipe: bool| {
        let cwd = root.join(name);
        let out = cwd.join("out");
        fs::create_dir_all(&out).unwrap();
        let mut command = Command::new(bin);
        command
            .current_dir(&cwd)
            .env("ORCA_JOB_APPDIR", cwd.join("app"))
            .env("ORCA_250_JOB_APPDIR", cwd.join("app"))
            .args(["--slice", "1", "--outputdir", "out", "--load-settings"])
            .arg(&settings)
            .arg("--load-filaments")
            .arg(&filament);
        let progress = cwd.join("progress.ndjson");
        let reader = pipe.then(|| {
            let fifo = cwd.join("progress.fifo");
            assert!(
                Command::new("mkfifo")
                    .arg(&fifo)
                    .status()
                    .unwrap()
                    .success()
            );
            command.arg("--pipe").arg(&fifo);
            Command::new("timeout")
                .args(["30s", "cat"])
                .arg(fifo)
                .stdout(Stdio::from(File::create(&progress).unwrap()))
                .spawn()
                .unwrap()
        });
        let output = command.arg(&input).output().unwrap();
        fs::write(cwd.join("exit"), format!("{:?}\n", output.status.code())).unwrap();
        fs::write(cwd.join("stdout"), &output.stdout).unwrap();
        fs::write(cwd.join("stderr"), &output.stderr).unwrap();
        let reader_status = reader.map(|mut reader| reader.wait().unwrap());
        assert_eq!(
            output.status.code(),
            Some(0),
            "{cwd:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(inventory(&out), ["plate_1.gcode", "result.json"], "{cwd:?}");
        let events = if let Some(status) = reader_status {
            assert!(status.success(), "FIFO reader at {cwd:?}: {status}");
            fs::read_to_string(progress)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        (out, events)
    };
    let native_bin = runner.bin();
    let native_control = run(native_bin, "native-omitted", false).0;
    let native = (1..=5)
        .map(|run_id| run(native_bin, &format!("native-pipe-{run_id}"), true))
        .collect::<Vec<_>>();
    let ares_bin = Path::new(env!("CARGO_BIN_EXE_ares"));
    let ares_control = run(ares_bin, "ares-omitted", false).0;
    let (ares_out, ares) = run(ares_bin, "ares-pipe", true);
    let compare_outputs = |expected: &Path, actual: &Path| {
        assert_eq!(
            normalized_report(expected),
            normalized_report(actual),
            "{actual:?}"
        );
        assert!(
            normalized_gcode(&expected.join("plate_1.gcode"))
                == normalized_gcode(&actual.join("plate_1.gcode")),
            "G-code differs at {actual:?}"
        );
    };
    compare_outputs(&native_control, &ares_control);
    compare_outputs(&ares_control, &ares_out);
    for (out, records) in native {
        compare_outputs(&native_control, &out);
        assert!(!records.is_empty(), "Native FIFO is empty at {out:?}");
        assert_eq!(records.last(), ares.last(), "final record at {out:?}");
        let mut remaining = ares.iter();
        for record in records {
            assert!(
                remaining.any(|candidate| fifo_case::record_matches(&record, candidate)),
                "missing ordered record {record} from Native run at {out:?}"
            );
        }
    }
}
