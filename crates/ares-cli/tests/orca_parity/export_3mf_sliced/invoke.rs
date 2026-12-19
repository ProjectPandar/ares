use std::{fs, path::Path, process::Command};

pub(crate) fn invoke(bin: &Path, cwd: &Path, argv: &[&str]) -> Option<i32> {
    let artifacts = cwd.parent().unwrap();
    let tmp = artifacts.join("tmp");
    fs::create_dir(&tmp).unwrap();
    fs::write(artifacts.join("argv.nul"), argv.join("\0") + "\0").unwrap();
    fs::write(artifacts.join("cwd.txt"), cwd.display().to_string()).unwrap();
    fs::write(artifacts.join("tmpdir.txt"), tmp.display().to_string()).unwrap();
    let mut command = Command::new(bin);
    command
        .current_dir(cwd)
        .env("TMPDIR", &tmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(argv);
    let output = if crate::runner::native_command::is_native(bin) {
        crate::runner::native_command::run(&mut command, &artifacts.join("capture"))
    } else {
        command.output().unwrap()
    };
    let code = output.status.code();
    fs::write(artifacts.join("exit"), format!("{code:?}\n")).unwrap();
    fs::write(artifacts.join("stdout.log"), output.stdout).unwrap();
    fs::write(artifacts.join("stderr.log"), output.stderr).unwrap();
    let mut paths = Vec::new();
    inventory(cwd, artifacts, &mut paths);
    inventory(&tmp, artifacts, &mut paths);
    paths.sort_unstable();
    fs::write(artifacts.join("inventory.txt"), paths.join("\n") + "\n").unwrap();
    code
}

fn inventory(dir: &Path, root: &Path, paths: &mut Vec<String>) {
    for item in fs::read_dir(dir).unwrap() {
        let item = item.unwrap();
        let path = item.path();
        let name = path.strip_prefix(root).unwrap().display();
        if item.file_type().unwrap().is_dir() {
            paths.push(format!("{name}/"));
            inventory(&path, root, paths);
        } else {
            paths.push(format!("{name}\t{}", item.metadata().unwrap().len()));
        }
    }
}
