use std::{
    ffi::OsString,
    fs,
    path::Path,
    process::{Command, Stdio},
};

use crate::runner::native_cleanup_abort::{self, AttemptResult, RunConfig, RunError};

pub(super) fn export(
    runner: &crate::OrcaRunner,
    inputs: &[&str],
    plural: bool,
    repair: bool,
) -> super::Artifacts {
    let dir = runner.work_dir();
    let root = dir.join(format!("native-{repair}"));
    fs::create_dir(&root).unwrap();
    let files = if plural {
        root.join("custom/deep")
    } else {
        root.join("stl")
    };
    let mut argv: Vec<OsString> = [
        "--load-settings",
        "machine.json;process.json",
        "--load-filaments",
        "filament.json",
        "--arrange",
        "0",
        "--orient",
        "0",
        "--outputdir",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.push(root.clone().into_os_string());
    if plural {
        argv.push("--export-stls".into());
        argv.push(files.clone().into_os_string());
    } else {
        argv.push("--export-stl".into());
    }
    argv.push(if repair {
        "--repair".into()
    } else {
        "--repair=false".into()
    });
    argv.extend(inputs.iter().map(OsString::from));
    let artifact = dir.join(format!("native-{repair}-capture"));
    let test = native_cleanup_abort::test_name();
    let lane = native_cleanup_abort::lane();
    let config = RunConfig {
        artifact_dir: &artifact,
        source_cwd: dir,
        args: &argv,
        test: &test,
        lane: &lane,
    };
    let executed = native_cleanup_abort::run_capped(&config, |plan, _| {
        let mut command = Command::new(runner.bin());
        command
            .current_dir(&plan.cwd)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env("TMPDIR", &plan.tmp)
            .args(&plan.args);
        #[cfg(windows)]
        command.env("TMP", &plan.tmp).env("TEMP", &plan.tmp);
        let child = command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id();
        let output = child.wait_with_output().unwrap();
        AttemptResult {
            value: (),
            pid,
            signal: native_cleanup_abort::terminating_signal(&output.status),
            exit_code: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }
    });
    let (stdout, stderr, succeeded) = match executed {
        Ok(success) => (
            success.stdout,
            success.stderr,
            success.exit_code == Some(0) && success.signal.is_none(),
        ),
        Err(RunError::Exhausted { last, marker }) => {
            fs::write(root.join("stdout.log"), &last.stdout).unwrap();
            fs::write(root.join("stderr.log"), &last.stderr).unwrap();
            exhausted(&test, &lane, &last, &marker);
        }
        Err(RunError::Setup { attempt, detail }) => {
            panic!("native cleanup abort rerun setup failed at attempt {attempt}: {detail}")
        }
    };
    fs::write(root.join("stdout.log"), &stdout).unwrap();
    fs::write(root.join("stderr.log"), &stderr).unwrap();
    assert!(
        succeeded,
        "native failed in {}: {} / {}",
        root.display(),
        String::from_utf8_lossy(&stderr),
        String::from_utf8_lossy(&stdout)
    );
    if plural {
        assert!(!root.join("stl").exists());
    }
    super::collect(&files)
}

fn exhausted(test: &str, lane: &str, last: &AttemptResult<()>, marker: &Path) -> ! {
    #[cfg(target_os = "linux")]
    {
        native_cleanup_abort::exhausted_panic(test, lane, last, marker)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (test, lane, last);
        panic!(
            "native cleanup abort reruns exhausted; marker={}",
            marker.display()
        )
    }
}
