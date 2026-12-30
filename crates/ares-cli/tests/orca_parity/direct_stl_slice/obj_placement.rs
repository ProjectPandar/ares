use crate::runner::native_command::Command;
use std::{fs, path::Path};

use super::{OrcaRunner, inventory, normalized_gcode, normalized_report, stock::*};

const TOWER: &str = "layer-fan-priority/step-tower.obj";
const SHORT_FACE: &str = "model-load/short-face.obj";

macro_rules! selectors {
    ($case:ident, $profiles:ident, $arrange:expr, $model:ident) => {
        mod $case {
            use super::*;

            #[test]
            fn all_plates() {
                compare($profiles, "0", $arrange, $model);
            }

            #[test]
            fn first_plate() {
                compare($profiles, "1", $arrange, $model);
            }
        }
    };
}

selectors!(a1, A1, None, TOWER);
selectors!(h2d, H2D, None, TOWER);
selectors!(mk4, MK4, None, TOWER);
selectors!(k1, K1, None, TOWER);
selectors!(voron_24, VORON_24, None, TOWER);
selectors!(qidi_q1_pro, QIDI_Q1_PRO, None, TOWER);
selectors!(neptune_4, NEPTUNE_4, None, TOWER);
selectors!(kobra_3, KOBRA_3, None, TOWER);
selectors!(x1_carbon, X1_CARBON, None, TOWER);
selectors!(p1s, P1S, None, TOWER);
selectors!(ender_3, ENDER_3, None, TOWER);
selectors!(h2d_force_arrange, H2D, Some("1"), TOWER);
selectors!(h2d_no_arrange, H2D, Some("0"), TOWER);
selectors!(kobra_3_force_arrange, KOBRA_3, Some("1"), TOWER);
selectors!(kobra_3_no_arrange, KOBRA_3, Some("0"), TOWER);
selectors!(short_face, ENDER_3, None, SHORT_FACE);

fn compare(
    [machine, process, filament]: [&str; 3],
    selection: &str,
    arrange: Option<&str>,
    model: &str,
) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    let repo = crate::runner::repo_root();
    let profiles = repo.join("OrcaSlicer/resources/profiles");
    let mut args = vec![
        "--load-settings".to_owned(),
        format!(
            "{};{}",
            profiles.join(machine).display(),
            profiles.join(process).display()
        ),
        "--load-filaments".to_owned(),
        profiles.join(filament).display().to_string(),
        "--slice".to_owned(),
        selection.to_owned(),
    ];
    if let Some(mode) = arrange {
        args.extend(["--arrange".to_owned(), mode.to_owned()]);
    }
    args.extend([
        "--outputdir".to_owned(),
        "out".to_owned(),
        repo.join("tests/parity").join(model).display().to_string(),
    ]);
    fs::write(root.join("argv.txt"), args.join("\n")).unwrap();
    let run = |engine: &str, bin: &Path| {
        let cwd = root.join(engine);
        let out = cwd.join("out");
        fs::create_dir_all(&out).unwrap();
        let appdir = crate::orca_job_appdir::job_appdir(cwd.join("app"));
        let result = Command::new(bin)
            .current_dir(&cwd)
            .env("ORCA_JOB_APPDIR", &appdir)
            .env("ORCA_250_JOB_APPDIR", &appdir)
            .args(&args)
            .output()
            .unwrap();
        let exit = result.status.code().unwrap();
        fs::write(cwd.join("exit"), exit.to_string()).unwrap();
        fs::write(cwd.join("stdout.log"), result.stdout).unwrap();
        fs::write(cwd.join("stderr.log"), result.stderr).unwrap();
        let (status, code, files): (_, _, &[_]) = if model == SHORT_FACE {
            (250, -6, &["result.json"])
        } else {
            (0, 0, &["plate_1.gcode", "result.json"])
        };
        assert_eq!(exit, status, "{cwd:?}");
        assert_eq!(inventory(&out), files, "{out:?}");
        assert_eq!(normalized_report(&out)["return_code"], code, "{out:?}");
        out
    };
    let native = run("native", runner.bin());
    let ares = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(
        normalized_report(&native),
        normalized_report(&ares),
        "{root:?}"
    );
    if model == TOWER {
        let expected = normalized_gcode(&native.join("plate_1.gcode"));
        assert!(!expected.is_empty(), "{root:?}");
        assert!(
            normalized_gcode(&ares.join("plate_1.gcode")) == expected,
            "whole G-code differs at {root:?}"
        );
    }
}
